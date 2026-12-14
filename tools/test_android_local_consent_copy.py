"""Static English copy checks. Run with python -I -B -S tools/test_android_local_consent_copy.py."""

import unittest
from pathlib import Path
from xml.etree import ElementTree


STRINGS = Path(__file__).resolve().parents[1] / "apps/android/app/src/main/res/values/strings.xml"


class LocalConsentCopyTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.catalog = ElementTree.parse(STRINGS).getroot()

    def check_copy(self, key, expected):
        # Match the entire reviewable statement so a contradictory suffix fails too.
        nodes = self.catalog.findall(f"./string[@name='{key}']")
        self.assertEqual(len(nodes), 1, f"Expected exactly one definition of {key}")
        actual = " ".join("".join(nodes[0].itertext()).split())
        self.assertEqual(actual, expected, key)

    def test_setup_leaves_role_choice_to_user(self):
        self.check_copy(
            "setup_description",
            "Choose a role. No connection or remote permission is created.",
        )
        for role in ("BASE", "CLIENT"):
            with self.subTest(role=role):
                self.check_copy(
                    f"{role.lower()}_recommendation",
                    f"{role} may suit this device. You choose the role.",
                )

    def test_pairing_is_distinct_from_a_live_session(self):
        self.check_copy(
            "no_devices_description",
            "Use Connect a device above to add your first device. Pairing does not start a session.",
        )
        for role in ("BASE", "CLIENT"):
            with self.subTest(role=role):
                self.check_copy(f"paired_{role.lower()}", f"Paired {role} · Not connected")

    def test_public_identity_disclosure_actions_are_not_reversed(self):
        self.check_copy("show_identity", "Show my public identity")
        self.check_copy("hide_identity", "Hide my public identity")


if __name__ == "__main__":
    unittest.main()
