"""Unit tests for PE32+ Authenticode inspection and PFX validation."""
import base64
import struct
import unittest

from sign_windows_binary import (
    WIN_CERT_REVISION_2_0,
    WIN_CERT_TYPE_PKCS_SIGNED_DATA,
    decode_pfx,
    has_authenticode,
)


def make_pe64(*, signed: bool = False, bad_cert_type: bool = False, truncated: bool = False) -> bytes:
    buf = bytearray(512)
    buf[:2] = b"MZ"
    pe_offset = 0x80
    struct.pack_into("<I", buf, 0x3C, pe_offset)
    buf[pe_offset : pe_offset + 4] = b"PE\x00\x00"
    opt_size = 240
    struct.pack_into("<H", buf, pe_offset + 20, opt_size)
    opt_offset = pe_offset + 24
    struct.pack_into("<H", buf, opt_offset, 0x020B)  # PE32+
    struct.pack_into("<I", buf, opt_offset + 108, 16)  # NumberOfRvaAndSizes
    if signed:
        cert_offset = len(buf)
        pkcs7 = b"\x30\x82\x00\x10" + b"\xaa" * 16
        cert_len = 8 + len(pkcs7)
        cert_type = 0x0001 if bad_cert_type else WIN_CERT_TYPE_PKCS_SIGNED_DATA
        cert_entry = struct.pack("<IHH", cert_len, WIN_CERT_REVISION_2_0, cert_type) + pkcs7
        buf.extend(cert_entry)
        struct.pack_into("<II", buf, opt_offset + 112 + 4 * 8, cert_offset, len(cert_entry))
        if truncated:
            del buf[-4:]
    return bytes(buf)


class SignWindowsBinaryTests(unittest.TestCase):
    def test_detects_signed_and_unsigned_pe64(self):
        self.assertFalse(has_authenticode(b""))
        self.assertFalse(has_authenticode(b"MZ test-only header"))
        self.assertFalse(has_authenticode(make_pe64(signed=False)))
        self.assertTrue(has_authenticode(make_pe64(signed=True)))
        self.assertFalse(has_authenticode(make_pe64(signed=True, bad_cert_type=True)))
        self.assertFalse(has_authenticode(make_pe64(signed=True, truncated=True)))

    def test_pfx_decode_bounds_and_validation(self):
        valid = base64.b64encode(b"x" * 128).decode("ascii")
        self.assertEqual(len(decode_pfx(valid)), 128)
        for invalid in ("", "   ", "not-base64!!!", base64.b64encode(b"short").decode("ascii")):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                decode_pfx(invalid)


if __name__ == "__main__":
    unittest.main()
