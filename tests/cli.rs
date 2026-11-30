use assert_cmd::Command;
use std::fs;

#[test]
fn running_without_a_subcommand_uses_the_starter_config() {
    let output = Command::cargo_bin("driftcheck")
        .unwrap()
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    assert!(String::from_utf8_lossy(&output).contains("cargo"));
}

#[test]
fn check_json_reports_drift_and_returns_one() {
    let directory = tempfile::tempdir().unwrap();
    let config = directory.path().join("drift.toml");
    fs::write(
        &config,
        r#"
[[command]]
name = "expected failure"
run = "exit 7"
"#,
    )
    .unwrap();

    let assert = Command::cargo_bin("driftcheck")
        .unwrap()
        .args(["check", "--config"])
        .arg(&config)
        .arg("--json")
        .assert()
        .code(1);
    let output: serde_json::Value = serde_json::from_slice(&assert.get_output().stdout).unwrap();
    assert_eq!(output[0]["status"], "DRIFT");
    assert_eq!(output[0]["name"], "expected failure");
}

#[test]
fn noninteractive_check_has_plain_status_output() {
    let assert = Command::cargo_bin("driftcheck")
        .unwrap()
        .args(["check", "--no-tui"])
        .assert()
        .success();
    let output = &assert.get_output().stdout;
    assert!(String::from_utf8_lossy(output).contains("OK"));
    assert!(!output.contains(&0x1b));
}

#[cfg(unix)]
#[test]
fn dependency_checks_report_versions_missing_and_query_errors() {
    use std::os::unix::fs::PermissionsExt;

    let directory = tempfile::tempdir().unwrap();
    let manager = directory.path().join("pip-stub");
    fs::write(
        &manager,
        "#!/bin/sh\n[ \"$1\" = list ] || exit 9\nprintf '%s\\n' '[{\"name\":\"Example_Pkg\",\"version\":\"2.0\"}]'\n",
    )
    .unwrap();
    fs::set_permissions(&manager, fs::Permissions::from_mode(0o755)).unwrap();
    let config = directory.path().join("drift.toml");
    let config_text = format!(
        r#"
[[dependency]]
manager = "pip"
name = "example-pkg"
version = "2.0"
executable = "{manager}"

[[dependency]]
manager = "pip"
name = "example_pkg"
version = "3.0"
executable = "{manager}"

[[dependency]]
manager = "pip"
name = "absent"
executable = "{manager}"

[[dependency]]
manager = "pip"
name = "error"
executable = "{missing}"

[[dependency]]
manager = "custom"
name = "Example_Pkg"
version = "2.0"
executable = "$DRIFTCHECK_TEST_MANAGER"
args = ["list"]
"#,
        manager = manager.display(),
        missing = directory.path().join("not-a-manager").display(),
    );
    fs::write(&config, config_text).unwrap();
    let assert = Command::cargo_bin("driftcheck")
        .unwrap()
        .env("DRIFTCHECK_TEST_MANAGER", &manager)
        .args(["check", "--config"])
        .arg(&config)
        .arg("--json")
        .assert()
        .code(1);
    let results: serde_json::Value = serde_json::from_slice(&assert.get_output().stdout).unwrap();
    let status = |name: &str| {
        results
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == name)
            .unwrap()["status"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(status("pip:example-pkg"), "OK");
    assert_eq!(status("pip:example_pkg"), "DRIFT");
    assert_eq!(status("pip:absent"), "MISSING");
    assert_eq!(status("pip:error"), "ERROR");
    assert_eq!(status("custom:Example_Pkg"), "OK");
}

#[test]
fn init_creates_a_loadable_config_and_refuses_to_overwrite() {
    let directory = tempfile::tempdir().unwrap();
    let config = directory.path().join("drift.toml");

    Command::cargo_bin("driftcheck")
        .unwrap()
        .args(["init", "--output"])
        .arg(&config)
        .assert()
        .success();

    let contents = fs::read_to_string(&config).unwrap();
    assert!(toml::from_str::<toml::Value>(&contents).is_ok());
    Command::cargo_bin("driftcheck")
        .unwrap()
        .args(["init", "--output"])
        .arg(&config)
        .assert()
        .code(2);
}
