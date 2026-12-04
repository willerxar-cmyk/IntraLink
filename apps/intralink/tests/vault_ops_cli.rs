//! CLI smoke and security boundary tests for vault backup, restore and rendezvous.
use std::process::Command;

fn run_cli(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_intralink"))
        .args(args)
        .output()
        .expect("Execute intralink CLI")
}

#[test]
fn vault_ops_help_and_argument_validation_enforce_safe_boundaries() {
    for sub in ["backup-vault", "restore-vault", "set-rendezvous"] {
        let out = run_cli(&[sub, "--help"]);
        assert!(
            out.status.success(),
            "{sub} --help failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    let dir = tempfile::tempdir().expect("tempdir");
    let vault = dir.path().join("profile.vault");
    let existing = dir.path().join("existing.backup");
    std::fs::write(&existing, b"do-not-clobber").expect("seed existing file");

    // backup-vault refuses an existing destination before touching the vault.
    let clobber = Command::new(env!("CARGO_BIN_EXE_intralink"))
        .arg("--vault")
        .arg(&vault)
        .arg("backup-vault")
        .arg("--output")
        .arg(&existing)
        .output()
        .expect("backup-vault existing");
    assert!(!clobber.status.success());
    assert_eq!(std::fs::read(&existing).unwrap(), b"do-not-clobber");
    assert!(!vault.exists());

    // restore-vault refuses missing backup and refuses overwriting existing vault.
    let missing = Command::new(env!("CARGO_BIN_EXE_intralink"))
        .arg("--vault")
        .arg(&vault)
        .arg("restore-vault")
        .arg("--input")
        .arg(dir.path().join("missing.vault"))
        .output()
        .expect("restore-vault missing");
    assert!(!missing.status.success());

    std::fs::write(&vault, b"existing-vault").expect("seed vault");
    let overwrite = Command::new(env!("CARGO_BIN_EXE_intralink"))
        .arg("--vault")
        .arg(&vault)
        .arg("restore-vault")
        .arg("--input")
        .arg(&existing)
        .output()
        .expect("restore-vault overwrite");
    assert!(!overwrite.status.success());
    assert_eq!(std::fs::read(&vault).unwrap(), b"existing-vault");

    // set-rendezvous rejects insecure HTTP, URL paths, and conflicting flags before prompting.
    let fresh_vault = dir.path().join("fresh.vault");
    for bad in [
        vec!["set-rendezvous"],
        vec![
            "set-rendezvous",
            "--origin",
            "https://relay.example.org",
            "--clear",
        ],
        vec!["set-rendezvous", "--origin", "http://relay.example.org"],
        vec![
            "set-rendezvous",
            "--origin",
            "https://relay.example.org/custom-path",
        ],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_intralink"))
            .arg("--vault")
            .arg(&fresh_vault)
            .args(&bad)
            .output()
            .expect("set-rendezvous invalid");
        assert!(!out.status.success(), "expected failure for {bad:?}");
        assert!(!fresh_vault.exists());
    }
}
