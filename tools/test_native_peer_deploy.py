import tempfile
from pathlib import Path
import tomllib
import unittest
from native_peer_deploy import render, render_config, render_public_config


class NativePeerDeployTests(unittest.TestCase):
    def test_allowlist_rate_limits_and_private_management(self):
        ids = ["1" * 64, "2" * 64]
        c = tomllib.loads(render_config(ids))
        self.assertEqual(c["access"], {"allowlist": ids})
        self.assertTrue(c["enable_quic_addr_discovery"])
        self.assertFalse(c["enable_metrics"])
        self.assertEqual(c["http_bind_addr"], "127.0.0.1:8080")
        self.assertEqual(c["tls"]["https_bind_addr"], "0.0.0.0:443")
        self.assertEqual(c["tls"]["quic_bind_addr"], "0.0.0.0:7842")
        self.assertGreater(c["limits"]["client"]["rx"]["bytes_per_second"], 0)

    def test_public_beta_mode_enforces_tighter_rate_limits(self):
        c = tomllib.loads(render_public_config())
        self.assertEqual(c["access"], "everyone")
        self.assertTrue(c["enable_quic_addr_discovery"])
        self.assertFalse(c["enable_metrics"])
        self.assertLessEqual(c["limits"]["accept_conn_limit"], 5.0)
        self.assertLessEqual(c["limits"]["client"]["rx"]["bytes_per_second"], 262144)
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "public-bundle"
            render(p, public_beta=True)
            self.assertTrue((p / "relay.toml").is_file())
            with self.assertRaises(ValueError):
                render(Path(d) / "mixed", ["1" * 64, "2" * 64], public_beta=True)

    def test_bad_identities_and_wildcards_rejected(self):
        for ids in ([], ["1" * 64], ["1" * 64] * 2, ["1" * 64, "*"], ["1" * 64, "A" * 64],
                    ["1" * 64, 'abc"\naccess="everyone"']):
            with self.subTest(ids=ids), self.assertRaises(ValueError):
                render_config(ids)

    def test_create_only(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "bundle"
            render(p, ["1" * 64, "2" * 64])
            before = (p / "relay.toml").read_bytes()
            with self.assertRaises(FileExistsError):
                render(p, ["3" * 64, "4" * 64])
            self.assertEqual((p / "relay.toml").read_bytes(), before)


if __name__ == "__main__":
    unittest.main()
