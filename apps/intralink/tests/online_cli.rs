#![cfg(any(
    all(target_os = "windows", feature = "input-preview"),
    all(
        target_os = "linux",
        feature = "input-x11-preview",
        feature = "desktop-preview"
    )
))]

use std::process::Command;

#[test]
fn online_route_requires_local_approval_and_bound_protocol() {
    let directory = tempfile::tempdir().expect("Temporary vault directory");
    let vault = directory.path().join("profile.vault");
    let relay = "https://relay.example.org";
    for (args, expected) in [
        (
            vec![
                "control-desktop",
                "--device",
                "client",
                "--online-relay",
                relay,
                "--bound-display",
            ],
            "interactive graphical terminal",
        ),
        (
            vec![
                "client-desktop",
                "--controller",
                "base",
                "--online-relay",
                relay,
                "--bound-display",
            ],
            "interactive graphical terminal",
        ),
        (
            vec![
                "control-desktop",
                "--device",
                "client",
                "--online-relay",
                relay,
            ],
            "--bound-display",
        ),
        (
            vec![
                "client-desktop",
                "--controller",
                "base",
                "--online-relay",
                relay,
            ],
            "--bound-display",
        ),
        (
            vec![
                "control-desktop",
                "--device",
                "client",
                "--online-relay",
                relay,
                "--bound-display",
                "--input-port",
                "45101",
            ],
            "cannot be used with",
        ),
        (
            vec![
                "client-desktop",
                "--controller",
                "base",
                "--online-relay",
                relay,
                "--bound-display",
                "--bind",
                "192.168.1.20:45100",
            ],
            "cannot be used with",
        ),
        (
            vec![
                "control-desktop",
                "--choose",
                "--online-relay",
                relay,
                "--bound-display",
            ],
            "cannot be used with",
        ),
        (
            vec![
                "client-desktop",
                "--controller",
                "base",
                "--online-relay",
                "http://relay.example.org",
                "--bound-display",
            ],
            "invalid value",
        ),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_intralink"))
            .arg("--vault")
            .arg(&vault)
            .args(&args)
            .output()
            .expect("Run CLI");
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{args:?}");
        assert!(error.contains(expected), "{args:?}: {error}");
        assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn x11_online_never_registers_for_multiple_client_selection() {
    let directory = tempfile::tempdir().unwrap();
    let vault = directory.path().join("profile.vault");
    let out = Command::new(env!("CARGO_BIN_EXE_intralink"))
        .arg("--vault")
        .arg(&vault)
        .args([
            "control-desktop",
            "--device",
            "one",
            "--device",
            "two",
            "--bound-display",
            "--online-relay",
            "https://relay.example.org",
        ])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("one explicit paired CLIENT"));
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
}
