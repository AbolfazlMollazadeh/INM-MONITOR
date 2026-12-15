#![forbid(unsafe_code)]
mod alerts;
mod capacity;
mod diagnosis;
mod external;
mod host;
mod logging;
mod panel;
mod scheduler;
#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod support;
use inm_server::{config, infrastructure, network, transport};
mod central;

use config::Config;
use host::Host;
use inm_core::observation::*;
use scheduler::Scheduler;
use signal_hook::{
    consts::{SIGINT, SIGTERM},
    flag,
};
use std::io::{self, Write};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;
use std::{env, process::ExitCode, time::SystemTime};
use tokio::{runtime::Builder, time::Instant};

type Result<T> = std::result::Result<T, &'static str>;

const HELP: &str = "inm-monitor — Monitor. Detect. Understand.
Usage: inm-monitor --help | telegram check|test|send|poll|status | alerts [check|send|ack ID|silence ID UNTIL] | external FILE | panel FILE | diagnose FILE | snapshot | capacity [LIMITS [PANEL]] | --version | config print-default
       inm-monitor run | doctor | config validate [--config FILE] [--set key=value]...
Distributed commands: central-init | invite NODE LOCATION | enroll NODE PUBLIC_KEY | revoke NODE | receiver | nodes [NODE] | compare FILE";

fn uptime(id: u64, start: Instant) -> scheduler::JobFuture {
    Box::pin(async move {
        Ok(Observation {
            id: ObservationId(id),
            metric: MetricId::new("process.uptime").ok_or(Failure::Invalid)?,
            source: SourceId::new("local-process").ok_or(Failure::Invalid)?,
            observed_at: SystemTime::now(),
            scope: Scope::Process,
            provenance: Provenance::Local,
            unit: Unit::Seconds,
            availability: Availability::Measured(Value::Unsigned(start.elapsed().as_secs())),
            freshness: Freshness::Fresh,
        })
    })
}

async fn engine(config: Config, host: Host, start: Instant, doctor: bool) -> Result<()> {
    // A signal-safe flag also works when a sandbox denies socketpair sends.
    let stop = Arc::new(AtomicBool::new(false));
    flag::register(SIGINT, Arc::clone(&stop)).map_err(|_| "SIGINT initialization failed")?;
    flag::register(SIGTERM, Arc::clone(&stop)).map_err(|_| "SIGTERM initialization failed")?;
    if doctor {
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        writeln!(io::stdout(),
            "scope=local-runtime os={:?} kernel={:?} hostname_available={} arch={} pid={} version={} started_unix_secs={} uptime_secs={} signals=ready timer=ready",
            host.os.as_deref().unwrap_or("unavailable"),
            host.kernel.as_deref().unwrap_or("unavailable"),
            host.hostname.is_some(),
            host.arch,
            host.pid,
            host.version,
            host.start
                .duration_since(SystemTime::UNIX_EPOCH)
                .ok()
                .map(|v| v.as_secs().to_string())
                .unwrap_or_else(|| "unavailable".into()),
            start.elapsed().as_secs()
        ).map_err(|_| "output unavailable")?;
        return Ok(());
    }
    tracing::info!(
        component = "engine",
        event = "startup",
        state = "Starting",
        mode = ?config.mode,
        instance = ?config.instance,
        pid = host.pid
    );
    if !host.complete() {
        tracing::warn!(component = "host", event = "identity_unavailable");
    }
    let mut scheduler = Scheduler::new(&config, start, !host.complete());
    scheduler.register("process.uptime", config.health, config.deadline, uptime)?;
    let tls = network::prepare(&config.targets)?;
    for target in config.targets {
        let name = format!("outbound.{}", target.name);
        let tls = tls.clone();
        scheduler.register(&name, target.interval, target.deadline, move |id, _| {
            let target = target.clone();
            let tls = tls.clone();
            Box::pin(async move {
                let (observed_at, elapsed_us) =
                    target.measure(&tls).await.map_err(|e| match e {
                        transport::Error::Timeout => Failure::Timeout,
                        transport::Error::Unsupported => Failure::Unsupported,
                        _ => Failure::Read,
                    })?;
                Ok(Observation {
                    id: ObservationId(id),
                    metric: MetricId::new("network.elapsed_us").ok_or(Failure::Invalid)?,
                    source: SourceId::new("local-process").ok_or(Failure::Invalid)?,
                    observed_at,
                    scope: Scope::Outbound,
                    provenance: Provenance::Local,
                    unit: Unit::Microseconds,
                    availability: Availability::Measured(Value::Unsigned(elapsed_us)),
                    freshness: Freshness::Fresh,
                })
            })
        })?;
    }
    scheduler.stop = Arc::clone(&stop);
    scheduler.run(config.health, wait_for_stop(stop)).await
}

