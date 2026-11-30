use super::{CheckResult, Status};
use crate::{config::CommandSpec, shell};

pub fn check(spec: &CommandSpec) -> CheckResult {
    let (status, details) = match shell::run(&spec.run) {
        Ok(output) if output.status.success() => (Status::Ok, "Command succeeded".into()),
        Ok(output) => (
            Status::Drift,
            format!(
                "Command exited with {}",
                output
                    .status
                    .code()
                    .map_or_else(|| "signal".into(), |code| code.to_string())
            ),
        ),
        Err(error) => (Status::Error, format!("Could not run command: {error}")),
    };
    CheckResult {
        kind: "command".into(),
        name: spec.name.clone(),
        status,
        details,
        fix: spec.fix.clone(),
    }
}
