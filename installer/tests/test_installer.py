import os
import plistlib
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from io import StringIO

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from cultivaros_installer import diskinfo, manifest, plan, main as m  # noqa: E402
from cultivaros_installer.runner import Runner, GIB  # noqa: E402


class PlanTests(unittest.TestCase):
    def c(self):
        return diskinfo.SIMULATED[0]

    def test_size_limits(self):
        with self.assertRaises(plan.PlanError):
            plan.validate_size(self.c(), 10 * GIB)
        with self.assertRaises(plan.PlanError):
            plan.validate_size(self.c(), self.c().free)  # would starve macOS
        plan.validate_size(self.c(), 80 * GIB)

    def test_resize_math(self):
        steps = plan.build_plan(self.c(), plan.Options(size=100 * GIB))
        resize = steps[0][0]
        self.assertEqual(resize[:4], ["diskutil", "apfs", "resizeContainer", "disk3"])
        self.assertEqual(int(resize[4][:-1]), self.c().capacity - 100 * GIB)
        self.assertGreater(int(resize[4][:-1]), self.c().used)  # never below used space

    def test_homebrew_flag_recorded(self):
        on = plan.build_plan(self.c(), plan.Options(homebrew=True))[-1][0][-1]
        off = plan.build_plan(self.c(), plan.Options(homebrew=False))[-1][0][-1]
        self.assertIn("homebrew=1", on)
        self.assertIn("homebrew=0", off)


class PlanStepsTests(unittest.TestCase):
    def cmds(self, **kw):
        return [c for c, _ in plan.build_plan(diskinfo.SIMULATED[0], plan.Options(**kw))]

    def test_steps_in_order(self):
        flat = [" ".join(c) for c in self.cmds()]
        idx = lambda needle: next(i for i, f in enumerate(flat) if needle in f)
        self.assertLess(idx("resizeContainer"), idx("addPartition"))
        self.assertLess(idx("addPartition"), idx("asr restore"))
        self.assertLess(idx("asr restore"), idx("firstboot.conf"))
        self.assertIn("/Volumes/cultivarOS", flat[idx("asr restore")])
        self.assertIn("system.dmg", flat[idx("asr restore")])

    def test_no_third_party_system_software_is_involved(self):
        flat = " ".join(" ".join(c) for c in self.cmds())
        for word in ("softwareupdate", "startosinstall", "harvest", "Xcode", "ditto", "Install macOS"):
            self.assertNotIn(word, flat)

    def test_custom_volume_name(self):
        flat = [" ".join(c) for c in self.cmds(name="cultivar2")]
        self.assertTrue(any("/Volumes/cultivar2" in f for f in flat))


class ParseTests(unittest.TestCase):
    def test_parse(self):
        data = plistlib.dumps({"Containers": [{
            "ContainerReference": "disk3", "DesignatedPhysicalStore": "disk0s2",
            "CapacityCeiling": 500 * GIB, "CapacityFree": 300 * GIB,
            "Volumes": [{"Roles": ["System"]}, {"Roles": ["Data"]}]}]})
        (c,) = diskinfo.parse_apfs_list(data)
        self.assertTrue(c.is_macos)
        self.assertEqual(c.used, 200 * GIB)


class ManifestTests(unittest.TestCase):
    def test_placeholder_blocks(self):
        with self.assertRaises(manifest.ManifestError):
            manifest.verify({"status": "placeholder"}, "/nonexistent")

    def test_release_checks_hash(self):
        with tempfile.TemporaryDirectory() as d:
            with open(os.path.join(d, "a"), "wb") as f:
                f.write(b"x")
            good = {"status": "release", "files": [{"name": "a", "sha256": manifest.sha256_file(os.path.join(d, "a"))}]}
            manifest.verify(good, d)
            bad = {"status": "release", "files": [{"name": "a", "sha256": "0" * 64}]}
            with self.assertRaises(manifest.ManifestError):
                manifest.verify(bad, d)


class EndToEnd(unittest.TestCase):
    def run_main(self, args):
        buf = StringIO()
        with redirect_stdout(buf):
            rc = m.main(args)
        return rc, buf.getvalue()

    def test_simulate_runs_nothing(self):
        rc, out = self.run_main(["--simulate", "--yes"])
        self.assertEqual(rc, 0)
        self.assertIn("SIMULATE", out)
        self.assertIn("resizeContainer", out)
        self.assertNotIn("[RUN]", out)

    def test_execute_refused_without_payload(self):
        # Must bail BEFORE listing disks or running anything.
        rc, out = self.run_main(["--execute"])
        self.assertEqual(rc, 3)
        self.assertIn("Refusing to continue", out)
        self.assertNotIn("macOS container", out)

    def test_execute_with_yes_rejected(self):
        with self.assertRaises(SystemExit):
            with redirect_stdout(StringIO()):
                m.main(["--execute", "--yes"])

    def test_runner_dry_does_not_exec(self):
        r = Runner(execute=False, out=lambda s: None)
        r.mutate(["false"])  # would raise if it ran
        self.assertEqual(r.log, [["false"]])


if __name__ == "__main__":
    unittest.main()
