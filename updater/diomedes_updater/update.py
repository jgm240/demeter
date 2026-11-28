"""Check for, download, verify and install an update.

The install folder (`dest`) is owned by the updater: it is marked with MARKER, replaced as a
whole, and the previous version is kept in `<dest>.previous` so `rollback` can restore it.
The updater refuses to replace a folder that does not carry its marker, so a wrong --dest can
never wipe an unrelated directory.
"""
import hashlib
import json
import os
import shutil
import tarfile
import tempfile
import time
import urllib.parse

from .errors import ApiError, UpdaterError

MARKER = ".diomedes-managed"
MAX_DOWNLOAD = 512 << 20      # compressed archive
MAX_UNPACKED = 2 << 30        # total bytes written
MAX_FILES = 50000
CHANNELS = ("stable", "main")


def default_dest():
    return os.path.join(os.path.expanduser("~"), ".diomedes", "current")


def read_marker(dest):
    try:
        with open(os.path.join(dest, MARKER)) as f:
            return json.load(f)
    except (FileNotFoundError, ValueError, NotADirectoryError):
        return None


def _q(s):
    return urllib.parse.quote(s, safe="")


# ---- finding out what is new -----------------------------------------------------------------

def check(client, repo, channel, installed_id):
    """Returns a dict describing the newest version on `channel`."""
    if channel not in CHANNELS:
        raise UpdaterError("channel must be one of: %s" % ", ".join(CHANNELS))
    info = client.get_json("/repos/%s" % repo)
    out = {"repo": repo, "channel": channel, "private": bool(info.get("private")), "installed": installed_id}
    if channel == "main":
        branch = info.get("default_branch") or "main"
        c = client.get_json("/repos/%s/commits/%s" % (repo, _q(branch)))
        out.update(id=c["sha"], label="%s@%s" % (branch, c["sha"][:7]), ref=c["sha"], asset=None, sums=None,
                   notes=(c.get("commit") or {}).get("message", "").split("\n")[0])
    else:
        try:
            r = client.get_json("/repos/%s/releases/latest" % repo)
        except ApiError as e:
            if e.status == 404:
                raise UpdaterError("no release has been published yet. Use --channel main to follow the main branch")
            raise
        tag = r["tag_name"]
        assets = {a["name"]: a for a in r.get("assets", [])}
        pkg = next((a for n, a in sorted(assets.items()) if n.startswith("diomedes-") and n.endswith(".tar.gz")), None)
        out.update(id=tag, label=tag, ref=tag, asset=pkg, sums=assets.get("SHA256SUMS"), notes=(r.get("name") or ""))
    out["update_available"] = out["id"] != installed_id
    return out


# ---- unpacking -------------------------------------------------------------------------------

def _inside(root, path):
    root = os.path.realpath(root)
    p = os.path.realpath(path)
    return p == root or p.startswith(root + os.sep)


def safe_extract(archive, dest):
    """Unpack a GitHub-style .tar.gz (one top folder) into `dest`, refusing anything unsafe:
    absolute paths, `..`, links that leave the tree, hard links, devices, and zip bombs."""
    os.makedirs(dest)
    total = files = 0
    try:
        tf = tarfile.open(archive, "r:gz")
    except (tarfile.TarError, OSError) as e:
        raise UpdaterError("the download is not a valid archive: %s" % e)
    with tf:
        for m in tf:
            name = m.name
            parts = [p for p in name.split("/") if p not in ("", ".")]
            if name.startswith("/") or ".." in parts:
                raise UpdaterError("unsafe path in archive: %r" % name)
            rel = parts[1:]            # drop the single top-level folder
            if not rel:
                continue
            target = os.path.join(dest, *rel)
            files += 1
            if files > MAX_FILES:
                raise UpdaterError("archive has too many files")
            if m.isdir():
                os.makedirs(target, exist_ok=True)
            elif m.isreg():
                total += m.size
                if total > MAX_UNPACKED:
                    raise UpdaterError("archive unpacks to more than %d MiB" % (MAX_UNPACKED >> 20))
                os.makedirs(os.path.dirname(target), exist_ok=True)
                if not _inside(dest, os.path.dirname(target)):
                    raise UpdaterError("unsafe path in archive: %r" % name)
                fd = os.open(target, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o755 if m.mode & 0o111 else 0o644)
                with os.fdopen(fd, "wb") as out, tf.extractfile(m) as src:
                    shutil.copyfileobj(src, out)
            elif m.issym():
                link = os.path.normpath(os.path.join(os.path.dirname("/".join(rel)), m.linkname))
                if os.path.isabs(m.linkname) or link.startswith(".."):
                    raise UpdaterError("symlink leaves the tree: %r" % name)
                os.makedirs(os.path.dirname(target), exist_ok=True)
                os.symlink(m.linkname, target)
            else:
                raise UpdaterError("unsupported entry in archive (link or device): %r" % name)
    return files


