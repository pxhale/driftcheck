pub mod cmd;
pub mod dependency;
pub mod env;
pub mod path;
pub mod tool;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Status {
    Ok,
    Drift,
    Missing,
    Error,
}

#[derive(Debug, Clone, Serialize)]
pub struct CheckResult {
    pub kind: String,
    pub name: String,
    pub status: Status,
    pub details: String,
    pub fix: Option<String>,
}
