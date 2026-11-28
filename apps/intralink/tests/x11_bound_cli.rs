#![cfg(all(target_os = "linux", feature = "input-x11-preview"))]
use std::process::Command;
fn stdout(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_intralink"))
        .args(args)
        .output()
        .expect("Run fixture CLI");
    assert!(out.status.success(), "{args:?}");
    String::from_utf8(out.stdout).expect("UTF-8 CLI output")
}

#[test]
fn x11_bound_modes_are_explicit_and_never_downgrade_to_legacy_discovery() {
    assert!(stdout(&["input", "--help"]).contains("display-info"));
    assert!(stdout(&["input", "host", "--help"]).contains("--bound-display"));
    assert!(stdout(&["input", "workspace", "--help"]).contains("--bound-display"));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profile.vault");
    for (args, conflict) in [
        (
            vec![
                "input",
                "host",
                "--bind",
                "192.168.1.20:45101",
                "--controller",
                "base",
                "--bound-display",
            ],
            false,
        ),
        (
            vec![
                "input",
                "host",
                "--bind",
                "192.168.1.20:45101",
                "--controller",
                "base",
                "--bound-display",
                "--advertise-lan",
            ],
            true,
        ),
        (
            vec![
                "input",
                "workspace",
                "--device",
                "client",
                "--bound-display",
            ],
            false,
        ),
        (
            vec![
                "input",
                "workspace",
                "--device",
                "client",
                "--bound-display",
                "--lan",
            ],
            true,
        ),
        (vec!["input", "display-info"], false),
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_intralink"))
            .arg("--vault")
            .arg(&path)
            .args(&args)
            .output()
            .unwrap();
        assert!(!result.status.success(), "{args:?}");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr.contains(if conflict {
                "cannot be used with"
            } else {
                "local interactive terminal"
            }),
            "{stderr}"
        );
    }
}
