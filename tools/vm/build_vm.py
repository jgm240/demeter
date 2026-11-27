#!/usr/bin/env python3
"""Assemble the cultivar preview VM's boot files from an Alpine `linux-virt` .apk.

  build_vm.py --apk linux-virt-*.apk --cultivar-vm <musl binary> --apps apps/ --out build/vm

Outputs <out>/Image (raw arm64 kernel) and <out>/initramfs.cpio.gz containing: the cultivar-vm
binary as /init, the kernel modules it needs (dependency-ordered in /modules.list), device
nodes, and each app bundle's Info.plist. No root needed: the cpio archive is written by hand.
"""
import argparse
import gzip
import hashlib
import io
import lzma
import os
import stat
import subprocess
import sys
import tarfile

# Modules the guest needs. Builtin ones are skipped automatically.
REQUIRED_MODULES = ["virtio_pci", "virtio_gpu", "virtio_input", "evdev"]


class BuildError(Exception):
    pass


# ---------------------------------------------------------------- apk / kernel
def read_apk(path):
    """An .apk is several concatenated gzip'd tar segments; read them as one tar stream."""
    with open(path, "rb") as f:
        raw = gzip.decompress(f.read())  # gzip handles concatenated members
    return tarfile.open(fileobj=io.BytesIO(raw), mode="r:", ignore_zeros=True)


def extract_kernel(tar):
    for m in tar.getmembers():
        if m.isfile() and os.path.basename(m.name).startswith("vmlinuz"):
            data = tar.extractfile(m).read()
            return gzip.decompress(data) if data[:2] == b"\x1f\x8b" else data
    raise BuildError("no vmlinuz in apk")


def module_root(tar):
    """Return (prefix, version): e.g. ('lib/modules/6.18.65-0-virt', '6.18.65-0-virt')."""
    for m in tar.getmembers():
        parts = m.name.split("/")
        if len(parts) >= 4 and parts[0] == "lib" and parts[1] == "modules" and parts[3] == "modules.dep":
            return "/".join(parts[:3]), parts[2]
    raise BuildError("no lib/modules/<ver>/modules.dep in apk")


# ---------------------------------------------------------------- modules
def strip_ext(path):
    base = os.path.basename(path)
    for ext in (".gz", ".xz", ".zst"):
        if base.endswith(ext):
            base = base[: -len(ext)]
    return base[:-3] if base.endswith(".ko") else base


def norm(name):
    return name.replace("-", "_")


def parse_dep(text):
    """modules.dep -> {path: [dep paths]}"""
    out = {}
    for line in text.splitlines():
        if ":" in line:
            mod, deps = line.split(":", 1)
            out[mod.strip()] = deps.split()
    return out


def parse_builtin(text):
    return {norm(strip_ext(l.strip())) for l in text.splitlines() if l.strip()}


def resolve(wanted, dep_map, builtin):
    """Dependency-ordered module paths for `wanted` names (deps first, no duplicates)."""
    by_name = {norm(strip_ext(p)): p for p in dep_map}
    order, seen = [], set()

    def visit(path):
        if path in seen:
            return
        seen.add(path)
        for d in dep_map.get(path, []):
            visit(d)
        order.append(path)

    for w in wanted:
        n = norm(w)
        if n in builtin:
            continue
        if n not in by_name:
            raise BuildError("module %r is neither built into the kernel nor present as a module" % w)
        visit(by_name[n])
    return order


def decompress(path, data):
    if path.endswith(".gz"):
        return gzip.decompress(data)
    if path.endswith(".xz"):
        return lzma.decompress(data)
    if path.endswith(".zst"):
        try:
            return subprocess.run(["zstd", "-dc"], input=data, stdout=subprocess.PIPE, check=True).stdout
        except FileNotFoundError:
            raise BuildError("module is zstd-compressed but `zstd` is not installed")
    return data


