import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(__file__))
import importlib.util

spec = importlib.util.spec_from_file_location("check_no_apple", os.path.join(os.path.dirname(__file__), "check-no-apple.py"))
chk = importlib.util.module_from_spec(spec)
spec.loader.exec_module(chk)


def write(d, rel, data):
    p = os.path.join(d, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "wb" if isinstance(data, bytes) else "w") as f:
        f.write(data)


class CheckTests(unittest.TestCase):
    def kinds(self, d):
        return sorted(w for _, w in chk.scan(d))

    def test_clean_tree_passes(self):
        with tempfile.TemporaryDirectory() as d:
            write(d, "a.rs", "fn main() {}\n")
            write(d, "doc.md", "App Grid, DiomedesOS Shell, Grove\n")
            write(d, "elf", b"\x7fELF" + bytes(20))
            self.assertEqual(chk.scan(d), [])

    def test_finds_mac_binaries_but_not_java_classes(self):
        with tempfile.TemporaryDirectory() as d:
            write(d, "tool", b"\xcf\xfa\xed\xfe" + bytes(20))             # Mach-O 64 little endian
            write(d, "fat", b"\xca\xfe\xba\xbe\x00\x00\x00\x02" + bytes(20))  # universal binary, 2 archs
            write(d, "Foo.class", b"\xca\xfe\xba\xbe\x00\x00\x00\x34" + bytes(20))  # Java 8 class file
            names = sorted(p for p, _ in chk.scan(d))
            self.assertEqual(names, ["fat", "tool"])

    def test_finds_system_images_and_bundles(self):
        with tempfile.TemporaryDirectory() as d:
            write(d, "x.dmg", b"1")
            write(d, "a.ipsw", b"1")
            write(d, "Xcode.app/Contents/Info.plist", "<plist/>")
            write(d, "build/ignored.dmg", b"1")  # build output is ignored
            hits = sorted(p for p, _ in chk.scan(d))
            self.assertEqual(hits, ["Xcode.app", "a.ipsw", "x.dmg"])

    def test_flags_apple_bundle_ids_and_trademarked_names(self):
        with tempfile.TemporaryDirectory() as d:
            write(d, "Info.plist", "<string>com.apple.Foo</string>")
            write(d, "ui.rs", 'let n = "Launchpad";')
            write(d, "readme.md", "We removed the Finder pin.")
            write(d, "ok.md", "Launchpads are fine; so is Spotlighting.")  # only whole-word matches count
            write(d, "NOTICE.md", "Launchpad, Finder, Safari")  # exempt: it must name them
            got = sorted(chk.scan(d))
            self.assertEqual([p for p, _ in got], ["Info.plist", "readme.md", "ui.rs"])
            self.assertIn("Launchpad", got[2][1])

    def test_the_real_repository_is_clean(self):
        root = os.path.join(os.path.dirname(__file__), "..")
        self.assertEqual(chk.scan(root), [], "Apple software or trademarked names found; run tools/check-no-apple.py")


if __name__ == "__main__":
    unittest.main()
