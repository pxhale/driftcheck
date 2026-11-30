use super::{CheckResult, Status};
use crate::{config::ToolSpec, shell};
use regex::Regex;
use semver::Version;
use std::sync::OnceLock;

fn version_pattern() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| {
        Regex::new(r"(?i)v?(\d+\.\d+(?:\.\d+)?(?:-[0-9a-z.-]+)?)")
            .expect("static version regex is valid")
    })
}

fn parse_version(text: &str) -> Option<Version> {
    let capture = version_pattern().captures(text)?;
    let mut value = capture.get(1)?.as_str().to_owned();
    if value.matches('.').count() == 1 {
        value.push_str(".0");
    }
    Version::parse(&value).ok()
}

pub fn check(spec: &ToolSpec) -> CheckResult {
    let fix = spec.fix.clone();
    let mut result = CheckResult {
        kind: "tool".into(),
        name: spec.name.clone(),
        status: Status::Ok,
        details: "Installed".into(),
        fix,
    };

    if which::which(&spec.name).is_err() {
        result.status = Status::Missing;
        result.details = format!("{} was not found on PATH", spec.name);
        return result;
    }

    let Some(minimum) = spec.min_version.as_deref() else {
        result.details = "Installed".into();
        return result;
    };
    let Some(version_command) = spec.version_cmd.as_deref() else {
        result.status = Status::Error;
        result.details = "min_version requires version_cmd".into();
        return result;
    };

    let minimum = match Version::parse(minimum) {
        Ok(version) => version,
        Err(error) => {
            result.status = Status::Error;
            result.details = format!("Invalid minimum version: {error}");
            return result;
        }
    };

    let output = match shell::run(version_command) {
        Ok(output) if output.status.success() => output,
        Ok(output) => {
            result.status = Status::Error;
            result.details = format!(
                "Version command exited with {}",
                output
                    .status
                    .code()
                    .map_or_else(|| "signal".into(), |code| code.to_string())
            );
            return result;
        }
        Err(error) => {
            result.status = Status::Error;
            result.details = format!("Could not run version command: {error}");
            return result;
        }
    };

    let text = format!(
        "{} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let Some(found) = parse_version(&text) else {
        result.status = Status::Error;
        result.details = format!("Could not parse version from: {}", text.trim());
        return result;
    };

    result.details = format!("Version {found}; minimum is {minimum}");
    if found < minimum {
        result.status = Status::Drift;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::parse_version;

    #[test]
    fn parses_versions_from_tool_output() {
        assert_eq!(parse_version("cargo 1.85").unwrap().to_string(), "1.85.0");
        assert_eq!(
            parse_version("ripgrep 14.1.0").unwrap().to_string(),
            "14.1.0"
        );
        assert!(parse_version("version unknown").is_none());
    }
}
