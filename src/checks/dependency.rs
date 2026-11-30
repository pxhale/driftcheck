use super::{CheckResult, Status};
use crate::config::{DependencyManager, DependencySpec};
use regex::Regex;
use serde_json::Value;
use std::{fs, path::PathBuf, process::Command, sync::OnceLock};

struct Query {
    executable: &'static str,
    args: &'static [&'static str],
    label: &'static str,
}

fn query(manager: DependencyManager) -> Query {
    match manager {
        DependencyManager::Pip => Query {
            executable: "pip",
            args: &["list", "--format=json", "--disable-pip-version-check"],
            label: "pip",
        },
        DependencyManager::Npm => Query {
            executable: "npm",
            args: &["list", "--json", "--depth=0"],
            label: "npm",
        },
        DependencyManager::Pnpm => Query {
            executable: "pnpm",
            args: &["list", "--json", "--depth=0"],
            label: "pnpm",
        },
        DependencyManager::Cargo => Query {
            executable: "cargo",
            args: &["install", "--list"],
            label: "cargo",
        },
        DependencyManager::Maven => Query {
            executable: "mvn",
            args: &[
                "--batch-mode",
                "--offline",
                "dependency:list",
                "-DexcludeTransitive=false",
                "-Dstyle.color=never",
            ],
            label: "maven",
        },
        DependencyManager::Gradle => Query {
            executable: "gradle",
            args: &[
                "--offline",
                "--no-daemon",
                "--console=plain",
                "--quiet",
                "dependencies",
                "--configuration",
                "runtimeClasspath",
            ],
            label: "gradle",
        },
        DependencyManager::Custom => Query {
            executable: "",
            args: &[],
            label: "custom",
        },
    }
}

pub fn check(spec: &DependencySpec) -> CheckResult {
    let query = query(spec.manager);
    let mut result = CheckResult {
        kind: "dependency".into(),
        name: format!("{}:{}", query.label, spec.name),
        status: Status::Error,
        details: String::new(),
        fix: spec.fix.clone(),
    };

    if spec.name.trim().is_empty() {
        result.details = "Dependency name cannot be empty".into();
        return result;
    }
    if matches!(spec.manager, DependencyManager::Custom) && spec.executable.is_none() {
        result.details = "Custom dependency checks require an executable".into();
        return result;
    }
    if !matches!(spec.manager, DependencyManager::Custom) && !spec.args.is_empty() {
        result.details = "args are only supported for custom dependency checks".into();
        return result;
    }
    if matches!(
        spec.manager,
        DependencyManager::Maven | DependencyManager::Gradle
    ) && (spec.name.split(':').count() != 2 || spec.name.split(':').any(str::is_empty))
    {
        result.details = "Java dependency name must be group:artifact".into();
        return result;
    }

    let executable = match shellexpand::full(spec.executable.as_deref().unwrap_or(query.executable))
    {
        Ok(executable) => executable.into_owned(),
        Err(error) => {
            result.details = format!("Could not expand manager executable: {error}");
            return result;
        }
    };
    let mut command = Command::new(&executable);
    command.args(query.args).args(&spec.args);
    if let Some(path) = &spec.path {
        let expanded = match shellexpand::full(path) {
            Ok(path) => PathBuf::from(path.into_owned()),
            Err(error) => {
                result.details = format!("Could not expand project path: {error}");
                return result;
            }
        };
        match fs::metadata(&expanded) {
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => {
                result.details = format!("Not a project directory: {}", expanded.display());
                return result;
            }
            Err(error) => {
                result.details = format!(
                    "Could not inspect project directory {}: {error}",
                    expanded.display()
                );
                return result;
            }
        }
        command.current_dir(expanded);
    }
    let output = match command.output() {
        Ok(output) => output,
        Err(error) => {
            result.details = format!("Could not run {executable}: {error}");
            return result;
        }
    };
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let diagnostic = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        let diagnostic: String = diagnostic.chars().take(500).collect();
        result.details = format!(
            "{} query failed ({}): {}",
            query.label, output.status, diagnostic
        );
        return result;
    }
    let stdout = match String::from_utf8(output.stdout) {
        Ok(stdout) => stdout,
        Err(error) => {
            result.details = format!("{} output is not UTF-8: {error}", query.label);
            return result;
        }
    };
    match find_versions(spec.manager, &spec.name, &stdout) {
        Err(error) => result.details = format!("Could not parse {} output: {error}", query.label),
        Ok(mut versions) => {
            versions.sort();
            versions.dedup();
            match versions.as_slice() {
                [] => {
                    result.status = Status::Missing;
                    result.details = format!(
                        "{} is not installed or resolved by {}",
                        spec.name, query.label
                    );
                }
                [found] => {
                    if let Some(expected) = &spec.version {
                        if found != expected {
                            result.status = Status::Drift;
                            result.details = format!("Version {found}; expected {expected}");
                        } else {
                            result.status = Status::Ok;
                            result.details = format!("Version {found}");
                        }
                    } else {
                        result.status = Status::Ok;
                        result.details = format!("Version {found}");
                    }
                }
                _ => {
                    result.details = format!("Multiple resolved versions: {}", versions.join(", "))
                }
            }
        }
    }
    result
}

