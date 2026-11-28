"""Argument validation must reject unsafe fixture routes before ADB/network."""
import argparse
import unittest

from verify_android_shared import native_origin


class NativeOriginTests(unittest.TestCase):
    def test_valid(self):
        for origin in ("https://relay.example", "https://127.0.0.1:443/"):
            self.assertEqual(native_origin(origin), origin)

    def test_reject(self):
        for origin in ("", "http://relay.example", "https://relay.example/path",
                       "https://relay.example;echo", "https://user@relay.example",
                       "https://relay.example:0", "https://relay.example:65536",
                       "https://relay.example/?q=1"):
            with self.subTest(origin=origin), self.assertRaises(argparse.ArgumentTypeError):
                native_origin(origin)


if __name__ == "__main__":
    unittest.main()
