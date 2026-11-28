"""Verify an installed Android candidate and run bounded, local physical fixtures.

Explicit owner-selected test device only. No installation, user vault reads,
permission changes, personal screen capture, network sessions or OS input.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

from verify_android_lan_probe import RUNNER

PACKAGE = "org.intralink.android"
DEBUG = "intralink-android-capture-debug.apk"
TEST = "intralink-android-capture-instrumentation.apk"
COMMON = {
    "android-arm64-notices.zip", "android-x86_64-notices.zip",
    "android-jvm-notices.zip", "ANDROID.md", "CANDIDATE.json",
    DEBUG, TEST, "LICENSE",
}
FIXTURES = {
    "sharedConsent": ("SHARED_CONSENT_PASSED default_unchecked=true secure_review=true independent_stops=true exclusive_reservation=true",),
    "canvasLifecycle": ("CANVAS_LIFECYCLE_PASSED stale_targets=true expired_delivery=true release=true horizontal_scroll=true",),
    "connectionUx": ("CONNECTION_UX_PASSED base_qr_roundtrip=true role_specific=true wrong_kind_rejected=true native_no_address=true lan_available=true review_read_only=true signed_v2_exchange=true replay_rejected=true",),
    "screenLifecycle": ("SCREEN_LIFECYCLE_PASSED reviewed_geometry=true cancel_before_claim=true stale_isolation=true navigation_after_attach=true cleanup_exclusive=true",),
    "default": (
        "IntraLink JNI onboarding: PASSED",
        "IntraLink AVC buffer boundary: PASSED",
        "IntraLink SPS metadata boundary: PASSED",
        "IntraLink Android software decoder fixture: PASSED;",
        "IntraLink Android Surface RGBA/JPEG: PASSED",
    ),
    "encoderFixture": ("IntraLink physical Surface AVC encoder: PASSED;",),
}


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def candidate(directory, revision):
    if not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise ValueError("Expected exact lowercase Git revision")
    manifest = {}
    for line in (directory / "SHA256SUMS.txt").read_text(encoding="utf-8").splitlines():
        match = re.fullmatch(r"([0-9a-f]{64})  ([A-Za-z0-9_.-]+)", line)
        if not match or match[2] in manifest or match[2] in (".", ".."):
            raise ValueError("Malformed or duplicate candidate checksum")
        manifest[match[2]] = match[1]
    if len(manifest) != 10 or not COMMON.issubset(manifest):
        raise ValueError("Incomplete Android candidate inventory")
    for name, expected in manifest.items():
        path = directory / name
        if path.is_symlink() or not path.is_file() or digest(path) != expected:
            raise ValueError(f"Candidate hash mismatch: {name}")
    metadata = json.loads((directory / "CANDIDATE.json").read_text(encoding="utf-8"))
    if (metadata.get("validation_source_revision") != revision
            or metadata.get("source_clean_at_validation") is not True
            or metadata.get("debug_and_test_signed") is not True
            or not isinstance(metadata.get("release_signed"), bool)):
        raise ValueError("Candidate revision, provenance or signature metadata mismatch")
    suffix = "" if metadata["release_signed"] else "-unsigned"
    if set(manifest) != COMMON | {
        f"intralink-android-capture-release{suffix}.apk",
        f"intralink-android-capture-release{suffix}.aab",
    }:
        raise ValueError("Unexpected candidate files")
    if (type(metadata.get("version_code")) is not int
            or metadata["version_code"] <= 0
            or not isinstance(metadata.get("version"), str)
            or not metadata["version"]
            or not isinstance(metadata.get("abis"), list)
            or not metadata["abis"]
            or any(abi not in ("arm64-v8a", "x86_64") for abi in metadata["abis"])
            or len(set(metadata["abis"])) != len(metadata["abis"])):
        raise ValueError("Invalid candidate version or ABI metadata")
    return metadata, manifest


def installed_path(output, package):
    match = re.fullmatch(
        r"package:(/data/app/[A-Za-z0-9_~.+=/-]+/base\.apk)", output.strip()
    )
    if not match:
        raise ValueError("Require one installed, unsplit base APK")
    path = match[1]
    if ".." in path.split("/") or not path.split("/")[-2].startswith(package + "-"):
        raise ValueError("Unexpected installed APK path")
    return path


def fixture_result(mode, output):
    codes = re.findall(r"(?m)^INSTRUMENTATION_CODE: (-?\d+)\s*$", output)
    if codes != ["-1"] or "FAILED" in output or "INSTRUMENTATION_FAILED" in output:
        raise RuntimeError(f"{mode} fixture failed: {output[-1400:]}")
    lines = output.splitlines()
    def matches(line, marker):
        # Consent/state markers are complete assertions. Only the measured
        # codec reports have an explicitly variable metrics suffix.
        if marker.endswith(";"):
            return line.startswith(marker + " ") and bool(line[len(marker):].strip())
        return line == marker
    if any(sum(matches(line, marker) for line in lines) != 1
           for marker in FIXTURES[mode]):
        raise RuntimeError(f"{mode} fixture did not return all expected evidence")
    return [line for line in lines if any(matches(line, marker) for marker in FIXTURES[mode])]


class Device:
    def __init__(self, adb, serial):
        self.command = [str(adb), "-s", serial]

    def run(self, *args, timeout=20):
        result = subprocess.run(self.command + list(args), capture_output=True,
                                text=True, encoding="utf-8", errors="replace",
                                check=True, timeout=timeout)
        return result.stdout.strip()

    def shell(self, *args, timeout=20):
        return self.run("shell", *args, timeout=timeout)

    def require_physical(self, metadata):
        if self.run("get-state") != "device":
            raise RuntimeError("Selected ADB device not authorized")
        hardware = self.shell("getprop", "ro.hardware")
        if not hardware or hardware in ("ranchu", "goldfish") or (
                self.shell("getprop", "ro.kernel.qemu") == "1"):
            raise RuntimeError("Physical Android test device required")
        sdk = self.shell("getprop", "ro.build.version.sdk")
        abi = self.shell("getprop", "ro.product.cpu.abi")
        if not sdk.isdigit() or int(sdk) < 26 or abi not in metadata["abis"]:
            raise RuntimeError("Unsupported Android SDK or ABI")
        print(f"DEVICE_PHYSICAL sdk={sdk} abi={abi}", flush=True)

    def verify_installed(self, manifest):
        for package, filename in ((PACKAGE, DEBUG), (PACKAGE + ".test", TEST)):
            path = installed_path(self.shell("pm", "path", package), package)
            result = self.shell("sha256sum", path)
            match = re.fullmatch(r"([0-9a-f]{64})\s+" + re.escape(path), result)
            if not match or match[1] != manifest[filename]:
                raise RuntimeError(f"Installed APK differs from candidate: {package}")

    def require_idle(self):
        projection = self.shell("dumpsys", "media_projection")
        services = self.shell("dumpsys", "activity", "services", PACKAGE)
        if not re.search(r"Media Projection:\s*null\s*$", projection) or "(nothing)" not in services:
            raise RuntimeError("Projection or IntraLink service is not idle")

    def fixture(self, mode):
        arguments = [] if mode == "default" else ["-e", mode, "true"]
        output = self.shell("am", "instrument", "-w", "-r", *arguments, RUNNER,
                            timeout=90)
        for line in fixture_result(mode, output):
            print(line, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--serial", required=True)
    parser.add_argument("--candidate", required=True, type=Path)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--confirm-test-device", action="store_true", required=True)
    parser.add_argument("--with-connection-ux", action="store_true",
                        help="Require the Preview.25+ role-specific connection UI/QR fixture")
    parser.add_argument("--with-screen-lifecycle", action="store_true",
                        help="Require the Preview.23+ local screen lifecycle fixture")
    parser.add_argument("--with-encoder", action="store_true",
                        help="Also require the device's generated 1080p AVC encoder fixture")
    args = parser.parse_args()
    metadata, manifest = candidate(args.candidate, args.revision)
    sdk = os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT")
    if not sdk and os.name == "nt" and "LOCALAPPDATA" in os.environ:
        sdk = str(Path(os.environ["LOCALAPPDATA"]) / "Android" / "Sdk")
    if not sdk:
        parser.error("Configure Android SDK")
    adb = Path(sdk) / "platform-tools" / ("adb.exe" if os.name == "nt" else "adb")
    if not adb.is_file():
        parser.error("Android SDK platform-tools adb not found")
    device = Device(adb, args.serial)
    device.require_physical(metadata)
    device.verify_installed(manifest)
    device.require_idle()
    modes = ["sharedConsent", "canvasLifecycle", "default"]
    if args.with_screen_lifecycle:
        modes.append("screenLifecycle")
    if args.with_connection_ux:
        modes.append("connectionUx")
    if args.with_encoder:
        modes.append("encoderFixture")
    try:
        for mode in modes:
            device.fixture(mode)
    finally:
        device.require_idle()
    device.verify_installed(manifest)
    print(f"ANDROID_PHYSICAL_LOCAL_PASS revision={args.revision} "
          f"version={metadata['version']} fixtures={len(modes)} "
          "installed_apks_exact=true cleanup=true", flush=True)


if __name__ == "__main__":
    main()