async fn wait_for_stop(stop: Arc<AtomicBool>) -> Result<()> {
    while !stop.load(Ordering::Relaxed) {
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    Ok(())
}

fn assess(args: &[&str]) -> std::result::Result<(), (u8, &'static str)> {
    let limits = match args.first() {
        Some(path) => capacity::Limits::parse(
            &config::read_text(std::path::Path::new(path)).map_err(|e| (2, e))?,
        )
        .map_err(|e| (2, e))?,
        None => capacity::Limits::default(),
    };
    if args.len() > 2 || (args.len() == 2 && !limits.same_host_panel) {
        return Err((
            2,
            "expected capacity [LIMITS [PANEL]] and explicit same_host_panel for panel context",
        ));
    }
    let users = if let Some(path) = args.get(1) {
        let a = panel::fetch(path).map_err(|e| (1, e))?;
        Some(capacity::Users {
            total: a.total,
            active: a.active,
            online: a.online,
            connections: a.connections,
            core_up: a.core_up,
        })
    } else {
        None
    };
    let start = std::time::Instant::now();
    let first = infrastructure::collect(start);
    let last = infrastructure::collect(start);
    capacity::report(
        &limits,
        &first.values,
        &last.values,
        start.elapsed() <= Duration::from_secs(5),
        users,
        &mut io::stdout(),
    )
    .map_err(|_| (1, "output unavailable"))
}

fn cli(sink: &logging::Sink) -> std::result::Result<(), (u8, &'static str)> {
    let started = SystemTime::now();
    let start = Instant::now();
    let args: Vec<_> = env::args_os()
        .skip(1)
        .map(|a| {
            a.into_string()
                .map_err(|_| (2, "invalid argument encoding"))
        })
        .collect::<std::result::Result<_, _>>()?;
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let (command, options) = match args.as_slice() {
        ["external",path]=>return external::collect(path,&mut io::stdout()).map_err(|_|(1,"external check failed: verify config, private working directory and source health")),
        ["alerts",args @ ..]=>return alerts::command(args).map_err(|_|(1,"check private working directory, alert rules and delivery status")),
        ["telegram",op]=>return alerts::telegram::command(op).map_err(|_|(1,"Telegram operation unavailable, check configuration and delivery status")),
        ["capacity", args @ ..] => return assess(args),
        ["receiver"|"central-init"|"invite"|"enroll"|"revoke"|"nodes"|"compare",..]=>return central::manage(&args).map_err(|_|(1,"central operation failed: check private directory, enrollment, TLS and configuration")),
        ["panel", path] => {
            let aggregate = panel::fetch(path).map_err(|e| (1, e))?;
            let json = serde_json::to_string(&aggregate).map_err(|_| (1, "invalid summary"))?;
            return writeln!(io::stdout(), "panel=reachable {json}")
                .map_err(|_| (1, "output unavailable"));
        }
        ["diagnose", path] => {
            let text = config::read_text(path.as_ref()).map_err(|e| (2, e))?;
            let now = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_err(|_| (1, "invalid clock"))?
                .as_secs();
            return diagnosis::evaluate(&text, now, &mut io::stdout())
                .map_err(|e| (if e == "output unavailable" { 1 } else { 2 }, e));
        }
        ["snapshot"] => {
            let mut snapshot = infrastructure::collect(start.into_std());
            infrastructure::services(&mut snapshot);
            return snapshot
                .print(&mut io::stdout())
                .map_err(|_| (1, "output unavailable"));
        }
        ["--help"] => {
            writeln!(io::stdout(), "{HELP}").map_err(|_| (1, "output unavailable"))?;
            return Ok(());
        }
        ["--version"] => {
            writeln!(io::stdout(), "inm-monitor {}", env!("CARGO_PKG_VERSION"))
                .map_err(|_| (1, "output unavailable"))?;
            return Ok(());
        }
        ["config", "print-default"] => {
            write!(io::stdout(), "{}", config::DEFAULT).map_err(|_| (1, "output unavailable"))?;
            return Ok(());
        }
        ["config", "validate", options @ ..] => ("validate", options),
        [command @ ("run" | "doctor"), options @ ..] => (*command, options),
        _ => return Err((2, "invalid command, use --help")),
    };
    let config = config::load(options).map_err(|e| (2, e))?;
    if command == "validate" {
        writeln!(io::stdout(), "configuration valid (standalone)")
            .map_err(|_| (1, "output unavailable"))?;
        return Ok(());
    }
    let subscriber = tracing_subscriber::fmt()
        .with_target(false)
        .with_max_level(config.log_level)
        .with_ansi(false)
        .with_writer({
            let sink = sink.clone();
            move || sink.clone()
        })
        .log_internal_errors(false)
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let host = Host::collect(&config.os_release_path, started);
    let mut builder = Builder::new_current_thread();
    builder.enable_time();
    if !config.targets.is_empty() && command == "run" {
        builder.enable_io();
    }
    let rt = builder
        .build()
        .map_err(|_| (1, "runtime initialization failed"))?;
    rt.block_on(engine(config, host, start, command == "doctor"))
        .map_err(|e| (1, e))
}

fn main() -> ExitCode {
    logging::install_panic_policy();
    let Ok((mut sink, worker)) = logging::start() else {
        return ExitCode::FAILURE;
    };
    let status = match cli(&sink) {
        Ok(()) => ExitCode::SUCCESS,
        Err((code, err)) => {
            let message = format!("ERROR component=engine state=Failed reason={err:?}\n");
            let _ = sink.write_all(message.as_bytes());
            ExitCode::from(code)
        }
    };
    drop(sink);
    logging::finish(worker);
    status
}