fn find_versions(
    manager: DependencyManager,
    name: &str,
    output: &str,
) -> Result<Vec<String>, String> {
    match manager {
        DependencyManager::Pip | DependencyManager::Custom => {
            let value: Value = serde_json::from_str(output).map_err(|error| error.to_string())?;
            let packages = value.as_array().ok_or("expected package array")?;
            let mut versions = Vec::new();
            for package in packages {
                let package_name = package
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or("package missing name")?;
                let version = package
                    .get("version")
                    .and_then(Value::as_str)
                    .ok_or("package missing version")?;
                let matches = if matches!(manager, DependencyManager::Pip) {
                    normalize_python_name(package_name) == normalize_python_name(name)
                } else {
                    package_name == name
                };
                if matches {
                    versions.push(version.to_owned());
                }
            }
            Ok(versions)
        }
        DependencyManager::Npm | DependencyManager::Pnpm => {
            let value: Value = serde_json::from_str(output).map_err(|error| error.to_string())?;
            let projects: Vec<&Value> = match manager {
                DependencyManager::Npm if value.is_object() => vec![&value],
                DependencyManager::Pnpm => value
                    .as_array()
                    .ok_or("expected pnpm project array")?
                    .iter()
                    .collect(),
                _ => return Err("expected npm project object".into()),
            };
            let mut versions = Vec::new();
            for project in projects {
                if !project.is_object() {
                    return Err("expected project object".into());
                }
                for section in ["dependencies", "devDependencies", "optionalDependencies"] {
                    if let Some(dependencies) = project.get(section) {
                        let dependencies = dependencies
                            .as_object()
                            .ok_or("expected dependency object")?;
                        if let Some(package) = dependencies.get(name) {
                            if matches!(manager, DependencyManager::Pnpm)
                                && let Some(path) = package.get("path").and_then(Value::as_str)
                            {
                                let manifest = PathBuf::from(path).join("package.json");
                                let contents = fs::read_to_string(&manifest).map_err(|error| {
                                    format!("could not read {}: {error}", manifest.display())
                                })?;
                                let metadata: Value =
                                    serde_json::from_str(&contents).map_err(|error| {
                                        format!("invalid {}: {error}", manifest.display())
                                    })?;
                                let version = metadata
                                    .get("version")
                                    .and_then(Value::as_str)
                                    .ok_or("installed package.json is missing its version")?;
                                versions.push(version.to_owned());
                            } else {
                                let version = package
                                    .get("version")
                                    .and_then(Value::as_str)
                                    .ok_or("dependency is missing its resolved version")?;
                                versions.push(version.to_owned());
                            }
                        }
                    }
                }
            }
            Ok(versions)
        }
        DependencyManager::Cargo => {
            let mut versions = Vec::new();
            for line in output
                .lines()
                .filter(|line| !line.starts_with(char::is_whitespace))
            {
                if let Some((package, rest)) = line.split_once(" v")
                    && package == name
                    && let Some(version) = rest.split_whitespace().next()
                {
                    versions.push(version.trim_end_matches(':').to_owned());
                }
            }
            Ok(versions)
        }
        DependencyManager::Maven => {
            if !output.contains("BUILD SUCCESS") {
                return Err("Maven did not report BUILD SUCCESS".into());
            }
            static PATTERN: OnceLock<Regex> = OnceLock::new();
            let pattern = PATTERN.get_or_init(|| Regex::new(
                r"^\[INFO\]\s+([^:\s]+):([^:\s]+):[^:\s]+:(?:[^:\s]+:)?([^:\s]+):(?:compile|provided|runtime|test|system|import)(?:\s|$)"
            ).expect("valid Maven output pattern"));
            Ok(output
                .lines()
                .filter_map(|line| {
                    let captures = pattern.captures(line)?;
                    (format!("{}:{}", &captures[1], &captures[2]) == name)
                        .then(|| captures[3].to_owned())
                })
                .collect())
        }
        DependencyManager::Gradle => {
            if !output.contains("runtimeClasspath") {
                return Err("Gradle output does not contain runtimeClasspath".into());
            }
            if output.lines().any(|line| line.contains(" FAILED")) {
                return Err("Gradle reported unresolved dependencies".into());
            }
            static PATTERN: OnceLock<Regex> = OnceLock::new();
            let pattern = PATTERN.get_or_init(|| {
                Regex::new(r"(?:\+---|\\---)\s+([^:\s]+):([^:\s]+):([^\s]+)(?:\s+->\s+([^\s]+))?")
                    .expect("valid Gradle output pattern")
            });
            if output
                .lines()
                .any(|line| pattern.is_match(line) && line.contains(" (n)"))
            {
                return Err("Gradle reported dependencies that could not be resolved".into());
            }
            Ok(output
                .lines()
                .filter_map(|line| {
                    let captures = pattern.captures(line)?;
                    if format!("{}:{}", &captures[1], &captures[2]) != name
                        || line.contains("FAILED")
                        || line.contains(" (c)")
                    {
                        return None;
                    }
                    Some(
                        captures
                            .get(4)
                            .unwrap_or_else(|| captures.get(3).expect("version group"))
                            .as_str()
                            .to_owned(),
                    )
                })
                .collect())
        }
    }
}

