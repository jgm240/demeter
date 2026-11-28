"""The install plan: an ordered list of steps that turns an empty disk into a DiomedesOS system.

DiomedesOS is based on Debian: the base system is created with `debootstrap` from Debian's
mirrors, then the DiomedesOS packages (`diomedes-desktop`) are installed on top.
"""
import glob
import os
import platform
import re

from .disks import GIB, part_path

MIN_DISK = 8 * GIB
SUITE = "trixie"                       # Debian 13
MIRROR = "https://deb.debian.org/debian"
TARGET = "/target"
FILESYSTEMS = ("ext4", "btrfs")
ARCHES = {"x86_64": ("amd64", "x86_64-efi"), "amd64": ("amd64", "x86_64-efi"),
          "aarch64": ("arm64", "arm64-efi"), "arm64": ("arm64", "arm64-efi")}
USER_RE = re.compile(r"^[a-z_][a-z0-9_-]{0,31}$")
HOST_RE = re.compile(r"^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$")
RESERVED_USERS = {"root", "daemon", "bin", "sys", "nobody", "www-data", "diomedes"}
PAYLOAD_DIRS = ("/run/live/medium/diomedes/debs", "/usr/share/diomedes/debs", "./dist")


class PlanError(Exception):
    pass


class Options:
    def __init__(self, disk, username, password="", fullname="", hostname="diomedes", filesystem="ext4",
                 timezone="UTC", locale="en_US.UTF-8", keymap="us", suite=SUITE, mirror=MIRROR,
                 payload_dir=None, arch=None, swap_gib=0, base_only=False, target=TARGET):
        self.disk, self.username, self.password, self.fullname = disk, username, password, fullname
        self.hostname, self.filesystem, self.timezone, self.locale, self.keymap = hostname, filesystem, timezone, locale, keymap
        self.suite, self.mirror, self.payload_dir = suite, mirror, payload_dir
        self.arch = arch or platform.machine()
        self.swap_gib, self.base_only, self.target = swap_gib, base_only, target


def arch_info(arch):
    if arch not in ARCHES:
        raise PlanError("unsupported CPU architecture %r (supported: amd64, arm64)" % arch)
    return ARCHES[arch]


def find_payload(payload_dir=None):
    for d in ([payload_dir] if payload_dir else []) + list(PAYLOAD_DIRS):
        if d and glob.glob(os.path.join(os.path.expanduser(d), "diomedes-*.deb")):
            return os.path.expanduser(d)
    return None


