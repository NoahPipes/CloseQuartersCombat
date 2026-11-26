use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_cqc-sim"))
}

fn configs_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../configs")
}

#[test]
fn validate_config_prints_effective_values() {
    for name in ["baseline.toml", "quick_test.toml"] {
        let out = bin()
            .arg("validate-config")
            .arg(configs_dir().join(name))
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let s = String::from_utf8(out.stdout).unwrap();
        // Defaults that were not in the file are filled in.
        assert!(s.contains("reload_empty_time_s = 2.2"), "{s}");
        assert!(s.contains("[sensors.extra]"));
    }
}

#[test]
fn validate_config_rejects_unknown_key() {
    let dir = std::env::temp_dir().join(format!("cqc-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("bad.toml");
    std::fs::write(&p, "[weapon]\nmag_capasity = 15\n").unwrap();
    let out = bin().arg("validate-config").arg(&p).output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("mag_capasity"));
}

#[test]
fn help_works_and_bad_command_fails() {
    assert!(bin().arg("--help").output().unwrap().status.success());
    assert!(!bin()
        .arg("no-such-command")
        .output()
        .unwrap()
        .status
        .success());
}
