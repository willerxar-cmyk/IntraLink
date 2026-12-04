#!/usr/bin/env python3
"""Inspect or apply Windows Authenticode signatures without leaking key material."""
from __future__ import annotations

import argparse
import base64
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile

DEFAULT_TIMESTAMP = "http://timestamp.digicert.com"
WIN_CERT_REVISION_2_0 = 0x0200
WIN_CERT_TYPE_PKCS_SIGNED_DATA = 0x0002


def has_authenticode(data: bytes) -> bool:
    """Return True iff `data` is a PE32/PE32+ image with a valid PKCS#7 cert directory."""
    if len(data) < 0x40 or data[:2] != b"MZ":
        return False
    pe_offset = struct.unpack_from("<I", data, 0x3C)[0]
    if pe_offset < 0x40 or pe_offset + 24 > len(data):
        return False
    if data[pe_offset : pe_offset + 4] != b"PE\x00\x00":
        return False
    opt_size = struct.unpack_from("<H", data, pe_offset + 20)[0]
    opt_offset = pe_offset + 24
    if opt_size < 128 or opt_offset + opt_size > len(data):
        return False
    magic = struct.unpack_from("<H", data, opt_offset)[0]
    if magic == 0x020B:  # PE32+ (x86_64)
        num_rva_offset = opt_offset + 108
        cert_dir_offset = opt_offset + 112 + 4 * 8
    elif magic == 0x010B:  # PE32
        num_rva_offset = opt_offset + 92
        cert_dir_offset = opt_offset + 96 + 4 * 8
    else:
        return False
    if cert_dir_offset + 8 > opt_offset + opt_size:
        return False
    num_rva = struct.unpack_from("<I", data, num_rva_offset)[0]
    if num_rva <= 4:
        return False
    cert_file_offset, cert_size = struct.unpack_from("<II", data, cert_dir_offset)
    if cert_file_offset == 0 or cert_size < 8:
        return False
    if cert_file_offset + cert_size > len(data):
        return False
    dw_length, revision, cert_type = struct.unpack_from("<IHH", data, cert_file_offset)
    return (
        8 <= dw_length <= cert_size
        and revision == WIN_CERT_REVISION_2_0
        and cert_type == WIN_CERT_TYPE_PKCS_SIGNED_DATA
    )


def find_signtool() -> Path:
    explicit = os.environ.get("INTRALINK_SIGNTOOL")
    if explicit:
        candidate = Path(explicit)
        if candidate.is_file():
            return candidate
        raise FileNotFoundError(f"Configured INTRALINK_SIGNTOOL not found: {candidate}")
    in_path = shutil.which("signtool") or shutil.which("signtool.exe")
    if in_path:
        return Path(in_path)
    kits = Path(os.environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)")) / "Windows Kits" / "10" / "bin"
    if kits.is_dir():
        candidates = sorted(kits.glob("10.*/x64/signtool.exe"), reverse=True)
        if candidates:
            return candidates[0]
    raise FileNotFoundError("signtool.exe not found in PATH or Windows Kits 10")


def decode_pfx(encoded: str) -> bytes:
    cleaned = "".join(encoded.split())
    if not cleaned:
        raise ValueError("Empty base64 PFX certificate")
    raw = base64.b64decode(cleaned, validate=True)
    if len(raw) < 64 or len(raw) > 256 * 1024:
        raise ValueError("Decoded PFX certificate size outside expected bounds")
    return raw


def sign_binary(binary: Path, pfx_base64: str, password: str, timestamp_url: str = DEFAULT_TIMESTAMP) -> None:
    if not binary.is_file():
        raise FileNotFoundError(binary)
    initial = binary.read_bytes()
    if not initial.startswith(b"MZ"):
        raise ValueError("Target is not a Windows PE executable")
    if not password:
        raise ValueError("Signing requires a non-empty PFX password")
    if not timestamp_url.startswith(("http://", "https://")):
        raise ValueError("Timestamp URL must use HTTP or HTTPS")
    pfx_bytes = decode_pfx(pfx_base64)
    signtool = find_signtool()
    with tempfile.TemporaryDirectory() as temp_dir:
        pfx_path = Path(temp_dir) / "signing-cert.pfx"
        pfx_path.write_bytes(pfx_bytes)
        try:
            subprocess.run(
                [
                    str(signtool), "sign",
                    "/fd", "SHA256",
                    "/td", "SHA256",
                    "/tr", timestamp_url,
                    "/f", str(pfx_path),
                    "/p", password,
                    str(binary),
                ],
                check=True,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
            )
        finally:
            if pfx_path.exists():
                pfx_path.write_bytes(b"\x00" * len(pfx_bytes))
                pfx_path.unlink()
    subprocess.run(
        [str(signtool), "verify", "/pa", str(binary)],
        check=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    if not has_authenticode(binary.read_bytes()):
        raise RuntimeError("signtool succeeded, but PE Authenticode table is missing")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--check-only", action="store_true")
    parser.add_argument("--timestamp-url", default=os.environ.get("INTRALINK_SIGNTOOL_TIMESTAMP_URL", DEFAULT_TIMESTAMP))
    args = parser.parse_args()
    if args.check_only:
        signed = has_authenticode(args.binary.read_bytes())
        print(f"{args.binary}: authenticode_present={signed}")
        if not signed:
            raise SystemExit(1)
        return
    pfx_b64 = os.environ.get("INTRALINK_WINDOWS_PFX_BASE64", "")
    password = os.environ.get("INTRALINK_WINDOWS_PFX_PASSWORD", "")
    sign_binary(args.binary, pfx_b64, password, args.timestamp_url)
    print(f"Signed and verified Authenticode executable: {args.binary}")


if __name__ == "__main__":
    main()
