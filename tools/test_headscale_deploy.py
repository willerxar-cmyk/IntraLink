import json
from pathlib import Path
import tempfile
import unittest
from headscale_deploy import config, render

class DeploymentTests(unittest.TestCase):
    def test_defaults_are_private_derp_and_deny_all(self):
        c = config("headscale.example.com")
        self.assertEqual(c["server_url"], "https://headscale.example.com")
        self.assertEqual(c["listen_addr"], "0.0.0.0:443")
        self.assertEqual(c["metrics_listen_addr"], "")
        self.assertEqual(c["grpc_listen_addr"], "127.0.0.1:50443")
        self.assertEqual(c["derp"]["urls"], [])
        self.assertTrue(c["derp"]["server"]["verify_clients"])
        self.assertEqual(c["tls_letsencrypt_challenge_type"], "TLS-ALPN-01")
        self.assertFalse(c["dns"]["magic_dns"])
        self.assertFalse(c["dns"]["override_local_dns"])

    def test_tls_files_exclude_acme(self):
        c = config("headscale.example.com", tls="files")
        self.assertNotIn("tls_letsencrypt_hostname", c)
        self.assertTrue(c["tls_cert_path"].endswith("fullchain.pem"))

    def test_invalid_public_parameters_are_rejected(self):
        for name in ("http://example.com", "example.com:443", "a.example.com/path",
                     "localhost", "127.0.0.1", "*.example.com", "a.local", "-a.example.com",
                     "a.example.com\\n", "A.example.com", "a.example.com."):
            with self.subTest(name=name), self.assertRaises(ValueError):
                config(name)
        for address in ("127.0.0.1", "100.64.0.1", "10.1.2.3", "224.0.0.1", "0.0.0.0", "192.0.2.1"):
            with self.subTest(address=address), self.assertRaises(ValueError):
                config("headscale.example.com", address)

    def test_create_only_bundle_and_no_secrets(self):
        with tempfile.TemporaryDirectory() as d:
            out = Path(d) / "bundle"
            render(out, "headscale.example.com")
            self.assertEqual(json.loads((out / "policy.json").read_text()), {"grants":[]})
            self.assertEqual({p.name for p in out.iterdir()},
                             {"config.json","policy.json","intralink-headscale.service","VERSION.txt"})
            old = (out / "config.json").read_bytes()
            with self.assertRaises(FileExistsError):
                render(out, "another.example.com")
            self.assertEqual((out / "config.json").read_bytes(), old)
            with self.assertRaises(ValueError):
                render(Path(d)/"invalid", "localhost")
            self.assertFalse((Path(d)/"invalid").exists())

if __name__ == "__main__":
    unittest.main()
