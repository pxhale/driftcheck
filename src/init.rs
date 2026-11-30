use crate::config::{Config, ToolSpec};
use anyhow::{Context, Result};
use std::{fs::OpenOptions, io::Write, path::Path};

const CANDIDATES: &[&str] = &[
    "cargo", "docker", "fd", "git", "gradle", "java", "mvn", "node", "npm", "nvim", "pip", "pip3",
    "pnpm", "python3", "rg", "rustc",
];

pub fn generate(output: &Path) -> Result<()> {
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
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .with_context(|| format!("Could not create config {}", output.display()))?;
    file.write_all(contents.as_bytes())
        .with_context(|| format!("Could not write config {}", output.display()))?;
    println!("Created {}", output.display());
    Ok(())
}
