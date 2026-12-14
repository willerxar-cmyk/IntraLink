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
            "Choose a role. No connection or remote permission is created. "
            "On a CLIENT, screen sharing and input each need fresh approval. "
            "Input works only in the IntraLink test canvas.",
        )
        for role in ("BASE", "CLIENT"):
            with self.subTest(role=role):
                self.check_copy(
                    f"{role.lower()}_recommendation",
                    f"{role} may suit this device. You choose the role.",
                )

    def test_role_change_preserves_scope_and_explains_revocation(self):
        self.check_copy(
            "change_role_description",
            "Current role: %1$s. The identity and compatible grants are retained. "
            "Incompatible grants are revoked. Outstanding invitations are canceled. "
            "On a CLIENT, screen sharing and input each need fresh approval. "
            "Input works only in the IntraLink test canvas.",
        )
        self.check_copy(
            "confirm_role_description",
            "This does not grant new access. Revoked grants require fresh pairing. Continue?",
        )

    def test_android_role_labels_and_desktop_base_requirement(self):
        self.check_copy("role_base", "BASE - Test connections to other devices")
        self.check_copy("role_client", "CLIENT - Receive control")
        self.check_copy(
            "base_preview_scope",
            "Test connections here. Screen viewing and input require a desktop BASE. "
            "The CLIENT must approve each separately.",
        )

    def test_native_pairing_label_identifies_identity_only(self):
        self.check_copy("native_identity_route", "Native P2P · identity only")

    def test_signed_pairing_steps_match_each_device_role(self):
        self.check_copy(
            "pairing_base_steps",
            "BASE: show your identity first, then accept the CLIENT invitation.",
        )
        self.check_copy(
            "pairing_client_steps",
            "CLIENT: create an invitation with the verified BASE card, "
            "then confirm its signed reply.",
        )

    def test_empty_card_invites_paste_without_implying_approval(self):
        self.check_copy(
            "pair_card_empty",
            "Copy the card from the other device, then paste it here.",
        )

    def test_signed_qr_accessible_alternative_matches_copy_action(self):
        self.check_copy("signed_copy", "Copy signed code")
        self.check_copy(
            "signed_qr_description",
            "QR code containing the complete signed pairing message. "
            "Copy signed code is an accessible alternative.",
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
