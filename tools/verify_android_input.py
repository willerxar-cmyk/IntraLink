"""Physical desktop BASE -> Android LAN or native P2P app input acceptance.
No system input, accessibility, user credentials or personal screen capture.
"""
import argparse
import os
from pathlib import Path
import re
import subprocess
import time
from verify_android_lan_probe import Process, RUNNER, private_ip

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--serial",required=True)
    routes=p.add_mutually_exclusive_group(required=True)
    routes.add_argument("--android-ip")
    routes.add_argument("--online-relay")
    p.add_argument("--port",type=int)
    p.add_argument("--controller",type=Path,required=True)
    a=p.parse_args()
    if not a.controller.is_file():
        p.error("Exact built controller required")
    if a.online_relay is not None:
        # ADB shell arguments are deliberately limited to safe DNS/IPv4
        # HTTPS origins. Rust performs the authoritative origin validation.
        if a.port is not None or not re.fullmatch(
            r"https://[A-Za-z0-9.-]+(?::[0-9]{1,5})?/?",a.online_relay):
            p.error("Native fixture requires only a trusted HTTPS DNS/IPv4 origin")
        from urllib.parse import urlsplit
        try:
            parsed=urlsplit(a.online_relay)
            if parsed.port is not None and not 1<=parsed.port<=65535:
                raise ValueError("port")
        except ValueError:
            p.error("Invalid HTTPS origin port")
        command=[str(a.controller.resolve()),"--native",a.online_relay]
        fixture=["-e","nativeInput","true","-e","onlineRelay",a.online_relay]
    else:
        try:
            ip=private_ip(a.android_ip)
        except ValueError:
            p.error("Explicit private Android target required")
        port=45234 if a.port is None else a.port
        if a.serial.rsplit(":",1)[0]!=ip or not 1024<=port<=65535:
            p.error("Explicit private Android target required")
        command=[str(a.controller.resolve()),f"{ip}:{port}"]
        fixture=["-e","lanInput","true","-e","host",ip,"-e","port",str(port)]
    sdk=os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT")
    if not sdk and os.name=="nt":
        sdk=str(Path(os.environ["LOCALAPPDATA"])/"Android"/"Sdk")
    if not sdk:
        p.error("Configure Android SDK")
    adb=str(Path(sdk)/"platform-tools"/("adb.exe" if os.name=="nt" else "adb"))
    if subprocess.check_output([adb,"-s",a.serial,"get-state"],text=True,timeout=10).strip()!="device":
        raise RuntimeError("Selected ADB device unavailable")
    controller=Process(command)
    android=None
    try:
        identity=controller.until(r"INPUT_WINDOWS_ID ([a-zA-Z0-9]+)$",time.monotonic()+35,"BASE")[1]
        android=Process([adb,"-s",a.serial,"shell","am","instrument","-w","-r",
            *fixture,"-e","peerId",identity,RUNNER])
        peer=android.until(r"INPUT_ANDROID_ID ([a-zA-Z0-9]+)$",time.monotonic()+50,"Android")[1]
        controller.proc.stdin.write(peer+"\n")
        controller.proc.stdin.flush()
        deadline=time.monotonic()+40
        sent=controller.until(r"INPUT_WINDOWS_PASSED records=(\d+) max_ack_us=(\d+)$",deadline,"Windows")
        received=android.until(r"INPUT_ANDROID_PASSED records=(\d+) moves=2 clicks=1 scroll=3 horizontal=-2 cursor=true text_verified=true released=true revoked=true",deadline,"Android")
        if sent[1]!=received[1] or sent[1]!="17":
            raise RuntimeError("Input record count mismatch")
        android.until(r"INSTRUMENTATION_CODE: -1$",deadline,"Android")
        if controller.proc.wait(timeout=5)!=0 or android.proc.wait(timeout=5)!=0:
            raise RuntimeError("Nonzero acceptance exit")
        print(f"PHYSICAL_APP_INPUT_PASS route={'native' if a.online_relay else 'lan'} records={sent[1]} max_ack_us={sent[2]} cursor=true text_verified=true released=true revoked=true")
    finally:
        if android: android.close()
        controller.close()

if __name__=="__main__":
    main()
