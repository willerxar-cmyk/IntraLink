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

    def test_each_capability_requires_fresh_session_approval(self):
        self.check_copy(
            "scope_separate",
            "Every session needs fresh approval. "
            "Screen and app input are separate capabilities; "
            "pairing alone does not connect.",
        )

    def test_pairing_requires_identity_review_and_grants_no_remote_control(self):
        self.check_copy(
            "pair_description",
            "Use a connection card or enter the details yourself. "
            "Verify the full identity with the other owner before approving. "
            "Pairing alone does not grant remote control.",
        )

    def test_public_cards_disclaim_password_and_access_permission(self):
        expected = {
            "card_description": (
                "Send this public connection card to the other device. "
                "It contains no password or access permission. "
                "Confirm the device identity independently."
            ),
            "base_qr_description": (
                "Send this public QR or connection card to the CLIENT. "
                "It contains no password or access permission. "
                "Verify the complete identity independently."
            ),
        }
        for key, copy in expected.items():
            with self.subTest(key=key):
                self.check_copy(key, copy)

    def test_base_qr_accessible_alternative_matches_role_specific_actions(self):
        self.check_copy("copy_base_card", "Copy BASE connection card")
        self.check_copy("copy_client_card", "Copy CLIENT connection card")
        self.check_copy(
            "base_qr_accessibility",
            "Public BASE connection card QR. Copy BASE connection card is an accessible alternative.",
        )

    def test_notification_consent_is_separate_from_screen_capture(self):
        # The local diagnostic and sharing screens use different action labels.
        self.check_copy(
            "capture_notifications_required",
            "Enable IntraLink notifications to keep the Stop control visible, then try again. "
            "Screen capture requires separate approval.",
        )

    def test_public_identity_disclosure_actions_are_not_reversed(self):
        self.check_copy("show_identity", "Show my public identity")
        self.check_copy("hide_identity", "Hide my public identity")


if __name__ == "__main__":
    unittest.main()
