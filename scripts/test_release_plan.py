import unittest
from release_plan import plan

MAIN = "refs/heads/main"


class Releases(unittest.TestCase):
    def test_versions(self):
        for old, new, expected in [
            ("0.3.0-beta.1", "0.3.0-beta.2", "beta"),
            ("0.3.0-beta.9", "0.3.0-beta.10", "beta"),
            ("0.3.0-beta.2", "0.3.0", "stable"),
            ("0.3.0", "0.3.0-beta.3", "skip"),
            ("0.3.0", "0.3.0", "skip"),
            ("0.3.0", "0.2.8", "skip"),
            ("0.3.0", "0.3.1", "stable"),
            (None, "0.3.0", "skip"),
        ]:
            self.assertEqual(plan("push", MAIN, new, old), expected)

    def test_permissions(self):
        self.assertEqual(plan("pull_request", MAIN, "0.3.0", "0.2.8"), "skip")
        self.assertEqual(plan("push", "refs/heads/test", "0.3.0", "0.2.8"), "skip")
        self.assertEqual(plan("workflow_dispatch", MAIN, "0.3.0"), "skip")
        self.assertEqual(plan("workflow_dispatch", MAIN, "0.3.0", manual=True), "stable")
        with self.assertRaises(ValueError):
            plan("push", MAIN, "0.3.0-dev", "0.2.8")