def looks_like_diomedes(tree):
    return all(os.path.exists(os.path.join(tree, p)) for p in ("LICENSE", "NOTICE.md", "README.md"))


# ---- checksums -------------------------------------------------------------------------------

def parse_sums(text):
    sums = {}
    for line in text.splitlines():
        bits = line.split()
        if len(bits) == 2 and len(bits[0]) == 64:
            sums[bits[1].lstrip("*")] = bits[0].lower()
    return sums


# ---- installing ------------------------------------------------------------------------------

class Lock:
    """One update at a time. A lock left by a process that no longer exists is taken over."""

    def __init__(self, path):
        self.path = path

    def __enter__(self):
        os.makedirs(os.path.dirname(self.path), exist_ok=True)
        for _ in range(2):
            try:
                fd = os.open(self.path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
                os.write(fd, str(os.getpid()).encode())
                os.close(fd)
                return self
            except FileExistsError:
                try:
                    pid = int(open(self.path).read().strip() or 0)
                    os.kill(pid, 0)
                except (ValueError, ProcessLookupError):
                    os.remove(self.path)
                    continue
                except PermissionError:
                    pass
                raise UpdaterError("another update is already running (lock: %s)" % self.path)
        raise UpdaterError("could not take the update lock")

    def __exit__(self, *exc):
        try:
            os.remove(self.path)
        except FileNotFoundError:
            pass


def fetch(client, found, workdir, expected_sha256=None):
    """Download the archive for `found` into workdir. Returns (path, sha256, verified_by)."""
    path = os.path.join(workdir, "update.tar.gz")
    repo = found["repo"]
    verified = None
    if found["asset"] is not None and found["sums"] is not None:
        sums_path = os.path.join(workdir, "SHA256SUMS")
        client.download("/repos/%s/releases/assets/%d" % (repo, found["sums"]["id"]), sums_path, 1 << 20,
                        accept="application/octet-stream")
        with open(sums_path) as f:
            want = parse_sums(f.read()).get(found["asset"]["name"])
        if not want:
            raise UpdaterError("SHA256SUMS has no entry for %s" % found["asset"]["name"])
        got = client.download("/repos/%s/releases/assets/%d" % (repo, found["asset"]["id"]), path, MAX_DOWNLOAD,
                              accept="application/octet-stream")
        if got != want:
            raise UpdaterError("checksum mismatch for %s: refusing to install" % found["asset"]["name"])
        verified = "SHA256SUMS from the release"
    else:
        got = client.download("/repos/%s/tarball/%s" % (repo, _q(found["ref"])), path, MAX_DOWNLOAD)
    if expected_sha256:
        if got != expected_sha256.lower():
            raise UpdaterError("checksum mismatch: refusing to install")
        verified = "the --sha256 you gave"
    return path, got, verified


def install(archive, dest, found, sha256, force=False):
    """Unpack `archive`, check it, and swap it into `dest` (keeping `<dest>.previous`)."""
    dest = os.path.abspath(dest)
    parent = os.path.dirname(dest)
    os.makedirs(parent, exist_ok=True)
    if os.path.lexists(dest) and read_marker(dest) is None and not force:
        raise UpdaterError("%s exists but was not created by the updater; refusing to replace it "
                           "(choose another --dest, or pass --force)" % dest)
    staging = tempfile.mkdtemp(prefix=".diomedes-staging-", dir=parent)
    tree = os.path.join(staging, "tree")
    try:
        safe_extract(archive, tree)
        if not looks_like_diomedes(tree):
            raise UpdaterError("the download does not look like DiomedesOS (LICENSE, NOTICE.md, README.md missing)")
        with open(os.path.join(tree, MARKER), "w") as f:
            json.dump({"repo": found["repo"], "channel": found["channel"], "id": found["id"], "label": found["label"],
                       "sha256": sha256, "updated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())}, f, indent=1)
        previous = dest + ".previous"
        had = os.path.lexists(dest)
        if had:
            if os.path.lexists(previous):
                shutil.rmtree(previous)
            os.rename(dest, previous)
        try:
            os.rename(tree, dest)
        except OSError:
            if had:
                os.rename(previous, dest)       # put the old version back
            raise
    finally:
        shutil.rmtree(staging, ignore_errors=True)


def rollback(dest):
    dest = os.path.abspath(dest)
    previous = dest + ".previous"
    if not os.path.isdir(previous):
        raise UpdaterError("there is no previous version to go back to")
    if os.path.lexists(dest) and read_marker(dest) is None:
        raise UpdaterError("%s was not created by the updater; refusing to touch it" % dest)
    swap = dest + ".swap"
    if os.path.lexists(swap):
        shutil.rmtree(swap)
    if os.path.lexists(dest):
        os.rename(dest, swap)
    os.rename(previous, dest)
    if os.path.lexists(swap):
        os.rename(swap, previous)       # so a second rollback undoes the first
    return read_marker(dest)
