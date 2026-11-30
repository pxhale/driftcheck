mod checks;
mod config;
mod fix;
mod init;
mod output;
mod runner;
mod shell;
mod tui;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::{io::IsTerminal, path::PathBuf, process::ExitCode};

#[derive(Debug, Parser)]
#[command(
    name = "driftcheck",
    version,
    about = "Check your dev environment for configuration drift"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    Check {
        #[arg(short, long, default_value = "drift.toml")]
        config: PathBuf,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        no_tui: bool,
    },
    Init {
        #[arg(short, long, default_value = "drift.toml")]
        output: PathBuf,
    },
    Fix {
        #[arg(short, long, default_value = "drift.toml")]
        config: PathBuf,
        #[arg(long)]
        yes: bool,
    },
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("driftcheck: {error:#}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<u8> {
    let cli = Cli::parse();
    match cli.command.unwrap_or(Command::Check {
        config: PathBuf::from("drift.toml"),
        json: false,
        no_tui: false,
    }) {
        Command::Init { output: path } => {
            init::generate(&path)?;
            Ok(0)
        }
        Command::Check {
            config,
            json,
            no_tui,
        } => {
            let config = config::Config::load(&config)?;
            let (results, fix_failed) = if !json
                && !no_tui
                && std::io::stdin().is_terminal()
                && std::io::stdout().is_terminal()
            {
                tui::run(&config)?
            } else {
                let results = runner::run(&config);
                output::print_results(&results, json)?;
                (results, false)
            };
            Ok(
                if !fix_failed
                    && results
                        .iter()
                        .all(|result| result.status == checks::Status::Ok)
                {
                    0
                } else {
                    1
                },
            )
        }
        Command::Fix { config: path, yes } => {
            let config = config::Config::load(&path)?;
            let (results, fix_failed) = fix::run(&config, yes)?;
            output::print_results(&results, false)?;
            Ok(
                if !fix_failed
                    && results
                        .iter()
                        .all(|result| result.status == checks::Status::Ok)
                {
                    0
                } else {
                    1
                },
            )
        }
    }
}
