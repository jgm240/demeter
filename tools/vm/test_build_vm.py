import gzip
import io
import os
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(__file__))
import build_vm as b  # noqa: E402

DEP = """kernel/drivers/virtio/virtio.ko.gz:
kernel/drivers/virtio/virtio_ring.ko.gz: kernel/drivers/virtio/virtio.ko.gz
kernel/drivers/gpu/drm/drm.ko.gz:
kernel/drivers/gpu/drm/drm_kms_helper.ko.gz: kernel/drivers/gpu/drm/drm.ko.gz
kernel/drivers/gpu/drm/virtio/virtio-gpu.ko.gz: kernel/drivers/gpu/drm/drm_kms_helper.ko.gz kernel/drivers/gpu/drm/drm.ko.gz kernel/drivers/virtio/virtio_ring.ko.gz kernel/drivers/virtio/virtio.ko.gz
kernel/drivers/input/evdev.ko.gz:
"""


def parse_newc(blob):
    """Tiny reader used to check our writer: -> {name: (mode, data, rdev)}"""
    out, i = {}, 0
    while True:
        assert blob[i:i + 6] == b"070701", "bad magic at %d" % i
        f = [int(blob[i + 6 + 8 * k:i + 14 + 8 * k], 16) for k in range(13)]
        mode, size, rmaj, rmin, nsize = f[1], f[6], f[9], f[10], f[11]
        i += 110
        name = blob[i:i + nsize - 1].decode()
        i += nsize
        i += -i % 4
        data = blob[i:i + size]
        i += size
        i += -i % 4
        if name == "TRAILER!!!":
            return out
        out[name] = (mode, data, (rmaj, rmin))


class ModuleTests(unittest.TestCase):
    def test_names(self):
        self.assertEqual(b.norm(b.strip_ext("kernel/x/virtio-gpu.ko.gz")), "virtio_gpu")
        self.assertEqual(b.strip_ext("a/b/evdev.ko"), "evdev")
        self.assertEqual(b.strip_ext("a/b/c.ko.zst"), "c")

    def test_dependencies_come_first_without_duplicates(self):
        order = b.resolve(["virtio_gpu", "evdev"], b.parse_dep(DEP), set())
        names = [b.strip_ext(p) for p in order]
        self.assertEqual(len(names), len(set(names)))
        for mod, before in [("virtio-gpu", ["drm", "drm_kms_helper", "virtio_ring", "virtio"]), ("drm_kms_helper", ["drm"]), ("virtio_ring", ["virtio"])]:
            for dep in before:
                self.assertLess(names.index(dep), names.index(mod), "%s must load before %s" % (dep, mod))
        self.assertIn("evdev", names)

    def test_builtin_skipped_and_unknown_rejected(self):
        order = b.resolve(["evdev", "virtio_gpu"], b.parse_dep(DEP), {"evdev"})
        self.assertFalse(any("evdev" in p for p in order))
        with self.assertRaises(b.BuildError):
            b.resolve(["does_not_exist"], b.parse_dep(DEP), set())

    def test_parse_builtin(self):
        self.assertEqual(b.parse_builtin("kernel/drivers/virtio/virtio_pci.ko\nkernel/x/foo-bar.ko\n"), {"virtio_pci", "foo_bar"})

    def test_decompress(self):
        self.assertEqual(b.decompress("x.ko.gz", gzip.compress(b"ELF")), b"ELF")
        self.assertEqual(b.decompress("x.ko", b"ELF"), b"ELF")


