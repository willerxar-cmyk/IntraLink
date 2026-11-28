"""Bounded app-only physical acceptance navigation tests."""
import unittest
import xml.etree.ElementTree as ET

from verify_android_screen_physical import (
    NAVIGATION_SCOPE, PACKAGE, bounds, dashboard_swipe, navigation_checkbox,
    projection_idle,
)


def tree(package=PACKAGE, child_package=PACKAGE, enabled="true", nested=False,
         rect="[0,100][1000,1400]"):
    extra = (f'<node package="{PACKAGE}" class="android.widget.ScrollView" '
             'scrollable="true" enabled="true" bounds="[10,110][990,1300]"/>'
             if nested else "")
    return ET.fromstring(
        f'<hierarchy><node package="{package}" bounds="[0,0][1000,1500]">'
        f'<node package="{child_package}" class="android.widget.ScrollView" '
        f'scrollable="true" enabled="{enabled}" bounds="{rect}"/>'
        f'{extra}</node></hierarchy>'
    )


class ScrollPolicyTests(unittest.TestCase):
    def test_swipe_within_app_scroll_view(self):
        self.assertEqual(dashboard_swipe(tree()), (500, 1140, 500, 360))

    def test_foreign_disabled_or_ambiguous_scroll_rejected(self):
        for root in (tree(package="com.android.systemui"),
                     tree(child_package="com.android.systemui"),
                     tree(enabled="false"), tree(nested=True),
                     tree(rect="[0,100][1000,1600]"),
                     tree(rect="[0,100][50,140]")):
            with self.subTest(root=ET.tostring(root)):
                self.assertIsNone(dashboard_swipe(root))

    def test_empty_or_malformed_bounds_rejected(self):
        for value in ("", "[1,1][1,20]", "[50,20][40,60]"):
            with self.subTest(value=value), self.assertRaises(RuntimeError):
                bounds(ET.Element("node", bounds=value))


    def test_projection_idle_is_exact(self):
        self.assertTrue(projection_idle("Media Projection: \nnull", "(nothing)"))
        self.assertTrue(projection_idle("Media Projection: \nnull",
                                       "ACTIVITY MANAGER SERVICES (dumpsys activity services)\n  (nothing)\n"))
        for projection, services in (
            ("Media Projection: \nactive", "(nothing)"),
            ("Media Projection: \nnull", "ServiceRecord active"),
            ("Media Projection: \nnull", "prefix (nothing) active"),
            ("Media Projection: \nnull", "(nothing)\nServiceRecord active"),
            ("Media Projection: \nnull extra", "(nothing)"),
        ):
            with self.subTest(projection=projection, services=services):
                self.assertFalse(projection_idle(projection, services))

    def test_navigation_checkbox_is_exact_and_app_local(self):
        root = ET.Element("hierarchy")
        app = ET.SubElement(root, "node", {"package": PACKAGE})
        node = ET.SubElement(app, "node", {
            "package": PACKAGE, "class": "android.widget.CheckBox",
            "text": NAVIGATION_SCOPE, "checked": "false",
        })
        self.assertIs(navigation_checkbox(root), node)
        for key, value in (("package", "com.android.systemui"),
                           ("class", "android.widget.Button"),
                           ("checked", "unknown")):
            old = node.get(key)
            node.set(key, value)
            with self.subTest(key=key), self.assertRaises(RuntimeError):
                navigation_checkbox(root)
            node.set(key, old)
        app.append(ET.Element("node", dict(node.attrib)))
        with self.assertRaises(RuntimeError):
            navigation_checkbox(root)

if __name__ == "__main__":
    unittest.main()
