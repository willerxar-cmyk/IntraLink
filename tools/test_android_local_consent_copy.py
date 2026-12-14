"""Static English copy checks. Run with python -I -B -S tools/test_android_local_consent_copy.py."""

import re
import unittest
from pathlib import Path
from xml.etree import ElementTree


ROOT = Path(__file__).resolve().parents[1]
STRINGS = ROOT / "apps/android/app/src/main/res/values/strings.xml"
SIGNED_PAIRING = (
    ROOT / "apps/android/app/src/main/kotlin/org/intralink/android/SignedPairingActivity.kt"
)


def plural_entries(group):
    return [
        (item.get("quantity"), "".join(item.itertext()))
        for item in group.findall("item")
    ]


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

    def test_signed_review_requires_both_identities_without_starting_a_session(self):
        self.check_copy(
            "signed_import_review",
            "QR text imported. Review and verify both identities before approving.",
        )
        self.check_copy(
            "signed_review_description",
            "Compare the full identities on both devices using a trusted channel. "
            "No remote screen or input session will be started.",
        )
        self.check_copy(
            "signed_verify",
            "I have independently verified both full device identities.",
        )

    def test_signed_expiry_preserves_text_placeholder(self):
        self.check_copy("signed_expiry", "Expires: %1$s")

    def test_closing_code_page_distinguishes_cancellation_and_revocation(self):
        self.check_copy(
            "signed_ready_description",
            "Closing the page does not cancel an issued invite or revoke a saved pairing. "
            "Use a trusted QR reader or copy the exact code to the intended device. "
            "The code is not a password. "
            "If a reply is lost, revoke the outbound grant and start again.",
        )

    def test_signed_display_countdown_is_distinct_from_invitation_lifetime(self):
        for key, template in (
            ("signed_remaining", "Code display: %1$d {unit} remaining"),
            ("signed_lifetime", "Invitation lifetime: %1$d {unit} after creation."),
        ):
            with self.subTest(key=key):
                groups = self.catalog.findall(f"./plurals[@name='{key}']")
                self.assertEqual(len(groups), 1)
                self.assertCountEqual(
                    plural_entries(groups[0]),
                    [
                        ("one", template.format(unit="second")),
                        ("other", template.format(unit="seconds")),
                    ],
                )

    def test_plural_entries_include_nested_text_and_tail(self):
        group = ElementTree.fromstring(
            '<plurals><item quantity="one">Code display: %1$d second remaining.'
            '<b> Synthetic notice</b> follows.</item></plurals>'
        )
        self.assertEqual(
            plural_entries(group),
            [("one", "Code display: %1$d second remaining. Synthetic notice follows.")],
        )

    def test_display_end_distinguishes_cancellation_and_revocation(self):
        self.check_copy(
            "signed_expired",
            "Code display ended. Saved pairings remain. Canceling a pending invite and "
            "revoking a pairing are separate actions. Start a new invite if needed.",
        )

    def test_pending_invite_cancellation_preserves_pairings(self):
        self.check_copy("signed_cancel_pending", "Cancel pending invite")
        self.check_copy(
            "signed_cancel_description",
            "Cancel only this pending invite. Paired devices stay unchanged.",
        )
        self.check_copy("signed_cancel_verify", "I want to cancel this pending invitation.")

    def test_pairing_revocation_identifies_peer_and_local_scope(self):
        self.check_copy("revoke_peer", "Revoke pairing")
        self.check_copy(
            "revoke_description",
            "Revoke the local pairing with %1$s? The other device stays unchanged.",
        )

    def test_empty_card_invites_paste_without_implying_approval(self):
        self.check_copy(
            "pair_card_empty",
            "Copy the card from the other device, then paste it here.",
        )

    def test_card_review_identifies_the_other_device_before_saving(self):
        expected = (
            "Connection details filled. Review the full identity of the other device "
            "before saving."
        )
        self.check_copy("card_review", expected)
        self.catalog = ElementTree.fromstring(
            '<resources><string name="card_review">Connection details filled. '
            'Review the full identity of this device before saving.</string></resources>'
        )
        with self.assertRaisesRegex(AssertionError, "card_review"):
            self.check_copy("card_review", expected)

    def test_signed_qr_accessible_alternative_matches_copy_action(self):
        self.check_copy("signed_copy", "Copy signed code")
        self.check_copy(
            "signed_qr_description",
            "QR code containing the complete signed pairing message. "
            "Copy signed code is an accessible alternative.",
        )

    def test_pairing_guidance_does_not_depend_on_screen_position(self):
        for key, expected in (
            (
                "connect_device_description",
                "Open IntraLink on both devices. Start secure pairing, exchange QR codes "
                "or copy the exact codes, and verify both identities.",
            ),
            (
                "manual_pairing_hint",
                "Already have a connection card? Manual pairing remains available.",
            ),
        ):
            with self.subTest(key=key):
                self.check_copy(key, expected)

    def test_copy_detects_position_hint_after_inline_label(self):
        self.catalog = ElementTree.fromstring(
            '<resources><string name="hint">Use <b>Connect a device</b> above.</string></resources>'
        )
        self.check_copy("hint", "Use Connect a device above.")
        with self.assertRaisesRegex(AssertionError, "hint"):
            self.check_copy("hint", "Use Connect a device.")

    def test_pairing_is_distinct_from_a_live_session(self):
        self.check_copy("connect_device", "Connect a device")
        self.check_copy(
            "no_devices_description",
            "Use Connect a device to add your first device. Pairing does not start a session.",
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

    def test_combined_notice_names_separate_video_and_input_stop_actions(self):
        stop_screen = "Stop screen sharing"
        stop_canvas = "Stop app canvas input"
        self.check_copy("native_combined_stop_screen", stop_screen)
        self.check_copy("native_combined_stop_canvas", stop_canvas)
        self.check_copy(
            "native_combined_screen_waiting",
            "Waiting for the approved BASE or sharing screen. "
            f"{stop_screen} ends only video. To stop input, use {stop_canvas}.",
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

    def test_signed_code_copied_notice_is_distinct_from_public_connection_card(self):
        self.check_copy(
            "card_copied",
            "Connection card copied. Send it only to the intended device owner.",
        )
        self.check_copy(
            "signed_copied",
            "Signed code copied. Send it only to the intended device owner.",
        )
        source = SIGNED_PAIRING.read_text(encoding="utf-8")
        base_card = re.search(
            r"private fun showBaseCard\(\)\s*\{(.*?)\n    private fun request\(",
            source,
            re.DOTALL,
        )
        show_result = re.search(
            r"private fun showResult\(data: JSONObject\)\s*\{(.*?)\n    private fun expire\(",
            source,
            re.DOTALL,
        )
        self.assertIsNotNone(base_card)
        self.assertIsNotNone(show_result)
        self.assertIn("action(R.string.copy_base_card", base_card.group(1))
        self.assertIn("status.setText(R.string.card_copied)", base_card.group(1))
        self.assertNotIn("R.string.signed_copied", base_card.group(1))
        self.assertIn("action(R.string.signed_copy", show_result.group(1))
        self.assertIn("status.setText(R.string.signed_copied)", show_result.group(1))
        self.assertNotIn("R.string.card_copied", show_result.group(1))
        self.assertEqual(source.count("R.string.card_copied"), 1)
        self.assertEqual(source.count("R.string.signed_copied"), 1)

    def test_signed_display_expiry_clears_countdown_without_duplicating_notice(self):
        source = SIGNED_PAIRING.read_text(encoding="utf-8")
        show_result = re.search(
            r"private fun showResult\(data: JSONObject\)\s*\{(.*?)\n    private fun expire\(",
            source,
            re.DOTALL,
        )
        expire_method = re.search(
            r"private fun expire\([^)]*\)\s*\{(.*?)\n    companion object",
            source,
            re.DOTALL,
        )
        self.assertIsNotNone(show_result)
        self.assertIsNotNone(expire_method)
        self.assertEqual(source.count("R.string.signed_expired"), 1)
        self.assertNotIn("countdown.setText(R.string.signed_expired)", source)
        self.assertNotIn("R.string.signed_expired", show_result.group(1))
        self.assertIn('val countdown = label("", 14)', show_result.group(1))
        self.assertIn("R.plurals.signed_remaining", show_result.group(1))
        self.assertEqual(
            len(re.findall(r"\bexpire\(qr,\s*(?:it|copy),\s*countdown\)", show_result.group(1))),
            2,
        )
        self.assertIn('countdown.text = ""', expire_method.group(1))
        self.assertIn("countdown.visibility = View.GONE", expire_method.group(1))
        self.assertIn("status.setText(R.string.signed_expired)", expire_method.group(1))


if __name__ == "__main__":
    unittest.main()