class CpioTests(unittest.TestCase):
    def test_roundtrip_with_devices_and_alignment(self):
        c = b.Cpio()
        c.node("dev/console", 5, 1)
        c.file("init", b"\x7fELFx", 0o755)  # 5 bytes: exercises padding
        c.file("modules.list", b"/modules/a.ko\n")
        blob = c.finish()
        self.assertEqual(len(blob) % 4, 0)
        got = parse_newc(blob)
        self.assertTrue(stat.S_ISCHR(got["dev/console"][0]))
        self.assertEqual(got["dev/console"][2], (5, 1))
        self.assertTrue(stat.S_ISDIR(got["dev"][0]))
        self.assertEqual(got["init"][1], b"\x7fELFx")
        self.assertEqual(got["init"][0] & 0o777, 0o755)

    def test_real_cpio_tool_accepts_it(self):
        if not shutil.which("cpio"):
            self.skipTest("no cpio")
        with tempfile.TemporaryDirectory() as d:
            exe = os.path.join(d, "cultivar-vm")
            open(exe, "wb").write(b"\x7fELF")
            apps = os.path.join(d, "apps")
            os.makedirs(os.path.join(apps, "Calc.app/Contents"))
            open(os.path.join(apps, "Calc.app/Contents/Info.plist"), "wb").write(b"<plist/>")
            blob = gzip.decompress(b.build_initramfs(exe, apps, [("virtio_gpu.ko", b"ko")]))
            r = subprocess.run(["cpio", "-it"], input=blob, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            listing = r.stdout.decode().split()
            for want in ("init", "dev/console", "modules.list", "modules/virtio_gpu.ko", "Applications/Calc.app/Contents/Info.plist"):
                self.assertIn(want, listing)

    def test_initramfs_contents(self):
        with tempfile.TemporaryDirectory() as d:
            exe = os.path.join(d, "x")
            open(exe, "wb").write(b"BIN")
            got = parse_newc(gzip.decompress(b.build_initramfs(exe, os.path.join(d, "none"), [("a.ko", b"1"), ("b.ko", b"2")])))
            self.assertEqual(got["modules.list"][1].decode(), "/modules/a.ko\n/modules/b.ko\n")
            self.assertEqual(got["init"][1], b"BIN")
            for dname in ("proc", "sys", "dev", "home", "Applications"):
                self.assertIn(dname, got)


class ApkTests(unittest.TestCase):
    def make_apk(self, d):
        """Fake apk: three concatenated gzip'd tars, like the real format."""
        def seg(files):
            buf = io.BytesIO()
            with tarfile.open(fileobj=buf, mode="w") as t:
                for name, data in files.items():
                    ti = tarfile.TarInfo(name)
                    ti.size = len(data)
                    t.addfile(ti, io.BytesIO(data))
            raw = buf.getvalue()
            return gzip.compress(raw[:-1024])  # real apk segments omit the end-of-archive blocks
        p = os.path.join(d, "linux-virt.apk")
        data = seg({"boot/vmlinuz-virt": gzip.compress(b"KERNEL"),
                    "lib/modules/6.1-virt/modules.dep": DEP.encode(),
                    "lib/modules/6.1-virt/modules.builtin": b"kernel/drivers/virtio/virtio_pci.ko\n",
                    "lib/modules/6.1-virt/kernel/drivers/input/evdev.ko.gz": gzip.compress(b"EVDEV")})
        open(p, "wb").write(seg({".PKGINFO": b"x"}) + seg({"control": b"y"}) + data)
        return p

    def test_reads_multi_segment_apk(self):
        with tempfile.TemporaryDirectory() as d:
            tar = b.read_apk(self.make_apk(d))
            self.assertEqual(b.extract_kernel(tar), b"KERNEL")  # gzip'd Image is unpacked
            prefix, ver = b.module_root(tar)
            self.assertEqual((prefix, ver), ("lib/modules/6.1-virt", "6.1-virt"))

    def test_end_to_end_and_hash_pin(self):
        with tempfile.TemporaryDirectory() as d:
            apk, exe, out = self.make_apk(d), os.path.join(d, "ov"), os.path.join(d, "out")
            open(exe, "wb").write(b"BIN")
            # the fake apk only has evdev; ask for just that
            b.REQUIRED_MODULES, saved = ["virtio_pci", "evdev"], b.REQUIRED_MODULES
            try:
                self.assertEqual(b.main(["--apk", apk, "--cultivar-vm", exe, "--apps", d, "--out", out]), 0)
                self.assertEqual(open(os.path.join(out, "Image"), "rb").read(), b"KERNEL")
                got = parse_newc(gzip.decompress(open(os.path.join(out, "initramfs.cpio.gz"), "rb").read()))
                self.assertEqual(got["modules/evdev.ko"][1], b"EVDEV")
                with open(apk, "ab") as f:  # tamper: the pinned hash must catch it
                    f.write(b"x")
                with self.assertRaises(SystemExit):
                    b.main(["--apk", apk, "--cultivar-vm", exe, "--apps", d, "--out", out])
            finally:
                b.REQUIRED_MODULES = saved


if __name__ == "__main__":
    unittest.main()