# ---------------------------------------------------------------- cpio (newc)
class Cpio:
    def __init__(self):
        self.buf = bytearray()
        self.ino = 1
        self.seen = set()

    def _entry(self, name, mode, data=b"", rdev=(0, 0), nlink=1):
        name = name.lstrip("/")
        hdr = "070701" + "".join(
            "%08X" % v
            for v in (self.ino, mode, 0, 0, nlink, 0, len(data), 0, 0, rdev[0], rdev[1], len(name) + 1, 0)
        )
        self.ino += 1
        self.buf += hdr.encode() + name.encode() + b"\0"
        self.buf += b"\0" * (-len(self.buf) % 4)
        self.buf += data
        self.buf += b"\0" * (-len(self.buf) % 4)

    def mkdirs(self, path):
        parts = path.strip("/").split("/")
        for i in range(1, len(parts) + 1):
            p = "/".join(parts[:i])
            if p not in self.seen:
                self.seen.add(p)
                self._entry(p, stat.S_IFDIR | 0o755, nlink=2)

    def file(self, path, data, mode=0o644):
        self.mkdirs(os.path.dirname(path.strip("/")) or ".") if os.path.dirname(path.strip("/")) else None
        self._entry(path, stat.S_IFREG | mode, data)

    def node(self, path, major, minor, mode=0o600):
        self.mkdirs(os.path.dirname(path.strip("/")))
        self._entry(path, stat.S_IFCHR | mode, rdev=(major, minor))

    def finish(self):
        self._entry("TRAILER!!!", 0)
        return bytes(self.buf)


def build_initramfs(cultivar_vm, apps_dir, modules):
    """modules: [(basename_with_.ko, bytes)] already decompressed, in load order."""
    c = Cpio()
    for d in ("proc", "sys", "dev", "home", "tmp", "modules", "Applications"):
        c.mkdirs(d)
    c.node("dev/console", 5, 1)
    c.node("dev/null", 1, 3, 0o666)
    with open(cultivar_vm, "rb") as f:
        c.file("init", f.read(), 0o755)
    lst = ""
    for name, data in modules:
        c.file("modules/" + name, data)
        lst += "/modules/%s\n" % name
    c.file("modules.list", lst.encode())
    if os.path.isdir(apps_dir):
        for app in sorted(os.listdir(apps_dir)):
            plist = os.path.join(apps_dir, app, "Contents", "Info.plist")
            if app.endswith(".app") and os.path.isfile(plist):
                with open(plist, "rb") as f:
                    c.file("Applications/%s/Contents/Info.plist" % app, f.read())
    return gzip.compress(c.finish(), 9, mtime=0)


# ---------------------------------------------------------------- main
def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--apk", required=True)
    ap.add_argument("--cultivar-vm", required=True)
    ap.add_argument("--apps", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--extra-module", action="append", default=[])
    a = ap.parse_args(argv)
    os.makedirs(a.out, exist_ok=True)

    # Trust-on-first-use pin: the apk must match the hash recorded the first time we saw it.
    pin = os.path.join(a.out, os.path.basename(a.apk) + ".sha256")
    digest = sha256(a.apk)
    if os.path.exists(pin):
        if open(pin).read().strip() != digest:
            raise SystemExit("apk changed since first use (hash mismatch): %s" % a.apk)
    else:
        open(pin, "w").write(digest + "\n")
    print("apk sha256: %s" % digest)

    tar = read_apk(a.apk)
    prefix, ver = module_root(tar)
    read = lambda rel: tar.extractfile(prefix + "/" + rel).read()
    dep = parse_dep(read("modules.dep").decode())
    builtin = parse_builtin(read("modules.builtin").decode())
    order = resolve(REQUIRED_MODULES + a.extra_module, dep, builtin)
    mods = []
    for rel in order:
        mods.append((strip_ext(rel) + ".ko", decompress(rel, read(rel))))
    kernel = extract_kernel(tar)
    with open(os.path.join(a.out, "Image"), "wb") as f:
        f.write(kernel)
    with open(os.path.join(a.out, "initramfs.cpio.gz"), "wb") as f:
        f.write(build_initramfs(a.cultivar_vm, a.apps, mods))
    print("kernel %s: %d bytes; %d modules: %s" % (ver, len(kernel), len(mods), " ".join(n for n, _ in mods)))
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except BuildError as e:
        sys.exit("build failed: %s" % e)