def validate(o, require_password=True):
    d = o.disk
    if d.in_use:
        raise PlanError("%s is in use (mounted: %s). Refusing to erase a disk the running system is using."
                        % (d.path, ", ".join(d.mounts) or "?"))
    if d.size < MIN_DISK:
        raise PlanError("%s is %.1f GiB; DiomedesOS needs at least %d GiB" % (d.path, d.size / GIB, MIN_DISK // GIB))
    if o.filesystem not in FILESYSTEMS:
        raise PlanError("filesystem must be one of: %s" % ", ".join(FILESYSTEMS))
    if not HOST_RE.match(o.hostname):
        raise PlanError("invalid hostname %r (letters, digits and dashes)" % o.hostname)
    if not USER_RE.match(o.username) or o.username in RESERVED_USERS:
        raise PlanError("invalid or reserved user name %r" % o.username)
    if require_password and len(o.password) < 8:
        raise PlanError("the password must be at least 8 characters")
    if ":" in o.fullname or "\n" in o.fullname:
        raise PlanError("the full name may not contain ':' or line breaks")
    if not re.match(r"^[A-Za-z0-9_./+-]+$", o.timezone) or ".." in o.timezone:
        raise PlanError("invalid time zone %r" % o.timezone)
    if not re.match(r"^[A-Za-z0-9_.@-]+$", o.locale) or not re.match(r"^[a-z0-9_.+-]+$", o.keymap):
        raise PlanError("invalid locale or keyboard layout")
    if not (0 <= o.swap_gib <= 64):
        raise PlanError("swap must be between 0 and 64 GiB")
    if o.swap_gib * GIB > d.size // 4:
        raise PlanError("swap would take more than a quarter of the disk")
    arch_info(o.arch)


class Step:
    """One thing to do. Exactly one of argv / write is set."""

    def __init__(self, why, argv=None, stdin=None, write=None, destructive=False):
        self.why, self.argv, self.stdin, self.write, self.destructive = why, argv, stdin, write, destructive


def os_release(o):
    return ('PRETTY_NAME="DiomedesOS 0.1 (based on Debian)"\nNAME="DiomedesOS"\nVERSION_ID="0.1"\nVERSION="0.1"\n'
            'ID=diomedesos\nID_LIKE=debian\nHOME_URL="https://github.com/jgm240/diomedesos"\n'
            'VERSION_CODENAME=%s\nDEBIAN_CODENAME=%s\n' % (o.suite, o.suite))


def fstab(root_uuid, esp_uuid, fs, swap_uuid=None):
    lines = ["# /etc/fstab: written by the DiomedesOS installer",
             "UUID=%s / %s %s 0 1" % (root_uuid, fs, "defaults,noatime" if fs == "ext4" else "defaults,noatime,compress=zstd"),
             "UUID=%s /boot/efi vfat umask=0077 0 2" % esp_uuid]
    if swap_uuid:
        lines.append("UUID=%s none swap sw 0 0" % swap_uuid)
    return "\n".join(lines) + "\n"


def sources(o):
    return ("Types: deb\nURIs: %s\nSuites: %s %s-updates\nComponents: main contrib non-free-firmware\n"
            "Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg\n\n"
            "Types: deb\nURIs: https://security.debian.org/debian-security\nSuites: %s-security\n"
            "Components: main contrib non-free-firmware\nSigned-By: /usr/share/keyrings/debian-archive-keyring.gpg\n"
            % (o.mirror, o.suite, o.suite, o.suite))


def build_plan(o, require_password=True):
    """Returns the ordered list of Steps. `fstab` is computed at run time (UUIDs only exist then)."""
    validate(o, require_password)
    deb_arch, efi_target = arch_info(o.arch)
    t, d = o.target, o.disk.path
    esp, root = part_path(d, 1), part_path(d, 2)
    swap = part_path(d, 3) if o.swap_gib else None
    ch = lambda *a: ["chroot", t] + list(a)
    payload = None if o.base_only else find_payload(o.payload_dir)
    S = Step
    steps = [
        S("Erase the partition table and signatures on %s" % d, ["wipefs", "-a", d], destructive=True),
        S("Create a GPT with an EFI System Partition and a root partition",
          ["sgdisk", "--zap-all", "-n", "1:0:+512M", "-t", "1:EF00", "-c", "1:EFI"]
          + (["-n", "3:-%dG:0" % o.swap_gib, "-t", "3:8200", "-c", "3:swap"] if swap else [])
          + ["-n", "2:0:0", "-t", "2:8300", "-c", "2:DiomedesOS", d], destructive=True),
        S("Tell the kernel about the new partitions", ["partprobe", d]),
        S("Wait for the device nodes", ["udevadm", "settle"]),
        S("Format the EFI partition", ["mkfs.vfat", "-F", "32", "-n", "EFI", esp], destructive=True),
        S("Format the root partition (%s)" % o.filesystem,
          ["mkfs.ext4", "-F", "-L", "diomedes", root] if o.filesystem == "ext4" else ["mkfs.btrfs", "-f", "-L", "diomedes", root],
          destructive=True),
    ]
    if swap:
        steps.append(S("Set up swap", ["mkswap", "-L", "swap", swap], destructive=True))
    steps += [
        S("Mount the root partition", ["mount", root, t]),
        S("Create the EFI mount point", ["mkdir", "-p", t + "/boot/efi"]),
        S("Mount the EFI partition", ["mount", esp, t + "/boot/efi"]),
        S("Install the Debian base system (%s, %s) with debootstrap" % (o.suite, deb_arch),
          ["debootstrap", "--arch=" + deb_arch, "--include=ca-certificates,locales,tzdata,sudo,systemd-sysv,dbus",
           o.suite, t, o.mirror]),
        S("Write /etc/fstab", write=lambda run: (t + "/etc/fstab", fstab(
            _uuid(run, root), _uuid(run, esp), o.filesystem, _uuid(run, swap) if swap else None))),
        S("Write the apt sources", write=lambda run: (t + "/etc/apt/sources.list.d/debian.sources", sources(o))),
        S("Set the host name", write=lambda run: (t + "/etc/hostname", o.hostname + "\n")),
        S("Write /etc/hosts", write=lambda run: (t + "/etc/hosts", "127.0.0.1 localhost\n127.0.1.1 %s\n::1 localhost ip6-localhost\n" % o.hostname)),
        S("Choose the locale", write=lambda run: (t + "/etc/locale.gen", "%s UTF-8\n" % o.locale)),
        S("Set the default locale", write=lambda run: (t + "/etc/default/locale", "LANG=%s\n" % o.locale)),
        S("Set the keyboard layout", write=lambda run: (t + "/etc/default/keyboard", 'XKBLAYOUT="%s"\n' % o.keymap)),
        S("Set the time zone", ["ln", "-sf", "/usr/share/zoneinfo/" + o.timezone, t + "/etc/localtime"]),
        S("Make /dev, /proc and /sys visible inside the new system", ["mount", "--rbind", "/dev", t + "/dev"]),
        S("Mount /proc", ["mount", "-t", "proc", "proc", t + "/proc"]),
        S("Mount /sys", ["mount", "--rbind", "/sys", t + "/sys"]),
        S("Generate the locale", ch("locale-gen")),
        S("Refresh the package lists", ch("apt-get", "update")),
        S("Install the kernel, boot loader and network manager",
          ch("env", "DEBIAN_FRONTEND=noninteractive", "apt-get", "install", "-y", "linux-image-" + deb_arch,
             "grub-efi-" + deb_arch, "efibootmgr", "network-manager", "initramfs-tools",
             *(["shim-signed"] if deb_arch == "amd64" else []))),
    ]
    if payload:
        steps += [
            S("Copy the DiomedesOS packages into the new system", ["sh", "-c", "mkdir -p '%s/tmp/diomedes-debs' && cp '%s'/diomedes-*.deb '%s/tmp/diomedes-debs/'" % (t, payload, t)]),
            S("Install DiomedesOS (desktop, shell and apps)",
              ch("sh", "-c", "DEBIAN_FRONTEND=noninteractive apt-get install -y /tmp/diomedes-debs/diomedes-*.deb")),
            S("Remove the copied packages", ["rm", "-rf", t + "/tmp/diomedes-debs"]),
        ]
    steps += [
        S("Mark this as DiomedesOS (keeping Debian's own file aside)", ch("dpkg-divert", "--local", "--rename", "--divert", "/usr/lib/os-release.debian", "--add", "/usr/lib/os-release")),
        S("Write /usr/lib/os-release", write=lambda run: (t + "/usr/lib/os-release", os_release(o))),
        S("Name the boot loader entry DiomedesOS", write=lambda run: (t + "/etc/default/grub.d/diomedes.cfg", 'GRUB_DISTRIBUTOR="DiomedesOS"\n')),
        S("Install GRUB", ch("grub-install", "--target=" + efi_target, "--efi-directory=/boot/efi", "--bootloader-id=DiomedesOS", "--recheck")),
        S("Also install the fallback EFI path (needed by some firmware and virtual machines)",
          ch("grub-install", "--target=" + efi_target, "--efi-directory=/boot/efi", "--removable", "--recheck")),
        S("Generate the GRUB menu", ch("update-grub")),
        S("Create the user %s" % o.username,
          ch("useradd", "-m", "-s", "/bin/bash", "-G", "sudo,audio,video,input,netdev", "-c", o.fullname or o.username, o.username)),
        S("Set the user's password (read from stdin, never shown)", ch("chpasswd"), stdin="%s:%s\n" % (o.username, o.password)),
        S("Lock the root account (use sudo)", ch("passwd", "-l", "root")),
        S("Start the network manager at boot", ch("systemctl", "enable", "NetworkManager")),
    ]
    if not o.base_only:
        steps.append(S("Start the DiomedesOS desktop at boot, signed in as %s" % o.username, ch("systemctl", "enable", "diomedes-session@%s.service" % o.username)))
    steps += [
        S("Rebuild the initial RAM disk", ch("update-initramfs", "-u", "-k", "all")),
        S("Clean the package cache", ch("apt-get", "clean")),
        S("Flush everything to disk", ["sync"]),
        S("Unmount the new system", ["umount", "-R", t]),
    ]
    return steps


def _uuid(run, dev):
    out = run.read(["blkid", "-s", "UUID", "-o", "value", dev]).decode().strip()
    return out or "UUID-OF-" + dev.rsplit("/", 1)[-1].upper()


def apply(steps, runner):
    for s in steps:
        if s.write:
            path, content = s.write(runner)
            runner.write(path, content, s.why)
        else:
            runner.mutate(s.argv, s.why, s.stdin)