fn normalize_python_name(name: &str) -> String {
    let mut normalized = String::new();
    let mut separator = false;
    for character in name.chars() {
        if matches!(character, '-' | '_' | '.') {
            if !separator {
                normalized.push('-');
                separator = true;
            }
        } else {
            normalized.extend(character.to_lowercase());
            separator = false;
        }
    }
    normalized
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pnpm_uses_installed_manifest_version_for_local_packages() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(
            directory.path().join("package.json"),
            r#"{"version":"1.2.3"}"#,
        )
        .unwrap();
        let output = serde_json::json!([{
            "dependencies": {
                "local": {"version": "file:../local", "path": directory.path()}
            }
        }]);
        assert_eq!(
            find_versions(DependencyManager::Pnpm, "local", &output.to_string()).unwrap(),
            ["1.2.3"]
        );
    }

    #[test]
    fn parses_ecosystem_outputs_and_resolved_versions() {
        assert_eq!(
            find_versions(
                DependencyManager::Pip,
                "my-package",
                r#"[{"name":"My_Package","version":"2.1"}]"#
            )
            .unwrap(),
            ["2.1"]
        );
        assert_eq!(
            find_versions(
                DependencyManager::Npm,
                "@scope/pkg",
                r#"{"dependencies":{"@scope/pkg":{"version":"1.0.0"}}}"#
            )
            .unwrap(),
            ["1.0.0"]
        );
        assert_eq!(
            find_versions(
                DependencyManager::Pnpm,
                "pkg",
                r#"[{"devDependencies":{"pkg":{"version":"2.0.0"}}}]"#
            )
            .unwrap(),
            ["2.0.0"]
        );
        assert_eq!(
            find_versions(DependencyManager::Cargo, "rg", "rg v14.1.0:\n    rg\n").unwrap(),
            ["14.1.0"]
        );
        assert_eq!(
            find_versions(
                DependencyManager::Maven,
                "org.example:demo",
                "[INFO]    org.example:demo:jar:1.2.0:compile\n[INFO] BUILD SUCCESS\n"
            )
            .unwrap(),
            ["1.2.0"]
        );
        assert_eq!(
            find_versions(
                DependencyManager::Gradle,
                "org.example:demo",
                "runtimeClasspath\n+--- org.example:demo:1.0 -> 2.0\n"
            )
            .unwrap(),
            ["2.0"]
        );
        assert!(
            find_versions(
                DependencyManager::Gradle,
                "org.example:demo",
                "runtimeClasspath\n+--- org.example:demo:1.0 FAILED"
            )
            .is_err()
        );
    }

    #[test]
    fn gradle_constraints_are_not_resolved_packages() {
        let output =
            "runtimeClasspath\n+--- org.example:demo:1.0 (c)\n\\--- org.example:other:2.0\n";
        assert!(
            find_versions(DependencyManager::Gradle, "org.example:demo", output)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            find_versions(DependencyManager::Gradle, "org.example:other", output).unwrap(),
            ["2.0"]
        );
        assert!(
            find_versions(
                DependencyManager::Gradle,
                "org.example:demo",
                "runtimeClasspath\n\\--- org.example:demo:1.0 (n)\n"
            )
            .is_err()
        );
    }
}
