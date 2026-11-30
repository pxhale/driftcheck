use crate::config::{Config, ToolSpec};
use anyhow::{Context, Result, bail};
use std::{fs, path::Path};

const CANDIDATES: &[&str] = &[
    "cargo", "docker", "fd", "git", "gradle", "java", "mvn", "node", "npm", "nvim", "pip", "pip3",
    "pnpm", "python3", "rg", "rustc",
];

pub fn generate(output: &Path) -> Result<()> {
    if output.exists() {
        bail!(
            "{} already exists; refusing to overwrite it",
            output.display()
        );
    }

    let tools = CANDIDATES
        .iter()
        .filter(|name| which::which(name).is_ok())
        .map(|name| ToolSpec {
            name: (*name).to_string(),
            version_cmd: Some(format!("{name} --version")),
            min_version: None,
            fix: None,
        })
        .collect();
    let config = Config {
        tool: tools,
        ..Config::default()
    };
    let contents = config.to_toml()?;
    fs::write(output, contents)
        .with_context(|| format!("Could not write config {}", output.display()))?;
    println!("Created {}", output.display());
    Ok(())
}
