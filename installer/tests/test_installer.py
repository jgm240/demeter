import io
import json
import os
import sys
import tempfile
import unittest
from contextlib import redirect_stdout

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from diomedes_installer import disks, main as m, plan  # noqa: E402
from diomedes_installer.disks import GIB, Disk  # noqa: E402
from diomedes_installer.runner import Runner  # noqa: E402

GOOD = Disk("/dev/vda", 64 * GIB, "Virtual disk", False, False, [])


def opts(**kw):
    base = dict(disk=GOOD, username="ada", password="correct horse", arch="x86_64")
    base.update(kw)
    return plan.Options(**base)


def argvs(steps):
    return [s.argv for s in steps if s.argv]


class DiskTests(unittest.TestCase):
    def test_partition_names(self):
        self.assertEqual(disks.part_path("/dev/sda", 2), "/dev/sda2")
        self.assertEqual(disks.part_path("/dev/vda", 1), "/dev/vda1")
        self.assertEqual(disks.part_path("/dev/nvme0n1", 2), "/dev/nvme0n1p2")
        self.assertEqual(disks.part_path("/dev/mmcblk0", 1), "/dev/mmcblk0p1")

    def test_lsblk_parsing_skips_loops_and_flags_mounted_disks(self):
        text = json.dumps({"blockdevices": [
            {"name": "loop0", "path": "/dev/loop0", "size": 1000, "type": "loop", "rm": False, "mountpoints": [None]},
            {"name": "sda", "path": "/dev/sda", "size": 32 * GIB, "type": "disk", "model": "SSD ", "rm": False, "mountpoints": [None],
             "children": [{"name": "sda1", "path": "/dev/sda1", "size": 1, "type": "part", "mountpoints": ["/"]}]},
            {"name": "sdb", "path": "/dev/sdb", "size": 16 * GIB, "type": "disk", "model": None, "rm": True, "mountpoints": [None]},
            {"name": "sr0", "path": "/dev/sr0", "size": 1, "type": "rom", "mountpoints": [None]}]})
        ds = disks.parse_lsblk(text)
        self.assertEqual([d.path for d in ds], ["/dev/sda", "/dev/sdb"])
        self.assertTrue(ds[0].in_use and ds[0].mounts == ["/"])
        self.assertFalse(ds[1].in_use)
        self.assertTrue(ds[1].removable)
        self.assertEqual(ds[0].model, "SSD")


class ValidationTests(unittest.TestCase):
    def bad(self, **kw):
        with self.assertRaises(plan.PlanError, msg=str(kw)):
            plan.build_plan(opts(**kw))

    def test_refuses_dangerous_or_wrong_input(self):
        self.bad(disk=GOOD._replace(in_use=True, mounts=["/"]))
        self.bad(disk=GOOD._replace(size=4 * GIB))
        self.bad(username="root")
        self.bad(username="Bad Name")
        self.bad(username="a" * 40)
        self.bad(hostname="-bad")
        self.bad(hostname="has space")
        self.bad(password="short")
        self.bad(filesystem="ntfs")
        self.bad(fullname="a:b")
        self.bad(timezone="../../etc/passwd")
        self.bad(locale="en_US.UTF-8; rm -rf /")
        self.bad(swap_gib=200)
        self.bad(arch="riscv64")

    def test_accepts_a_normal_setup(self):
        self.assertGreater(len(plan.build_plan(opts())), 30)


