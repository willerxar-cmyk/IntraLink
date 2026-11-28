#![cfg(all(target_os = "windows", feature = "desktop-preview"))]
use std::process::Command;

#[test]
fn local_media_duration_is_bounded_and_exclusive_with_sample_count() {
    let exe = env!("CARGO_BIN_EXE_intralink");
    let help = Command::new(exe)
        .args(["desktop-media-check", "--help"])
        .output()
        .unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("--seconds"));
    for (args, expected) in [
        (vec!["--seconds", "0"], "invalid value"),
        (vec!["--seconds", "31"], "invalid value"),
        (
            vec!["--seconds", "20", "--samples", "120"],
            "cannot be used with",
        ),
    ] {
        let out = Command::new(exe)
            .arg("desktop-media-check")
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains(expected));
    }
}
