use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub tool: Vec<ToolSpec>,
    pub env: Vec<EnvSpec>,
    pub path: Vec<PathSpec>,
    pub command: Vec<CommandSpec>,
    pub dependency: Vec<DependencySpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolSpec {
    pub name: String,
    pub version_cmd: Option<String>,
    pub min_version: Option<String>,
    pub fix: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvSpec {
    pub name: String,
    pub expected: String,
    pub fix: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathSpec {
    pub target: String,
    #[serde(default = "default_must_exist")]
    pub must_exist: bool,
    pub symlink_to: Option<String>,
    pub fix: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandSpec {
    pub name: String,
    pub run: String,
    pub fix: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependencySpec {
    pub name: String,
    pub manager: DependencyManager,
    pub version: Option<String>,
    pub path: Option<String>,
    pub executable: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    pub fix: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DependencyManager {
    Pip,
    Npm,
    Pnpm,
    Cargo,
    Maven,
    Gradle,
    Custom,
}

fn default_must_exist() -> bool {
    true
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let contents = fs::read_to_string(path)
            .with_context(|| format!("Could not read config {}", path.display()))?;
        toml::from_str(&contents)
            .with_context(|| format!("Could not parse config {}", path.display()))
    }

    pub fn to_toml(&self) -> Result<String> {
        toml::to_string_pretty(self).context("Could not serialize config")
    }
}

#[cfg(test)]
mod tests {
    use super::Config;

    #[test]
    fn path_existence_defaults_to_required() {
        let config: Config = toml::from_str("[[path]]\ntarget = 'file'").unwrap();
        assert!(config.path[0].must_exist);
        let config: Config =
            toml::from_str("[[path]]\ntarget = 'file'\nmust_exist = false").unwrap();
        assert!(!config.path[0].must_exist);
    }

    #[test]
    fn rejects_unknown_top_level_and_rule_fields() {
        assert!(toml::from_str::<Config>("dependecy = []").is_err());
        assert!(
            toml::from_str::<Config>("[[tool]]\nname = 'cargo'\nmin_verison = '1.0.0'").is_err()
        );
    }
}