class PlanTests(unittest.TestCase):
    def setUp(self):
        self.steps = plan.build_plan(opts(base_only=True))
        self.cmds = argvs(self.steps)

    def index(self, *prefix):
        for i, c in enumerate(self.cmds):
            if c[:len(prefix)] == list(prefix):
                return i
        self.fail("no step starts with %r" % (prefix,))

    def test_partitioning_comes_first_and_only_touches_the_chosen_disk(self):
        self.assertEqual(self.cmds[0], ["wipefs", "-a", "/dev/vda"])
        sg = self.cmds[1]
        self.assertEqual(sg[0], "sgdisk")
        self.assertEqual(sg[-1], "/dev/vda")
        self.assertIn("1:EF00", sg)
        for c in self.cmds:
            for a in c:
                if a.startswith("/dev/") and not a.startswith(("/dev/vda", "/dev/pts")) and a != "/dev":
                    self.fail("touches another device: %r" % c)

    def test_order_is_safe(self):
        order = [self.index("sgdisk"), self.index("mkfs.vfat"), self.index("mount", "/dev/vda2"),
                 self.index("debootstrap"), self.index("chroot", "/target", "grub-install"), self.index("chroot", "/target", "update-grub"),
                 self.index("umount")]
        self.assertEqual(order, sorted(order))
        self.assertLess(self.index("mount", "/dev/vda2"), self.index("mount", "/dev/vda1"))
        self.assertLess(self.index("mount", "--rbind", "/dev"), self.index("chroot", "/target", "grub-install"))

    def test_destructive_steps_are_marked(self):
        marked = [s.why for s in self.steps if s.destructive]
        self.assertGreaterEqual(len(marked), 4)
        self.assertTrue(all(s.argv[0] in ("wipefs", "sgdisk", "mkfs.vfat", "mkfs.ext4", "mkfs.btrfs", "mkswap") for s in self.steps if s.destructive))

    def test_debootstrap_uses_the_suite_arch_and_mirror(self):
        d = self.cmds[self.index("debootstrap")]
        self.assertIn("--arch=amd64", d)
        self.assertEqual(d[-3:], ["trixie", "/target", "https://deb.debian.org/debian"])

    def test_arm64(self):
        cmds = argvs(plan.build_plan(opts(arch="aarch64", base_only=True)))
        gi = [c for c in cmds if "grub-install" in c]
        self.assertTrue(all("--target=arm64-efi" in c for c in gi))
        self.assertTrue(any("linux-image-arm64" in c for c in cmds))
        self.assertFalse(any("shim-signed" in c for c in cmds))

    def test_both_grub_installs_and_branding(self):
        gi = [c for c in self.cmds if "grub-install" in c]
        self.assertEqual(len(gi), 2)
        self.assertIn("--bootloader-id=DiomedesOS", gi[0])
        self.assertIn("--removable", gi[1])
        w = {s.write(None)[0]: s.write(None)[1] for s in self.steps if s.write and "fstab" not in s.why}
        self.assertIn('GRUB_DISTRIBUTOR="DiomedesOS"', w["/target/etc/default/grub.d/diomedes.cfg"])
        osr = w["/target/usr/lib/os-release"]
        self.assertIn("ID=diomedesos", osr)
        self.assertIn("ID_LIKE=debian", osr)
        self.assertIn("based on Debian", osr)
        self.assertIn(["chroot", "/target", "dpkg-divert", "--local", "--rename", "--divert", "/usr/lib/os-release.debian", "--add", "/usr/lib/os-release"], self.cmds)

    def test_password_goes_on_stdin_not_argv(self):
        for s in self.steps:
            self.assertFalse(any("correct horse" in a for a in (s.argv or [])))
        pw = [s for s in self.steps if s.stdin]
        self.assertEqual(len(pw), 1)
        self.assertEqual(pw[0].argv, ["chroot", "/target", "chpasswd"])
        self.assertEqual(pw[0].stdin, "ada:correct horse\n")
        self.assertIn(["chroot", "/target", "passwd", "-l", "root"], self.cmds)

    def test_swap_and_btrfs_options(self):
        cmds = argvs(plan.build_plan(opts(swap_gib=4, filesystem="btrfs", base_only=True)))
        self.assertIn(["mkswap", "-L", "swap", "/dev/vda3"], cmds)
        self.assertTrue(any(c[0] == "mkfs.btrfs" for c in cmds))
        sg = [c for c in cmds if c[0] == "sgdisk"][0]
        self.assertIn("3:-4G:0", sg)

    def test_nvme_partition_names(self):
        d = GOOD._replace(path="/dev/nvme0n1")
        cmds = argvs(plan.build_plan(opts(disk=d, base_only=True)))
        self.assertIn(["mount", "/dev/nvme0n1p2", "/target"], cmds)

    def test_diomedes_packages_are_installed_from_the_payload(self):
        with tempfile.TemporaryDirectory() as dirpath:
            open(os.path.join(dirpath, "diomedes-desktop_0.1_all.deb"), "w").close()
            steps = plan.build_plan(opts(payload_dir=dirpath))
            cmds = argvs(steps)
            self.assertTrue(any("diomedes-*.deb" in " ".join(c) and "apt-get" in " ".join(c) for c in cmds))
            self.assertIn(["chroot", "/target", "systemctl", "enable", "diomedes-session@ada.service"], cmds)
        self.assertNotIn(["chroot", "/target", "systemctl", "enable", "diomedes-session@ada.service"], self.cmds)

    def test_fstab_text(self):
        t = plan.fstab("RRR", "EEE", "ext4", "SSS")
        self.assertIn("UUID=RRR / ext4", t)
        self.assertIn("UUID=EEE /boot/efi vfat", t)
        self.assertIn("UUID=SSS none swap", t)


