"""Owner-selected generated Android shared native JNI fixture (no real capture)."""
import argparse
import os
from pathlib import Path
import re
import subprocess
import time
from urllib.parse import urlsplit

from verify_android_lan_probe import Process, RUNNER


def native_origin(value):
    if not re.fullmatch(r"https://[A-Za-z0-9.-]+(?::[0-9]{1,5})?/?", value):
        raise argparse.ArgumentTypeError("Use an explicit trusted HTTPS DNS/IPv4 origin")
    try:
        parsed = urlsplit(value)
        if parsed.port is not None and not 1 <= parsed.port <= 65535:
            raise ValueError("port")
    except ValueError as error:
        raise argparse.ArgumentTypeError("Invalid HTTPS origin port") from error
    return value


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--serial", required=True)
    parser.add_argument("--online-relay", required=True, type=native_origin)
    parser.add_argument("--controller", required=True, type=Path)
    parser.add_argument("--confirm-test-device", action="store_true", required=True,
                        help="Explicitly confirm an owner-selected dedicated Android test device")
    args = parser.parse_args()
    if not args.controller.is_file():
        parser.error("Exact compiled shared controller required")
    sdk = os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT")
    if not sdk and os.name == "nt":
        sdk = str(Path(os.environ["LOCALAPPDATA"]) / "Android" / "Sdk")
    if not sdk:
        parser.error("Configure Android SDK")
    adb = str(Path(sdk) / "platform-tools" / ("adb.exe" if os.name == "nt" else "adb"))
    if subprocess.check_output([adb, "-s", args.serial, "get-state"], text=True,
                               timeout=10).strip() != "device":
        raise RuntimeError("Selected test device unavailable")
    controller = Process([str(args.controller.resolve()), "--native", args.online_relay])
    android = None
    try:
        base = controller.until(r"SHARED_BASE_ID ([0-9a-f]{64})$",
                                time.monotonic() + 35, "BASE")[1]
        android = Process([adb, "-s", args.serial, "shell", "am", "instrument", "-w", "-r",
                           "-e", "sharedNative", "true", "-e", "onlineRelay", args.online_relay,
                           "-e", "peerId", base, RUNNER])
        peer = android.until(r"SHARED_ANDROID_ID ([0-9a-f]{64})$",
                             time.monotonic() + 55, "Android")[1]
        controller.proc.stdin.write(peer + "\n")
        controller.proc.stdin.flush()
        deadline = time.monotonic() + 45
        base_result = controller.until(r"SHARED_BASE_PASSED frames=(\d+) records=8 canvas_then_screen=true exact_pixels=true",
                                       deadline, "BASE")
        client_result = android.until(r"SHARED_ANDROID_PASSED frames=(\d+) records=8 canvas_then_screen=true released=true revoked=true",
                                      deadline, "Android")
        if base_result[1] != client_result[1] or int(base_result[1]) < 2:
            raise RuntimeError("Changed frame count mismatch")
        android.until(r"INSTRUMENTATION_CODE: -1$", deadline, "Android")
        if controller.proc.wait(timeout=5) != 0 or android.proc.wait(timeout=5) != 0:
            raise RuntimeError("Nonzero fixture exit")
        print(f"ANDROID_SHARED_GENERATED_PASS frames={base_result[1]} records=8 "
              "exact_pixels=true independent_cleanup=true")
    finally:
        if android:
            android.close()
        controller.close()


if __name__ == "__main__":
    main()
