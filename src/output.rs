use crate::checks::{CheckResult, Status};
use anyhow::Result;
use comfy_table::{Cell, Color, Table, presets::UTF8_HORIZONTAL_ONLY};
use std::io::IsTerminal;

pub fn print_results(results: &[CheckResult], json: bool) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string_pretty(results)?);
        return Ok(());
    }

    let mut table = Table::new();
    table.load_preset(UTF8_HORIZONTAL_ONLY);
    table.set_header(["STATUS", "TYPE", "NAME", "DETAILS", "FIX"]);
    let color = std::io::stdout().is_terminal();
    for result in results {
        let status = Cell::new(result.status);
        let status = if color {
            status.fg(match result.status {
                Status::Ok => Color::Green,
                Status::Drift => Color::Yellow,
                Status::Missing | Status::Error => Color::Red,
            })
        } else {
            status
        };
        table.add_row([
            status,
            Cell::new(&result.kind),
            Cell::new(&result.name),
            Cell::new(&result.details),
            Cell::new(result.fix.as_deref().unwrap_or("")),
        ]);
    }
    println!("{table}");
    let failed = results
        .iter()
        .filter(|result| result.status != Status::Ok)
        .count();
    println!("{} check(s), {} issue(s)", results.len(), failed);
    Ok(())
}

impl std::fmt::Display for Status {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Status::Ok => "OK",
            Status::Drift => "DRIFT",
            Status::Missing => "MISSING",
            Status::Error => "ERROR",
        })
    }
}