class RunnerTests(unittest.TestCase):
    def test_dry_run_runs_nothing_and_hides_secrets(self):
        lines = []
        r = Runner(execute=False, out=lines.append)
        plan.apply(plan.build_plan(opts(base_only=True)), r)
        text = "\n".join(lines)
        self.assertIn("DRY", text)
        self.assertNotIn("[RUN]", text)
        self.assertNotIn("correct horse", text)
        self.assertIn("<secret>", text)
        self.assertTrue(any(k == "write" for k, _ in r.log))


class CliTests(unittest.TestCase):
    def run_main(self, argv, **kw):
        buf = io.StringIO()
        with redirect_stdout(buf):
            rc = m.main(argv, **kw)
        return rc, buf.getvalue()

    def test_simulate_walks_through_a_full_plan(self):
        rc, out = self.run_main(["--simulate", "--yes", "--disk", "/dev/vda", "--username", "ada"])
        self.assertEqual(rc, 0, out)
        self.assertIn("debootstrap", out)
        self.assertIn("Nothing was changed", out)
        self.assertIn("IN USE", out)       # the live stick and the running system are shown as unusable
        self.assertNotIn("dry-run-password", out)

    def test_cannot_pick_a_disk_in_use(self):
        rc, out = self.run_main(["--simulate", "--yes", "--disk", "/dev/nvme0n1", "--username", "ada"])
        self.assertEqual(rc, 5)
        self.assertIn("in use", out)

    def test_unknown_disk(self):
        rc, out = self.run_main(["--simulate", "--yes", "--disk", "/dev/nope", "--username", "ada"])
        self.assertEqual(rc, 5)

    def test_execute_and_simulate_conflict(self):
        with self.assertRaises(SystemExit):
            self.run_main(["--execute", "--simulate"])

    def test_execute_with_yes_needs_matching_confirmation(self):
        with self.assertRaises(SystemExit):
            self.run_main(["--execute", "--yes", "--disk", "/dev/vda"])
        with self.assertRaises(SystemExit):
            self.run_main(["--execute", "--yes", "--disk", "/dev/vda", "--confirm-erase", "/dev/sda"])

    def test_config_file_rejects_passwords_and_unknown_keys(self):
        with tempfile.TemporaryDirectory() as d:
            for cfg in ({"password": "x"}, {"nonsense": 1}):
                p = os.path.join(d, "c.json")
                with open(p, "w") as f:
                    json.dump(cfg, f)
                with self.assertRaises(SystemExit):
                    self.run_main(["--simulate", "--config", p])

    def test_config_file_sets_options(self):
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, "c.json")
            with open(p, "w") as f:
                json.dump({"disk": "/dev/vda", "username": "grace", "hostname": "garden", "filesystem": "btrfs"}, f)
            rc, out = self.run_main(["--simulate", "--yes", "--config", p])
            self.assertEqual(rc, 0, out)
            self.assertIn("mkfs.btrfs", out)
            self.assertIn("useradd", out)

    def test_not_linux_without_simulate(self):
        if sys.platform != "linux":
            rc, out = self.run_main(["--yes"])
            self.assertEqual(rc, 2)


if __name__ == "__main__":
    unittest.main()
