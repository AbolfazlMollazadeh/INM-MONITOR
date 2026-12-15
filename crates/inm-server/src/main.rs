#![forbid(unsafe_code)]
mod config;
mod host;
mod logging;
mod scheduler;
#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod support;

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
Usage: inm-monitor --help | --version | config print-default
       inm-monitor run | doctor | config validate [--config FILE] [--set key=value]...
Only standalone local engine health is available.";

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
    scheduler.stop = Arc::clone(&stop);
    scheduler.run(config.health, wait_for_stop(stop)).await
}

async fn wait_for_stop(stop: Arc<AtomicBool>) -> Result<()> {
    while !stop.load(Ordering::Relaxed) {
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    Ok(())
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
    let rt = Builder::new_current_thread()
        .enable_all()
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
