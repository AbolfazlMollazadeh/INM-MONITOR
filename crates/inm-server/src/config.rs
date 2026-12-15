use crate::Result;
use inm_core::DeploymentMode;
use std::os::unix::fs::OpenOptionsExt;
use std::{env, fs, io::Read, path::Path, time::Duration};
use toml::{Table, Value};
use tracing::Level;

pub const DEFAULT: &str = include_str!("../../../configs/inm-monitor.toml");

#[derive(Debug)]
pub struct Config {
    pub targets: Vec<crate::network::Target>,
    pub mode: DeploymentMode,
    pub instance: String,
    pub log_level: Level,
    pub max_tasks: usize,
    pub max_concurrent: usize,
    pub deadline: Duration,
    pub shutdown: Duration,
    pub health: Duration,
    pub os_release_path: String,
}

pub fn read_text(path: &Path) -> Result<String> {
    const CAP: u64 = 16384;
    let err = "cannot read regular local file";
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(path)
        .map_err(|_| err)?;
    if !file.metadata().map_err(|_| err)?.is_file() {
        return Err(err);
    }
    let mut text = String::new();
    file.take(CAP + 1)
        .read_to_string(&mut text)
        .map_err(|_| err)?;
    if text.len() as u64 > CAP {
        return Err("file exceeds 16 KiB limit");
    }
    Ok(text)
}

pub fn load(args: &[&str]) -> Result<Config> {
    let mut path = None;
    let mut overrides = Vec::new();
    for pair in args.chunks(2) {
        match *pair {
            ["--config", value] if path.is_none() => path = Some(value),
            ["--set", value] => {
                overrides.push(value.split_once('=').ok_or("expected --set key=value")?)
            }
            _ => return Err("expected one --config FILE or --set key=value"),
        }
    }
    let file = path
        .map(|p| read_text(Path::new(p)))
        .transpose()?
        .unwrap_or_default();
    parse(
        &file,
        |key| match env::var(key) {
            Ok(value) => Ok(Some(value)),
            Err(env::VarError::NotPresent) => Ok(None),
            Err(_) => Err("invalid UTF-8 in configuration override"),
        },
        &overrides,
    )
}

fn set(table: &mut Table, key: &str, text: &str) -> Result<()> {
    let v = table.get_mut(key).ok_or("unknown setting")?;
    *v = if v.is_integer() {
        Value::Integer(text.parse().map_err(|_| "expected integer override")?)
    } else {
        Value::String(text.to_owned())
    };
    Ok(())
}

fn parse(
    file: &str,
    lookup: impl Fn(&str) -> Result<Option<String>>,
    overrides: &[(&str, &str)],
) -> Result<Config> {
    let mut table = DEFAULT
        .parse::<Table>()
        .map_err(|_| "invalid built-in defaults")?;
    for (key, value) in file
        .parse::<Table>()
        .map_err(|_| "invalid TOML configuration")?
    {
        let v = table.get_mut(&key).ok_or("unknown configuration field")?;
        if v.type_str() != value.type_str() {
            return Err("incorrect configuration field type");
        }
        *v = value;
    }
    for key in ["log_level", "health_secs", "instance"] {
        if let Some(value) = lookup(&format!("INM_{}", key.to_ascii_uppercase()))? {
            set(&mut table, key, &value)?;
        }
    }
    for &(k, v) in overrides {
        set(&mut table, k, v)?;
    }
    let string = |key: &str| {
        table
            .get(key)
            .and_then(Value::as_str)
            .ok_or("missing string")
    };
    let number = |key: &str, max: i64, err| {
        table
            .get(key)
            .and_then(Value::as_integer)
            .filter(|n| (1..=max).contains(n))
            .map(|n| n as u64)
            .ok_or(err)
    };
    let mode = match string("mode")? {
        "standalone" => DeploymentMode::Standalone,
        "remote-panel" | "distributed" => return Err("unsupported deployment mode"),
        _ => return Err("invalid mode, expected standalone"),
    };
    let instance = string("instance")?;
    if instance.trim().is_empty()
        || instance.len() > 96
        || !instance
            .chars()
            .all(|c| c.is_alphanumeric() || " ._-".contains(c))
    {
        return Err("invalid instance name");
    }
    let os_release_path = string("os_release_path")?;
    if !matches!(os_release_path, "/etc/os-release" | "/usr/lib/os-release") {
        return Err("unsupported os_release_path");
    }
    let max_tasks = number("max_tasks", 256, "max_tasks must be 1..256")? as usize;
    let max_concurrent = number("max_concurrent", 16, "max_concurrent must be 1..16")? as usize;
    if max_concurrent > max_tasks {
        return Err("max_concurrent exceeds max_tasks");
    }
    let targets = crate::network::parse(&table["targets"])?;
    if targets.len() >= max_tasks {
        return Err("reserve a task slot for uptime");
    }
    Ok(Config {
        targets,
        mode,
        instance: instance.into(),
        log_level: match string("log_level")? {
            "error" => Level::ERROR,
            "warn" => Level::WARN,
            "info" => Level::INFO,
            "debug" => Level::DEBUG,
            "trace" => Level::TRACE,
            _ => return Err("invalid log_level"),
        },
        max_tasks,
        max_concurrent,
        deadline: Duration::from_secs(number(
            "deadline_secs",
            300,
            "deadline_secs must be 1..300",
        )?),
        shutdown: Duration::from_secs(number("shutdown_secs", 60, "shutdown_secs must be 1..60")?),
        health: Duration::from_secs(number("health_secs", 3600, "health_secs must be 1..3600")?),
        os_release_path: os_release_path.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn standalone_defaults() {
        let c = parse(DEFAULT, |_| Ok(None), &[]).unwrap();
        assert_eq!(c.mode, DeploymentMode::default());
        assert_eq!(
            (c.max_tasks, c.max_concurrent, c.log_level),
            (64, 4, Level::INFO)
        );
        assert_eq!(c.shutdown, Duration::from_secs(10));
    }
    #[test]
    fn precedence() {
        let c = parse(
            "health_secs=55\ninstance='file'\nlog_level='warn'",
            |k| {
                Ok(match k {
                    "INM_HEALTH_SECS" => Some("22".into()),
                    "INM_INSTANCE" => Some("env".into()),
                    _ => None,
                })
            },
            &[("health_secs", "12")],
        )
        .unwrap();
        assert_eq!(c.health, Duration::from_secs(12));
        assert_eq!(c.instance, "env");
        assert_eq!(c.log_level, Level::WARN);
    }
    #[test]
    fn strict_schema() {
        for bad in [
            "?",
            "token='hidden'",
            "log_level='unknown'",
            "mode='remote-panel'",
            "mode='distributed'",
            "mode='invalid'",
            "max_tasks=0",
            "max_tasks=257",
            "max_concurrent=17",
            "max_tasks=2",
            "deadline_secs=-1",
            "shutdown_secs=61",
            "health_secs='12'",
            "os_release_path='/tmp/other'",
            "instance=' '",
        ] {
            assert!(parse(bad, |_| Ok(None), &[]).is_err(), "{bad}");
        }
    }

    #[test]
    fn textual_levels() {
        for level in ["error", "warn", "info", "debug", "trace"] {
            assert_eq!(
                parse("", |_| Ok(None), &[("log_level", level)])
                    .unwrap()
                    .log_level,
                level.parse::<Level>().unwrap()
            );
        }
        for bad in ["", "1", "2", "3", "4", "5", "Info", "INFO", "bad", " debug"] {
            assert!(parse("", |_| Ok(None), &[("log_level", bad)]).is_err());
        }
    }
}
