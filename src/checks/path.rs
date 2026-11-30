use super::{CheckResult, Status};
use crate::config::PathSpec;
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

fn expand(path: &str) -> Result<PathBuf, String> {
    shellexpand::full(path)
        .map(|value| PathBuf::from(value.into_owned()))
        .map_err(|error| error.to_string())
}

fn lexical_normalize(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

fn absolute(path: &Path) -> Result<PathBuf, std::io::Error> {
    if path.is_absolute() {
        Ok(lexical_normalize(path))
    } else {
        Ok(lexical_normalize(&std::env::current_dir()?.join(path)))
    }
}

pub fn check(spec: &PathSpec) -> CheckResult {
    let mut result = CheckResult {
        kind: "path".into(),
        name: spec.target.clone(),
        status: Status::Ok,
        details: "Path exists".into(),
        fix: spec.fix.clone(),
    };

    let target = match expand(&spec.target) {
        Ok(path) => path,
        Err(error) => {
            result.status = Status::Error;
            result.details = format!("Could not expand target path: {error}");
            return result;
        }
    };
    let metadata = match fs::symlink_metadata(&target) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if spec.must_exist || spec.symlink_to.is_some() {
                result.status = Status::Missing;
                result.details = "Path does not exist".into();
            }
            return result;
        }
        Err(error) => {
            result.status = Status::Error;
            result.details = format!("Could not inspect path: {error}");
            return result;
        }
    };

    if spec.must_exist && metadata.file_type().is_symlink() && spec.symlink_to.is_none() {
        match fs::metadata(&target) {
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                result.status = Status::Missing;
                result.details = "Symlink destination does not exist".into();
                return result;
            }
            Err(error) => {
                result.status = Status::Error;
                result.details = format!("Could not inspect symlink destination: {error}");
                return result;
            }
        }
    }

    if let Some(expected) = &spec.symlink_to {
        if !metadata.file_type().is_symlink() {
            result.status = Status::Drift;
            result.details = "Path is not a symlink".into();
            return result;
        }
        let expected = match expand(expected) {
            Ok(path) => path,
            Err(error) => {
                result.status = Status::Error;
                result.details = format!("Could not expand symlink target: {error}");
                return result;
            }
        };
        let actual = match fs::read_link(&target) {
            Ok(path) => {
                if path.is_absolute() {
                    path
                } else {
                    target.parent().unwrap_or_else(|| Path::new(".")).join(path)
                }
            }
            Err(error) => {
                result.status = Status::Error;
                result.details = format!("Could not read symlink: {error}");
                return result;
            }
        };
        match (absolute(&actual), absolute(&expected)) {
            (Ok(actual), Ok(expected)) => match fs::metadata(&actual) {
                Ok(_) if actual == expected => {
                    result.details = format!("Symlink points to {}", expected.display());
                }
                Ok(_) => {
                    result.status = Status::Drift;
                    result.details = format!(
                        "Symlink points to {}; expected {}",
                        actual.display(),
                        expected.display()
                    );
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    result.status = Status::Missing;
                    result.details =
                        format!("Symlink destination {} does not exist", actual.display());
                }
                Err(error) => {
                    result.status = Status::Error;
                    result.details = format!("Could not inspect symlink destination: {error}");
                }
            },
            (Err(error), _) | (_, Err(error)) => {
                result.status = Status::Error;
                result.details = format!("Could not resolve symlink paths: {error}");
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::check;
    use crate::{checks::Status, config::PathSpec};

    #[test]
    fn missing_symlink_target_is_reported_even_when_not_required_explicitly() {
        let directory = tempfile::tempdir().unwrap();
        let target = directory.path().join("link");
        let result = check(&PathSpec {
            target: target.to_string_lossy().into_owned(),
            must_exist: false,
            symlink_to: Some(
                directory
                    .path()
                    .join("source")
                    .to_string_lossy()
                    .into_owned(),
            ),
            fix: None,
        });

        assert_eq!(result.status, Status::Missing);
    }

    #[test]
    fn reports_a_required_missing_path() {
        let directory = tempfile::tempdir().unwrap();
        let result = check(&PathSpec {
            target: directory
                .path()
                .join("absent")
                .to_string_lossy()
                .into_owned(),
            must_exist: true,
            symlink_to: None,
            fix: None,
        });

        assert_eq!(result.status, Status::Missing);
    }

    #[cfg(unix)]
    #[test]
    fn reports_a_broken_symlink() {
        use std::os::unix::fs::symlink;

        let directory = tempfile::tempdir().unwrap();
        let link = directory.path().join("link");
        let destination = directory.path().join("absent");
        symlink(&destination, &link).unwrap();
        let result = check(&PathSpec {
            target: link.to_string_lossy().into_owned(),
            must_exist: true,
            symlink_to: Some(destination.to_string_lossy().into_owned()),
            fix: None,
        });

        assert_eq!(result.status, Status::Missing);
    }

    #[cfg(unix)]
    #[test]
    fn required_path_rejects_broken_symlink_without_expected_target() {
        use std::os::unix::fs::symlink;

        let directory = tempfile::tempdir().unwrap();
        let link = directory.path().join("link");
        symlink(directory.path().join("absent"), &link).unwrap();
        let result = check(&PathSpec {
            target: link.to_string_lossy().into_owned(),
            must_exist: true,
            symlink_to: None,
            fix: None,
        });

        assert_eq!(result.status, Status::Missing);
    }
}
