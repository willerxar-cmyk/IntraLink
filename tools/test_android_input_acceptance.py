"""Validate acceptance route arguments before ADB or network use."""
from pathlib import Path
import subprocess
import sys
import unittest

SCRIPT = Path(__file__).resolve().with_name("verify_android_input.py")


class InputAcceptanceArguments(unittest.TestCase):
    def reject(self, *arguments):
        result = subprocess.run(
            [sys.executable, "-B", str(SCRIPT), "--serial", "invalid-fixture",
             "--controller", sys.executable, *arguments],
            capture_output=True, text=True, timeout=5, check=False,
        )
        self.assertEqual(result.returncode, 2, result.stderr)
        self.assertIn("usage:", result.stderr)

    def test_native_origin_is_explicit_and_shell_safe(self):
        for origin in ("", "http://example.com", "https://example.com/path",
                       "https://example.com:99999", "https://example.com:0",
                       "https://example.com;echo", "https://user@example.com",
                       "https://example.com/?q=1", "https://example.com/#fragment"):
            with self.subTest(origin=origin):
                self.reject("--online-relay", origin)

    def test_no_route_mixing(self):
        self.reject("--online-relay", "https://example.com", "--port", "45100")
        self.reject("--online-relay", "https://example.com",
                    "--android-ip", "192.168.1.1")

    def test_lan_requires_an_explicit_private_target(self):
        self.reject("--android-ip", "8.8.8.8")
        self.reject("--android-ip", "not-an-ip")
        self.reject("--android-ip", "192.168.1.1", "--port", "0")


if __name__ == "__main__":
    unittest.main()
