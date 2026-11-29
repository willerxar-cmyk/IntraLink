//! Process-level admission tests: no real vault, approval or capture.
#![cfg(all(
    feature = "desktop-preview",
    any(target_os = "windows", target_os = "linux")
))]
use std::process::Command;

#[test]
fn precise_share_pacing_rejects_invalid_requests_before_unlock() {
    let base = [
        "share-desktop",
        "--bind",
        "127.0.0.1:12345",
        "--controller",
        "test",
        "--monitor",
        "1",
        "--precise-pacing",
    ];
    for (args, expected) in [
        (vec![], "required"),
        (vec!["--pipeline"], "required"),
        (
            vec!["--pipeline", "--fixed-quality", "--capture", "snapshot"],
            "Precise pacing requires",
        ),
        (
            vec!["--pipeline", "--fixed-quality", "--capture", "auto"],
            "Precise pacing requires",
        ),
        (
            vec![
                "--pipeline",
                "--fixed-quality",
                "--capture",
                "wgc",
                "--negotiate-profile",
            ],
            "cannot be used with",
        ),
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_intralink"))
            .args(base)
            .args(&args)
            .output()
            .expect("Check precise pacing CLI");
        assert!(!result.status.success(), "{args:?}");
        let err = String::from_utf8_lossy(&result.stderr);
        assert!(err.contains(expected), "{args:?}: {err}");
    }
    #[cfg(not(all(
        target_os = "windows",
        feature = "wgc-preview",
        feature = "input-preview"
    )))]
    {
        let result = Command::new(env!("CARGO_BIN_EXE_intralink"))
            .args(base)
            .args(["--pipeline", "--fixed-quality", "--capture", "wgc"])
            .output()
            .expect("Check unsupported native pacing");
        assert!(!result.status.success());
        assert!(
            String::from_utf8_lossy(&result.stderr).contains("guarded Windows WGC desktop build")
        );
    }
}

#[test]
fn staged_pipeline_and_fidelity_are_explicit_bounded_diagnostics() {
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_intralink"))
            .arg("desktop-profile-check")
            .args(args)
            .output()
            .expect("Parse diagnostic policy")
    };
    let help = run(&["--help"]);
    assert!(help.status.success());
    let help = String::from_utf8_lossy(&help.stdout);
    assert!(help.contains("--pipeline-staged") && help.contains("--pipeline-verify"));
    for flag in ["--pipeline-staged", "--pipeline-verify"] {
        let result = run(&[flag]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("required"));
        let result = run(&["--staged-readback", "--pipeline-records", "60", flag]);
        assert!(!result.status.success());
    }
    let result = run(&[
        "--pipeline",
        "--pipeline-records",
        "1200",
        "--pipeline-verify",
    ]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("exactly 60 records"));
    #[cfg(not(all(target_os = "windows", feature = "wgc-preview")))]
    {
        let result = run(&[
            "--pipeline",
            "--pipeline-records",
            "60",
            "--pipeline-staged",
            "--precise-pacing",
            "--pipeline-verify",
        ]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("requires Windows wgc-preview"));
    }
}
