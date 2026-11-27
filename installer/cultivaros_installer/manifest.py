"""Payload manifest: what we'd install, with checksums. Gate that blocks disk changes."""
import hashlib
import json
import os


class ManifestError(Exception):
    pass


def load(path):
    with open(path) as f:
        return json.load(f)


def sha256_file(path, chunk=1 << 20):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while True:
            b = f.read(chunk)
            if not b:
                break
            h.update(b)
    return h.hexdigest()


def verify(manifest, payload_dir):
    """Raise ManifestError unless every file exists and matches its sha256."""
    if manifest.get("status") != "release":
        raise ManifestError(
            "Manifest status is %r: there is no released cultivarOS payload yet, "
            "so the installer will not modify any disk." % manifest.get("status"))
    for f in manifest.get("files", []):
        p = os.path.join(os.path.expanduser(payload_dir), f["name"])
        if not os.path.exists(p):
            raise ManifestError("missing payload file: %s" % f["name"])
        if sha256_file(p) != f["sha256"]:
            raise ManifestError("checksum mismatch: %s" % f["name"])
