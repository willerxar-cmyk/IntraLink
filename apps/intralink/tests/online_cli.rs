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
            "interactive graphical terminal",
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

#[test]
fn online_cohort_selection_is_bounded_and_never_mutates_unattended() {
    let directory = tempfile::tempdir().unwrap();
    let vault = directory.path().join("profile.vault");
    let common = [
        "control-desktop",
        "--bound-display",
        "--online-relay",
        "https://relay.example.org",
    ];
    for (names, expected) in [
        (vec!["one", "two"], "interactive graphical terminal"),
        (vec!["one", "one"], "Duplicate CLIENT selection"),
        (
            vec!["1", "2", "3", "4", "5", "6", "7", "8"],
            "interactive graphical terminal",
        ),
        (
            vec!["1", "2", "3", "4", "5", "6", "7", "8", "9"],
            "Select 1-8 paired CLIENTs",
        ),
    ] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_intralink"));
        command.arg("--vault").arg(&vault).args(common);
        for name in names {
            command.args(["--device", name]);
        }
        let out = command.output().unwrap();
        assert!(!out.status.success());
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(expected),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
    }
}

#[test]
fn explicit_tailnet_requires_bound_mode_and_excludes_other_routes() {
    let directory = tempfile::tempdir().unwrap();
    let vault = directory.path().join("profile.vault");
    let relay = "https://relay.example.org";
    for (args, expected) in [
        (
            vec![
                "control-desktop",
                "--choose",
                "--tailnet",
                "--bound-display",
            ],
            "interactive graphical terminal",
        ),
        (
            vec![
                "client-desktop",
                "--controller",
                "base",
                "--tailnet",
                "--bound-display",
                "--bind",
                "100.64.0.2:45100",
            ],
            "interactive graphical terminal",
        ),
        (
            vec!["control-desktop", "--choose", "--tailnet"],
            "--bound-display",
        ),
        (
            vec![
                "client-desktop",
                "--controller",
                "base",
                "--tailnet",
                "--bind",
                "100.64.0.2:45100",
            ],
            "--bound-display",
        ),
        (
            vec![
                "client-desktop",
                "--controller",
                "base",
                "--tailnet",
                "--bound-display",
            ],
            "--bind",
        ),
        (
            vec![
                "control-desktop",
                "--choose",
                "--tailnet",
                "--bound-display",
                "--online-relay",
                relay,
            ],
            "cannot be used with",
        ),
        (
            vec![
                "control-desktop",
                "--choose",
                "--tailnet",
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
                "--tailnet",
                "--bound-display",
                "--bind",
                "100.64.0.2:45100",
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
                "--tailnet",
                "--bound-display",
                "--online-relay",
                relay,
            ],
            "cannot be used with",
        ),
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_intralink"))
            .arg("--vault")
            .arg(&vault)
            .args(&args)
            .output()
            .unwrap();
        assert!(!result.status.success(), "{args:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(expected),
            "{args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
    }
    let result = Command::new(env!("CARGO_BIN_EXE_intralink"))
        .args(["tailnet-check", "--help"])
        .output()
        .unwrap();
    assert!(result.status.success());
}

#[test]
fn tailnet_edges_are_opt_in_only_and_need_multiple_paired_clients() {
    let directory = tempfile::tempdir().unwrap();
    let vault = directory.path().join("profile.vault");
    for (args, expected) in [
        (
            vec![
                "control-desktop",
                "--choose",
                "--bound-display",
                "--tailnet-edges",
                "--input-port",
                "45101",
            ],
            "cannot be used with",
        ),
        (
            vec![
                "control-desktop",
                "--choose",
                "--bound-display",
                "--tailnet-edges",
                "--online-relay",
                "https://relay.example.org",
            ],
            "cannot be used with",
        ),
        (
            vec![
                "control-desktop",
                "--choose",
                "--bound-display",
                "--tailnet-edges",
            ],
            "--tailnet",
        ),
        (
            vec![
                "control-desktop",
                "--device",
                "one",
                "--tailnet",
                "--bound-display",
                "--tailnet-edges",
            ],
            "at least two selected CLIENTs",
        ),
        (
            vec![
                "control-desktop",
                "--device",
                "one",
                "--device",
                "two",
                "--tailnet",
                "--bound-display",
                "--tailnet-edges",
            ],
            "interactive graphical terminal",
        ),
        (
            vec![
                "control-desktop",
                "--choose",
                "--tailnet",
                "--bound-display",
                "--tailnet-edges",
            ],
            "interactive graphical terminal",
        ),
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_intralink"))
            .arg("--vault")
            .arg(&vault)
            .args(&args)
            .output()
            .unwrap();
        assert!(!result.status.success(), "{args:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(expected),
            "{args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
    }
}

#[test]
fn native_peer_requires_explicit_https_bootstrap_bound_lanes_and_local_review() {
    let dir = tempfile::tempdir().unwrap();
    let vault = dir.path().join("profile.vault");
    for (args, expected) in [
        (
            vec![
                "control-desktop",
                "--choose",
                "--native-peer",
                "--bound-display",
            ],
            "--online-relay",
        ),
        (
            vec![
                "control-desktop",
                "--choose",
                "--native-peer",
                "--online-relay",
                "https://relay.example.org",
            ],
            "--bound-display",
        ),
        (
            vec![
                "control-desktop",
                "--choose",
                "--native-peer",
                "--online-relay",
                "http://relay.example.org",
                "--bound-display",
            ],
            "HTTPS",
        ),
        (
            vec![
                "control-desktop",
                "--choose",
                "--native-peer",
                "--tailnet",
                "--online-relay",
                "https://relay.example.org",
                "--bound-display",
            ],
            "cannot be used with",
        ),
        (
            vec![
                "control-desktop",
                "--choose",
                "--native-peer",
                "--online-relay",
                "https://relay.example.org",
                "--bound-display",
            ],
            "interactive graphical terminal",
        ),
        (
            vec![
                "client-desktop",
                "--controller",
                "base",
                "--native-peer",
                "--online-relay",
                "https://relay.example.org",
                "--bound-display",
            ],
            "interactive graphical terminal",
        ),
        (
            vec![
                "client-desktop",
                "--controller",
                "base",
                "--native-peer",
                "--online-relay",
                "https://relay.example.org",
                "--bound-display",
                "--bind",
                "192.168.0.2:45100",
            ],
            "cannot be used with",
        ),
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_intralink"))
            .arg("--vault")
            .arg(&vault)
            .args(&args)
            .output()
            .unwrap();
        assert!(!result.status.success(), "{args:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(expected),
            "{args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}

#[test]
fn native_spatial_preview_requires_native_route_and_multiple_clients() {
    let dir = tempfile::tempdir().unwrap();
    let vault = dir.path().join("profile.vault");
    for (args, expected) in [
        (
            vec![
                "control-desktop",
                "--choose",
                "--native-edges",
                "--bound-display",
                "--online-relay",
                "https://relay.example.org",
            ],
            "--native-peer",
        ),
        (
            vec![
                "control-desktop",
                "--choose",
                "--tailnet",
                "--native-edges",
                "--bound-display",
            ],
            "cannot be used with",
        ),
        (
            vec![
                "control-desktop",
                "--device",
                "one",
                "--native-peer",
                "--native-edges",
                "--bound-display",
                "--online-relay",
                "https://relay.example.org",
            ],
            "at least two selected CLIENTs",
        ),
        (
            vec![
                "control-desktop",
                "--choose",
                "--native-peer",
                "--native-edges",
                "--bound-display",
                "--online-relay",
                "https://relay.example.org",
            ],
            "interactive graphical terminal",
        ),
        (
            vec![
                "control-desktop",
                "--device",
                "one",
                "--device",
                "two",
                "--native-peer",
                "--native-edges",
                "--bound-display",
                "--online-relay",
                "https://relay.example.org",
            ],
            "interactive graphical terminal",
        ),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_intralink"))
            .arg("--vault")
            .arg(&vault)
            .args(&args)
            .output()
            .unwrap();
        assert!(!output.status.success(), "{args:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(expected),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}

#[test]
fn parallel_media_requires_bound_jpeg_direct_and_local_review() {
    let dir = tempfile::tempdir().unwrap();
    let vault = dir.path().join("profile.vault");
    for role in ["client-desktop", "control-desktop"] {
        let help = Command::new(env!("CARGO_BIN_EXE_intralink"))
            .args([role, "--help"])
            .output()
            .unwrap();
        assert!(help.status.success());
        assert!(String::from_utf8_lossy(&help.stdout).contains("--parallel-media"));
        for (options, expected) in [
            (vec!["--codec", "jpeg"], "--bound-display"),
            (
                vec!["--bound-display", "--codec", "compact"],
                "Parallel media requires",
            ),
            (
                vec!["--bound-display", "--codec", "jpeg"],
                "interactive graphical terminal",
            ),
            (
                vec![
                    "--bound-display",
                    "--codec",
                    "jpeg",
                    "--online-relay",
                    "https://relay.example.org",
                ],
                "cannot be used with",
            ),
            (
                vec!["--bound-display", "--codec", "jpeg", "--tailnet"],
                "cannot be used with",
            ),
        ] {
            let mut command = Command::new(env!("CARGO_BIN_EXE_intralink"));
            command
                .arg("--vault")
                .arg(&vault)
                .args([role, "--parallel-media"]);
            if role == "client-desktop" {
                command.args(["--controller", "base"]);
                if !options.contains(&"--online-relay") {
                    command.args(["--bind", "192.168.1.20:45100"]);
                }
            } else {
                command.args(["--device", "client"]);
            }
            if !options.contains(&"--online-relay") && !options.contains(&"--tailnet") {
                command.args(["--input-port", "45101"]);
            }
            let out = command.args(&options).output().unwrap();
            let error = String::from_utf8_lossy(&out.stderr);
            assert!(!out.status.success(), "{role} {options:?}");
            assert!(error.contains(expected), "{role} {options:?}: {error}");
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        }
    }
}

#[test]
fn local_parallel_media_window_is_explicit_bounded_and_unattended_review_fails() {
    let dir = tempfile::tempdir().unwrap();
    let vault = dir.path().join("profile.vault");
    let help = Command::new(env!("CARGO_BIN_EXE_intralink"))
        .args(["client-desktop", "--help"])
        .output()
        .unwrap();
    assert!(help.status.success());
    let help = String::from_utf8_lossy(&help.stdout);
    assert!(help.contains("--media-window"));
    assert!(help.contains("--adaptive-media-window"));
    let mut cases = vec![
        (vec!["--adaptive-media-window"], "--parallel-media"),
        (
            vec![
                "--parallel-media",
                "--adaptive-media-window",
                "--media-window",
                "1",
            ],
            "maximum of at least two",
        ),
        (
            vec![
                "--parallel-media",
                "--adaptive-media-window",
                "--media-window",
                "2",
            ],
            "interactive graphical terminal",
        ),
        (
            vec!["--parallel-media", "--adaptive-media-window"],
            "interactive graphical terminal",
        ),
        (vec!["--media-window", "2"], "--parallel-media"),
        (
            vec!["--parallel-media", "--media-window", "0"],
            "invalid value",
        ),
        (
            vec!["--parallel-media", "--media-window", "9"],
            "invalid value",
        ),
        (
            vec!["--parallel-media", "--media-window", "2"],
            "interactive graphical terminal",
        ),
        (
            vec!["--parallel-media", "--media-window", "8"],
            "interactive graphical terminal",
        ),
    ];
    #[cfg(target_os = "windows")]
    {
        assert!(help.contains("--precise-pacing"));
        cases.push((vec!["--precise-pacing"], "--parallel-media"));
        cases.push((
            vec![
                "--parallel-media",
                "--precise-pacing",
                "--media-window",
                "2",
            ],
            if cfg!(feature = "wgc-preview") {
                "interactive graphical terminal"
            } else {
                "Precise pacing requires Windows wgc-preview"
            },
        ));
    }
    #[cfg(target_os = "linux")]
    {
        assert!(!help.contains("--precise-pacing"));
        cases.push((
            vec!["--parallel-media", "--precise-pacing"],
            "unexpected argument",
        ));
    }
    for (args, expected) in cases {
        let out = Command::new(env!("CARGO_BIN_EXE_intralink"))
            .arg("--vault")
            .arg(&vault)
            .args([
                "client-desktop",
                "--controller",
                "base",
                "--bind",
                "192.168.1.20:45100",
                "--input-port",
                "45101",
                "--bound-display",
                "--codec",
                "jpeg",
            ])
            .args(&args)
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{args:?}");
        assert!(error.contains(expected), "{args:?}: {error}");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
