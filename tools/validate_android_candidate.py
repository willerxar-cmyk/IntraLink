"""Validate and retain an Android diagnostic candidate, not a public release."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import tempfile
import tomllib
import shutil
import struct
import subprocess
import xml.etree.ElementTree as ET
import zipfile

from build_android_native import ndk_bin

ABIS = {"arm64-v8a": 183, "x86_64": 62}
EXPORTS = {"createProfile", "openProfile", "changeRole", "renameDevice", "pairDevice", "revokeDevice",
           "initializeNetwork", "reserveProbe", "cancelProbe", "runProbe", "inspectAvc", "inspectAvcSps", "runScreen", "runInput", "reserveSharedApp", "cancelSharedLane", "runSharedApp", "inspectEnrollment", "commitEnrollment"}
PERMISSIONS = {
    "android.permission.INTERNET", "android.permission.ACCESS_NETWORK_STATE",
    "android.permission.FOREGROUND_SERVICE",
    "android.permission.FOREGROUND_SERVICE_MEDIA_PROJECTION",
    "android.permission.POST_NOTIFICATIONS",
}
ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "apps/android/app/build"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def run(*command):
    return subprocess.check_output([str(x) for x in command], encoding="utf-8", errors="replace", stderr=subprocess.STDOUT)


def sdk_tools():
    sdk = os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT")
    if not sdk and platform.system() == "Windows":
        sdk = str(Path(os.environ["LOCALAPPDATA"]) / "Android" / "Sdk")
    if not sdk:
        raise RuntimeError("Configure ANDROID_HOME")
    base = Path(sdk) / "build-tools" / "36.0.0"
    suffix = ".exe" if platform.system() == "Windows" else ""
    return base / f"aapt{suffix}", base / f"zipalign{suffix}", base / "lib/apksigner.jar"


def verify_elf(data, abi):
    if data[:6] != b"\x7fELF\x02\x01":
        raise ValueError(f"Not a little-endian ELF64 library: {abi}")
    header = struct.unpack_from("<16sHHIQQQIHHHHHH", data)
    if header[1] != 3 or header[2] != ABIS[abi] or header[9] != 56:
        raise ValueError(f"Wrong shared-object architecture: {abi}")
    phoff, phnum = header[5], header[10]
    alignments = []
    for index in range(phnum):
        kind, _, offset, vaddr, _, file_size, _, align = struct.unpack_from(
            "<IIQQQQQQ", data, phoff + index * 56
        )
        if kind == 1:
            if align < 16384 or offset % align != vaddr % align or offset + file_size > len(data):
                raise ValueError(f"ELF load alignment is not 16 KiB compatible: {abi}")
            alignments.append(align)
    if not alignments:
        raise ValueError("No ELF load segment")
    return min(alignments)


def check_exports(path):
    suffix = ".exe" if platform.system() == "Windows" else ""
    symbols = run(ndk_bin() / f"llvm-readelf{suffix}", "--dyn-syms", "--wide", path)
    actual = set(re.findall(r"Java_org_intralink_android_NativeBridge_([A-Za-z0-9_]+)\b", symbols))
    if actual != EXPORTS:
        raise ValueError(f"Unexpected JNI export set: {path.name}: {actual}")
    if "Java_org_intralink_android_NativeFixtureBridge_" in symbols:
        raise ValueError(f"Instrumentation-only LAN fixture leaked into candidate: {path.name}")


def verify_archive(path, prefix, native_digests):
    packaged_digests = {}
    with zipfile.ZipFile(path) as z:
        if z.testzip() is not None or len(z.namelist()) != len(set(z.namelist())):
            raise ValueError(f"Invalid archive: {path.name}")
        expected = {f"{prefix}lib/{abi}/libintralink_android.so" for abi in ABIS}
        actual = {n for n in z.namelist() if n.startswith(prefix + "lib/") and n.endswith(".so")}
        if actual != expected:
            raise ValueError(f"Unexpected packaged native library set: {path.name}")
        for abi in ABIS:
            name = f"{prefix}lib/{abi}/libintralink_android.so"
            data = z.read(name)
            digest = sha(data)
            if digest not in native_digests[abi].values():
                raise ValueError(f"Packaged native library does not match the current build: {path.name}: {abi}")
            packaged_digests[abi] = digest
            align = verify_elf(data, abi)
            with tempfile.TemporaryDirectory() as directory:
                library = Path(directory) / "libintralink_android.so"
                library.write_bytes(data)
                check_exports(library)
            print(f"{path.name}: {abi} {len(data)} bytes, ELF LOAD alignment {align}, SHA256 {digest}")
        signed = any(n.startswith("META-INF/") and n.upper().endswith((".RSA", ".DSA", ".EC")) for n in z.namelist())
        return signed, packaged_digests


def verify_exports():
    # AGP may strip the generated Rust library before packaging. Accept only
    # the exact build output or its reproducible NDK strip transformation.
    suffix = ".exe" if platform.system() == "Windows" else ""
    strip = ndk_bin() / f"llvm-strip{suffix}"
    digests = {}
    for abi in ABIS:
        native = BUILD / "generated/jniLibs" / abi / "libintralink_android.so"
        data = native.read_bytes()
        verify_elf(data, abi)
        check_exports(native)
        with tempfile.TemporaryDirectory() as directory:
            stripped = Path(directory) / "libintralink_android.so"
            run(strip, "--strip-unneeded", "-o", stripped, native)
            stripped_data = stripped.read_bytes()
            verify_elf(stripped_data, abi)
            check_exports(stripped)
        digests[abi] = {"generated": sha(data), "ndk_stripped": sha(stripped_data)}
    return digests


def verify_notice_graphs(notices):
    """Refuse stale or mismatched graphs after dependency changes."""
    runtime = json.loads((BUILD / "reports/runtime-dependencies.json").read_text(encoding="utf-8"))
    expected_jvm = {
        ":".join(row[k] for k in ("group", "name", "version")):
            (sha(Path(row["artifact"]).read_bytes()), sha(Path(row["pom"]).read_bytes()),
             sha(Path(row["parent_pom"]).read_bytes()) if row.get("parent_pom") else None)
        for row in runtime
    }
    if len(expected_jvm) != len(runtime):
        raise ValueError("Duplicate JVM runtime coordinates")
    registry = {(row["name"], row["version"]) for row in
                tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8"))["package"]
                if row.get("source")}
    targets = {"aarch64-linux-android", "x86_64-linux-android"}
    seen = set()
    for path in notices:
        with zipfile.ZipFile(path) as archive:
            if archive.testzip() is not None or len(archive.namelist()) != len(set(archive.namelist())):
                raise ValueError("Invalid notice archive")
            if "jvm-runtime-inventory.json" in archive.namelist():
                actual = json.loads(archive.read("jvm-runtime-inventory.json"))
                actual_jvm = {row["coordinate"]: (row["sha256"], row["pom_sha256"],
                    row.get("parent_pom_sha256")) for row in actual}
                if actual_jvm != expected_jvm or len(actual) != len(expected_jvm) or "jvm" in seen:
                    raise ValueError("Stale or duplicate JVM notice graph")
                seen.add("jvm")
            else:
                inv = json.loads(archive.read("dependency-inventory.json"))
                target = inv["target"]
                if target not in targets or target in seen or inv["package"] != "intralink-android" or inv["features"] != "":
                    raise ValueError("Unexpected native notice target or feature set")
                output = subprocess.check_output(
                    ["cargo", "tree", "-p", "intralink-android", "--target", target,
                     "-e", "normal,build", "--prefix", "none", "--format", "{p}",
                     "--charset", "ascii", "--locked", "--offline", "--no-default-features"],
                    cwd=ROOT, encoding="utf-8")
                selected = {tuple(match.groups()) for line in output.splitlines()
                            if (match := re.match(r"^([\w.-]+) v([^\s]+)", line))}
                expected = selected & registry
                actual = {(row["name"], row["version"]) for row in inv["packages"]}
                if actual != expected or len(actual) != len(inv["packages"]):
                    raise ValueError(f"Stale native notice graph: {target}")
                for row in inv["packages"]:
                    for filename in row["notice_files"]:
                        if f"licenses/{row['name']}-{row['version']}/{filename}" not in archive.namelist():
                            raise ValueError("Missing original native notice")
                seen.add(target)
    if seen != targets | {"jvm"}:
        raise ValueError("Incomplete Android notice graph")
    print(f"Verified exact JVM ({len(expected_jvm)} artifacts) and both native notice graphs")


def verify_test_manifest(badging, xml):
    if not re.search(r"(?m)^package: name='org\.intralink\.android\.test'\s", badging):
        raise ValueError("Unexpected instrumentation application identity")
    blocks = re.split(r"(?m)^\s*E: ", xml)
    runners = [block for block in blocks if block.startswith("instrumentation (")]
    if len(runners) != 1:
        raise ValueError("Expected exactly one instrumentation runner")
    runner = runners[0]
    if (not re.search(r'android:name[^=]*="org\.intralink\.android\.OnboardingInstrumentation"', runner)
            or not re.search(r'android:targetPackage[^=]*="org\.intralink\.android"', runner)):
        raise ValueError("Unexpected instrumentation runner or target package")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--notices", nargs=3, required=True, type=Path)
    parser.add_argument("--require-signed", action="store_true")
    args = parser.parse_args()
    aapt, zipalign, apksigner = sdk_tools()
    gradle = (ROOT / "apps/android/app/build.gradle").read_text(encoding="utf-8")
    version_code = int(re.search(r"\bversionCode\s*=\s*(\d+)", gradle).group(1))
    version = re.search(r"\bversionName\s*=\s*'([^']+)'", gradle).group(1)
    apk_dir = BUILD / "outputs/apk"
    debug = apk_dir / "debug/app-debug.apk"
    test = apk_dir / "androidTest/debug/app-debug-androidTest.apk"
    signed_apk = apk_dir / "release/app-release.apk"
    unsigned_apk = apk_dir / "release/app-release-unsigned.apk"
    release = signed_apk if signed_apk.is_file() else unsigned_apk
    aab = BUILD / "outputs/bundle/release/app-release.aab"
    native_digests = verify_exports()
    _, debug_digests = verify_archive(debug, "", native_digests)
    _, release_digests = verify_archive(release, "", native_digests)
    bundle_signed, bundle_digests = verify_archive(aab, "base/", native_digests)
    # The known decoder fixture belongs only to the instrumentation APK.
    asset = "assets/headless-bands-1080p.h264"
    expected_fixture = "283ab72056ae1b9edf57a6bae51edd255db01ffd72593e1b0113e6914db0cda0"
    with zipfile.ZipFile(test) as archive:
        if archive.namelist().count(asset) != 1 or sha(archive.read(asset)) != expected_fixture:
            raise ValueError("Missing or changed instrumentation-only AVC fixture")
    for path in (debug, release, aab):
        with zipfile.ZipFile(path) as archive:
            if any(name.endswith("/headless-bands-1080p.h264") for name in archive.namelist()):
                raise ValueError("Test AVC fixture leaked into runtime package")
    for apk in (debug, release, test):
        run(zipalign, "-c", "-P", "16", "4", apk)
        badging = run(aapt, "dump", "badging", apk)
        if apk == test:
            verify_test_manifest(badging, run(aapt, "dump", "xmltree", apk, "AndroidManifest.xml"))
        else:
            if not re.search(r"(?m)^package: name='org\.intralink\.android'\s", badging):
                raise ValueError("Unexpected Android application identity")
            if f"versionCode='{version_code}'" not in badging or f"versionName='{version}'" not in badging or "sdkVersion:'26'" not in badging or "targetSdkVersion:'36'" not in badging:
                raise ValueError("Unexpected application version or SDK")
            permissions = set(re.findall(r"uses-permission:\s+name='([^']+)'", run(aapt, "dump", "permissions", apk)))
            if permissions != PERMISSIONS:
                raise ValueError(f"Unexpected Android permission set: {permissions}")
            xml = run(aapt, "dump", "xmltree", apk, "AndroidManifest.xml")
            for component, kind in ((".CaptureActivity", "activity"), (".CaptureService", "service"),
                                    (".ScreenShareActivity", "activity"), (".ScreenShareService", "service"),
                                    (".InputPreviewActivity", "activity"), (".SignedPairingActivity", "activity")):
                blocks = re.split(r"(?m)^\s*E: (?:activity|service|receiver|provider) \(line=\d+\)", xml)
                matching = [block for block in blocks
                            if re.search(r'android:name[^=]*="(?:org\.intralink\.android)?' + re.escape(component) + '"', block)]
                if len(matching) != 1:
                    raise ValueError(f"Missing or duplicate capture component: {component}")
                block = matching[0]
                if not re.search(r"android:exported[^=]*=\(type 0x12\)0x0(?:\s|$)", block):
                    raise ValueError(f"Capture {kind} is exported: {component}")
                if kind == "service" and not re.search(r"android:foregroundServiceType[^=]*=\(type 0x11\)0x20(?:\s|$)", block):
                    raise ValueError("Capture service is missing the exact mediaProjection type")
    run("java", "-jar", apksigner, "verify", "--verbose", debug)
    run("java", "-jar", apksigner, "verify", "--verbose", test)
    release_signed = subprocess.run(
        ["java", "-jar", str(apksigner), "verify", "--verbose", str(release)],
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, check=False,
    ).returncode == 0
    if bundle_signed:
        run("jarsigner", "-verify", aab)
    if release_signed != bundle_signed:
        raise ValueError("Inconsistent Release APK/AAB signing")
    lint = ET.parse(BUILD / "reports/lint-results-debug.xml")
    issues = [(e.get("severity"), e.get("id")) for e in lint.findall("issue")]
    unexpected = [i for i in issues if i != ("Warning", "AndroidGradlePluginVersion")]
    if unexpected:
        raise ValueError(f"Unresolved Android lint diagnostics: {unexpected}")
    if args.require_signed and (not release_signed or issues):
        raise ValueError("Distribution gate requires authorized signatures and no lint diagnostics")
    verify_notice_graphs(args.notices)
    validation_revision = run("git", "-C", ROOT, "rev-parse", "HEAD").strip()
    validation_clean = not run("git", "-C", ROOT, "status", "--porcelain", "--untracked-files=normal").strip()
    args.output.mkdir(parents=True, exist_ok=False)
    files = {
        "intralink-android-capture-debug.apk": debug,
        "intralink-android-capture-instrumentation.apk": test,
        "intralink-android-capture-release" + (".apk" if release_signed else "-unsigned.apk"): release,
        "intralink-android-capture-release" + (".aab" if bundle_signed else "-unsigned.aab"): aab,
        "LICENSE": ROOT / "LICENSE",
        "ANDROID.md": ROOT / "docs/ANDROID.md",
    }
    for notice in args.notices:
        files[notice.name] = notice
    for name, source in files.items():
        shutil.copy2(source, args.output / name)
    info = {
        "version": version, "version_code": version_code,
        "scope": "encrypted onboarding, manual and signed v1/v2 pairing with local QR display/image import, foreground private IPv4 and explicitly approved native P2P diagnostics, local AVC diagnostic, separately consented v12 LAN and v13 native read-only screen preview and bounded entire-display navigation (Android 12L+); separate foreground LAN and native P2P app-canvas input preview; explicitly approved simultaneous native read-only screen (15 seconds) and app canvas (60 seconds), independently stoppable; no system-wide input", "abis": list(ABIS),
        "validation_source_revision": validation_revision,
        "source_clean_at_validation": validation_clean,
        "native_library_sha256": {"build": native_digests, "debug_apk": debug_digests,
                                  "release_apk": release_digests, "release_aab": bundle_digests},
        "permissions": sorted(PERMISSIONS),
        "debug_and_test_signed": True, "release_signed": release_signed,
        "lint_diagnostics": issues, "physical_runtime_qualified": False,
        "public_release": False,
    }
    (args.output / "CANDIDATE.json").write_text(json.dumps(info, indent=2) + "\n", encoding="utf-8")
    rows = []
    for path in sorted(args.output.iterdir()):
        rows.append(f"{sha(path.read_bytes())}  {path.name}")
    (args.output / "SHA256SUMS.txt").write_text("\n".join(rows) + "\n", encoding="utf-8")
    print(json.dumps(info))
    print(f"Verified local Android candidate: {args.output}")


if __name__ == "__main__":
    main()
