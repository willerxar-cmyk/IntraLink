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

#[cfg(feature = "desktop-preview")]
#[test]
fn combined_x11_client_is_explicit_and_unattended_review_is_rejected() {
    let help = stdout(&["client-desktop", "--help"]);
    assert!(help.contains("--bound-display") && help.contains("--input-port"));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profile.vault");
    for args in [
        vec![
            "client-desktop",
            "--controller",
            "base",
            "--bind",
            "192.168.1.20:45100",
            "--input-port",
            "45101",
            "--bound-display",
        ],
        vec![
            "client-desktop",
            "--controller",
            "base",
            "--bind",
            "192.168.1.20:45100",
            "--input-port",
            "45100",
            "--bound-display",
        ],
        vec![
            "client-desktop",
            "--controller",
            "base",
            "--bind",
            "192.168.1.20:45100",
            "--input-port",
            "45101",
        ],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_intralink"))
            .arg("--vault")
            .arg(&path)
            .args(&args)
            .output()
            .unwrap();
        assert!(!result.status.success(), "{args:?}");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        assert!(String::from_utf8_lossy(&result.stderr).contains("interactive graphical terminal"));
    }
}

#[cfg(feature = "desktop-preview")]
#[test]
fn combined_x11_base_requires_explicit_local_interaction_and_distinct_selection() {
    let help = stdout(&["control-desktop", "--help"]);
    assert!(
        help.contains("--bound-display")
            && help.contains("--choose")
            && help.contains("--device")
            && help.contains("--max-height")
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profile.vault");
    for args in [
        vec![
            "control-desktop",
            "--choose",
            "--input-port",
            "45101",
            "--bound-display",
        ],
        vec![
            "control-desktop",
            "--device",
            "a",
            "--device",
            "b",
            "--input-port",
            "45101",
            "--bound-display",
        ],
        vec!["control-desktop", "--device", "a", "--input-port", "45101"],
        vec![
            "control-desktop",
            "--choose",
            "--device",
            "a",
            "--input-port",
            "45101",
            "--bound-display",
        ],
        vec![
            "control-desktop",
            "--choose",
            "--input-port",
            "0",
            "--bound-display",
        ],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_intralink"))
            .arg("--vault")
            .arg(&path)
            .args(&args)
            .output()
            .unwrap();
        assert!(!result.status.success(), "{args:?}");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        if !(args.contains(&"0") || args.contains(&"--choose") && args.contains(&"--device")) {
            assert!(
                String::from_utf8_lossy(&result.stderr).contains("interactive graphical terminal")
            );
        }
    }
}

#[test]
fn entry_cue_is_explicit_bound_only_and_cannot_bypass_local_review() {
    let help = stdout(&["input", "host", "--help"]);
    assert!(help.contains("--entry-portal") && help.contains("reduced") && help.contains("off"));
    let dir = tempfile::tempdir().unwrap();
    let vault = dir.path().join("profile.vault");
    for bound in [false, true] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_intralink"));
        command.arg("--vault").arg(&vault).args([
            "input",
            "host",
            "--bind",
            "192.168.1.20:45101",
            "--controller",
            "base",
            "--entry-portal",
            "full",
        ]);
        if bound {
            command.arg("--bound-display");
        }
        let out = command.output().unwrap();
        assert!(!out.status.success());
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(
            error.contains(if bound {
                "local interactive terminal"
            } else {
                "--bound-display"
            }),
            "{error}"
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
    #[cfg(feature = "desktop-preview")]
    assert!(stdout(&["client-desktop", "--help"]).contains("--entry-portal"));
}
