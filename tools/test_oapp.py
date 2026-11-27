import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(__file__))
import oapp  # noqa: E402


class GappTests(unittest.TestCase):
    def test_builtin_roundtrip_and_check(self):
        with tempfile.TemporaryDirectory() as d:
            app = oapp.create(d, "Grove", builtin="grove")
            self.assertEqual(oapp.check(app), [])
            self.assertTrue(os.access(os.path.join(app, "Contents/MacOS/grove"), os.X_OK))

    def test_external_exe_copied(self):
        with tempfile.TemporaryDirectory() as d:
            exe = os.path.join(d, "tool")
            with open(exe, "w") as f:
                f.write("#!/bin/sh\n")
            app = oapp.create(d, "Tool", exe=exe, bundle_id="org.me.tool")
            self.assertEqual(oapp.check(app), [])

    def test_check_finds_problems(self):
        with tempfile.TemporaryDirectory() as d:
            app = oapp.create(d, "X", builtin="x")
            os.remove(os.path.join(app, "Contents/MacOS/x"))
            self.assertIn("executable not found: Contents/MacOS/x", oapp.check(app))
            self.assertEqual(oapp.check(d), ["not a .app directory"])
            os.remove(os.path.join(app, "Contents/Info.plist"))
            self.assertTrue(oapp.check(app)[0].startswith("Info.plist unreadable"))

    def test_set_icon(self):
        import plistlib
        with tempfile.TemporaryDirectory() as d:
            app = oapp.create(d, "G", builtin="g")
            icns = os.path.join(d, "x.icns")
            with open(icns, "wb") as f:
                f.write(b"icns")
            oapp.set_icon(app, icns)
            with open(os.path.join(app, "Contents/Info.plist"), "rb") as f:
                self.assertEqual(plistlib.load(f)["CFBundleIconFile"], "AppIcon")
            self.assertTrue(os.path.isfile(os.path.join(app, "Contents/Resources/AppIcon.icns")))
            self.assertEqual(oapp.check(app), [])
            with self.assertRaises(SystemExit):
                oapp.set_icon(app, os.path.join(d, "missing.icns"))
            with self.assertRaises(SystemExit):
                oapp.set_icon(d, icns)  # not a bundle

    def test_refuses_to_overwrite_and_needs_one_kind(self):
        with tempfile.TemporaryDirectory() as d:
            oapp.create(d, "A", builtin="a")
            with self.assertRaises(SystemExit):
                oapp.create(d, "A", builtin="a")
            with self.assertRaises(SystemExit):
                oapp.create(d, "B")


if __name__ == "__main__":
    unittest.main()
