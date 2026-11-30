use crate::{
    checks::{self, CheckResult},
    config::Config,
};
use rayon::prelude::*;

pub fn run(config: &Config) -> Vec<CheckResult> {
    let mut results: Vec<CheckResult> = config
        .tool
        .par_iter()
        .map(checks::tool::check)
        .chain(config.env.par_iter().map(checks::env::check))
        .chain(config.path.par_iter().map(checks::path::check))
        .chain(config.command.par_iter().map(checks::cmd::check))
        .chain(config.dependency.par_iter().map(checks::dependency::check))
        .collect();
    results.sort_by(|left, right| (&left.kind, &left.name).cmp(&(&right.kind, &right.name)));
    results
}
