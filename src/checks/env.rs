use super::{CheckResult, Status};
use crate::config::EnvSpec;

pub fn check(spec: &EnvSpec) -> CheckResult {
    let (status, details) = match std::env::var(&spec.name) {
        Ok(actual) if actual == spec.expected => (Status::Ok, format!("{}={}", spec.name, actual)),
        Ok(actual) => (
            Status::Drift,
            format!("Expected {}={}, found {}", spec.name, spec.expected, actual),
        ),
        Err(std::env::VarError::NotPresent) => (
            Status::Missing,
            format!("{} is not set (expected {})", spec.name, spec.expected),
        ),
        Err(std::env::VarError::NotUnicode(_)) => (
            Status::Error,
            format!("{} contains a non-Unicode value", spec.name),
        ),
    };
    CheckResult {
        kind: "env".into(),
        name: spec.name.clone(),
        status,
        details,
        fix: spec.fix.clone(),
    }
}
