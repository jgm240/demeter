"""Finding the disks DiomedesOS could be installed on (Linux: `lsblk`)."""
import json
from collections import namedtuple

GIB = 1024 ** 3

Disk = namedtuple("Disk", "path size model removable in_use mounts")


def part_path(disk_path, n):
    """/dev/sda -> /dev/sda1, but /dev/nvme0n1 -> /dev/nvme0n1p1 and /dev/mmcblk0 -> ...p1."""
    last = disk_path.rsplit("/", 1)[-1]
    return "%s%s%d" % (disk_path, "p" if last[-1].isdigit() else "", n)


def _mounts(node):
    out = [m for m in (node.get("mountpoints") or []) if m]
    for ch in node.get("children") or []:
        out += _mounts(ch)
    return out


def parse_lsblk(text):
    """Parse `lsblk -J -b -o NAME,PATH,SIZE,TYPE,MODEL,RM,MOUNTPOINTS` output into Disks."""
    disks = []
    for n in json.loads(text).get("blockdevices", []):
        if n.get("type") != "disk" or n["path"].startswith(("/dev/loop", "/dev/ram", "/dev/zram", "/dev/sr")):
            continue
        mounts = _mounts(n)
        disks.append(Disk(n["path"], int(n["size"]), (n.get("model") or "disk").strip(),
                          n.get("rm") in (True, 1, "1"), bool(mounts), mounts))
    return disks


def discover(runner):
    out = runner.read(["lsblk", "-J", "-b", "-o", "NAME,PATH,SIZE,TYPE,MODEL,RM,MOUNTPOINTS"])
    return parse_lsblk(out.decode()) if out else []


SIMULATED = [
    Disk("/dev/vda", 64 * GIB, "Virtual disk", False, False, []),
    Disk("/dev/nvme0n1", 512 * GIB, "Example NVMe SSD", False, True, ["/", "/boot/efi"]),
    Disk("/dev/sda", 16 * GIB, "USB live stick", True, True, ["/run/live/medium"]),
]
