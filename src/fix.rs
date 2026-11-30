use crate::{checks::Status, config::Config, runner, shell};
use anyhow::{Context, Result};
use std::{
    io::{self, Write},
    process::ExitStatus,
};

fn confirm(name: &str, command: &str) -> Result<bool> {
    print!("Run fix for {name}: `{command}`? [y/N] ");
    io::stdout().flush().context("Could not flush prompt")?;
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .context("Could not read confirmation")?;
    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}

fn report_command(command: &str, status: ExitStatus) {
    if status.success() {
        println!("Fix command succeeded: {command}");
    } else {
        eprintln!(
            "Fix command failed ({}): {command}",
            status
                .code()
                .map_or_else(|| "signal".into(), |code| code.to_string())
        );
    }
}

pub fn run(config: &Config, yes: bool) -> Result<(Vec<crate::checks::CheckResult>, bool)> {
    let initial = runner::run(config);
    let mut attempted = 0usize;
    let mut failed = false;
    for result in initial.iter().filter(|result| result.status != Status::Ok) {
        let Some(command) = result.fix.as_deref() else {
            continue;
        };
        if !yes && !confirm(&result.name, command)? {
            println!("Skipped fix for {}", result.name);
            continue;
        }
        attempted += 1;
        match shell::command_process(command).status() {
            Ok(status) => {
                failed |= !status.success();
                report_command(command, status);
            }
            Err(error) => {
                failed = true;
                eprintln!("Could not run fix command `{command}`: {error}");
            }
        }
    }
    if attempted == 0 {
        println!("No fix commands were run.");
    }
    Ok((runner::run(config), failed))
}
