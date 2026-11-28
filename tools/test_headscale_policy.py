import unittest
import argparse
from headscale_policy import generate

class HeadscalePolicyTests(unittest.TestCase):
    def test_only_exact_base_and_udp_destinations(self):
        self.assertEqual(generate("100.64.0.1",["100.64.0.2","100.64.0.3"],"45100"),
            {"grants":[{"src":["100.64.0.1/32"],"dst":["100.64.0.2/32","100.64.0.3/32"],"ip":["udp:45100"]}]})
    def test_rejects_public_reserved_wildcard_self_and_duplicate(self):
        for base, peers, port in [
            ("192.168.1.1",["100.64.0.2"],"45100"),
            ("100.64.0.1",["100.100.100.100"],"45100"),
            ("100.64.0.1",["*"],"45100"),
            ("100.64.0.1",["100.64.0.1"],"45100"),
            ("100.64.0.1",["100.64.0.2"]*2,"45100"),
            ("100.64.0.1",[f"100.64.0.{n}" for n in range(2,11)],"45100"),
            ("100.64.0.1",["100.64.0.2"],"0"),
        ]:
            with self.subTest(base=base,peers=peers,port=port):
                with self.assertRaises((ValueError,argparse.ArgumentTypeError)):
                    generate(base,peers,port)
if __name__ == "__main__":
    unittest.main()
