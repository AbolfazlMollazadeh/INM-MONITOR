use crate::config::read_text;
use std::{path::Path, time::SystemTime};

pub struct Host {
    pub os: Option<String>,
    pub kernel: Option<String>,
    pub hostname: Option<String>,
    pub arch: &'static str,
    pub pid: u32,
    pub version: &'static str,
    pub start: SystemTime,
}
fn clean(value: &str) -> Option<String> {
    let v = value.trim();
    (!v.is_empty() && v.len() <= 256 && !v.chars().any(char::is_control)).then(|| v.to_owned())
}
fn os_name(file: &str) -> Option<String> {
    let mut fields = file
        .lines()
        .filter_map(|line| line.strip_prefix("PRETTY_NAME="));
    let raw = fields.next()?;
    if fields.next().is_some() || raw.chars().any(char::is_control) {
        return None;
    }
    let mut output = String::new();
    if let Some(inner) = raw.strip_prefix('\'') {
        let inner = inner.strip_suffix('\'')?;
        if inner.contains('\'') {
            return None;
        }
        output.push_str(inner);
    } else {
        let quoted = raw.starts_with('"');
        let value = if quoted {
            raw.strip_prefix('"')?.strip_suffix('"')?
        } else {
            raw
        };
        let mut chars = value.chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => {
                    let escaped = chars.next()?;
                    if quoted && !matches!(escaped, '"' | '\\' | '$' | '`') {
                        output.push('\\');
                    }
                    output.push(escaped);
                }
                '"' | '$' | '`' => return None,
                c if !quoted && !c.is_alphanumeric() && !".-_".contains(c) => return None,
                _ => output.push(c),
            }
        }
    }
    clean(&output)
}
impl Host {
    pub fn collect(os_path: &str, start: SystemTime) -> Self {
        let field = |p: &str| read_text(Path::new(p)).ok().and_then(|s| clean(&s));
        Self {
            os: read_text(Path::new(os_path)).ok().and_then(|s| os_name(&s)),
            kernel: field("/proc/sys/kernel/osrelease"),
            hostname: field("/proc/sys/kernel/hostname"),
            arch: std::env::consts::ARCH,
            pid: std::process::id(),
            version: env!("CARGO_PKG_VERSION"),
            start,
        }
    }
    pub fn complete(&self) -> bool {
        self.os.is_some() && self.kernel.is_some() && self.hostname.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn os_fixture() {
        assert_eq!(
            os_name("ID=test\nPRETTY_NAME=\"Test OS\"").as_deref(),
            Some("Test OS")
        );
        assert_eq!(os_name("ID=test"), None);
        assert!(clean("invalid\nvalue").is_none());
    }
    #[test]
    fn local_process() {
        let host = Host::collect("/nonexistent/inm-os-release", SystemTime::now());
        assert_eq!(host.pid, std::process::id());
        assert!(host.os.is_none());
        assert!(!host.complete());
        if let Ok(actual) = std::fs::read_to_string("/proc/sys/kernel/osrelease") {
            assert_eq!(host.kernel.as_deref(), Some(actual.trim()));
        }
    }

    #[test]
    fn release_grammar() {
        for (field, expected) in [
            ("'Test \"Sample\"'", "Test \"Sample\""),
            (r#""A \"Quoted\" OS""#, "A \"Quoted\" OS"),
            (r#""a\\b\$c""#, "a\\b$c"),
            ("Linux-2.0", "Linux-2.0"),
            ("'Édition'", "Édition"),
            (r"Example\ OS", "Example OS"),
        ] {
            assert_eq!(
                os_name(&format!("PRETTY_NAME={field}")).as_deref(),
                Some(expected)
            );
        }
        for bad in [
            "",
            "'unterminated",
            "\"bad",
            "'two'parts",
            "bad\tvalue",
            "\u{1b}bad",
            "$HOME",
            "'test'\nPRETTY_NAME=test",
            r#"bad"quote"#,
        ] {
            assert_eq!(os_name(&format!("PRETTY_NAME={bad}")), None);
        }
        assert!(os_name(&format!("PRETTY_NAME={}", "A".repeat(257))).is_none());
    }
    #[test]
    fn unavailable_release_file() {
        use std::{fs, io::Write};
        let path = std::env::temp_dir().join(format!("inm-release-{}", std::process::id()));
        let mut f = fs::File::create_new(&path).unwrap();
        f.write_all(&[0xff]).unwrap();
        assert!(
            Host::collect(path.to_str().unwrap(), SystemTime::now())
                .os
                .is_none()
        );
        f.set_len(0).unwrap();
        f.write_all(&[b'A'; 16385]).unwrap();
        assert!(
            Host::collect(path.to_str().unwrap(), SystemTime::now())
                .os
                .is_none()
        );
        fs::remove_file(path).unwrap();
    }
}
