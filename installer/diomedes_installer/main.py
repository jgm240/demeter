"""DiomedesOS installer: erases one disk and installs DiomedesOS (based on Debian) on it.

Run it from a Debian-based live system (the DiomedesOS live image, or any Debian live image with
`debootstrap`, `gdisk` and `dosfstools`) as root. By default it only PRINTS what it would do.
"""
import argparse
import getpass
import json
import os
import platform
import sys

from . import disks, plan
from .disks import GIB
from .runner import Runner

BANNER = """
  DiomedesOS installer
  -----------------
"""


def ask(prompt, default=None, assume_yes=False, input_fn=input):
    if assume_yes and default is not None:
        print("%s %s" % (prompt, default))
        return str(default)
    s = input_fn("%s%s " % (prompt, (" [%s]" % default) if default is not None else "")).strip()
    return s or (str(default) if default is not None else "")


def build_parser():
    ap = argparse.ArgumentParser(prog="diomedes_installer", description=__doc__.split("\n")[0])
    ap.add_argument("--execute", action="store_true", help="really change the disk (default: print only)")
    ap.add_argument("--simulate", action="store_true", help="use fake disks; never runs any command")
    ap.add_argument("--disk", help="target disk, e.g. /dev/sda (ALL DATA ON IT IS ERASED)")
    ap.add_argument("--confirm-erase", metavar="DISK", help="with --execute and --yes: repeat the disk to confirm")
    ap.add_argument("--hostname", default="diomedes")
    ap.add_argument("--username")
    ap.add_argument("--fullname", default="")
    ap.add_argument("--password-stdin", action="store_true", help="read the password from the first line of stdin")
    ap.add_argument("--filesystem", choices=plan.FILESYSTEMS, default="ext4")
    ap.add_argument("--swap-gib", type=int, default=0)
    ap.add_argument("--timezone", default="UTC")
    ap.add_argument("--locale", default="en_US.UTF-8")
    ap.add_argument("--keymap", default="us")
    ap.add_argument("--suite", default=plan.SUITE, help="Debian suite (default: %(default)s)")
    ap.add_argument("--mirror", default=plan.MIRROR)
    ap.add_argument("--payload-dir", help="folder with the diomedes-*.deb packages")
    ap.add_argument("--base-only", action="store_true", help="install plain Debian without the DiomedesOS packages")
    ap.add_argument("--config", help="JSON file with any of the options above (no password in it)")
    ap.add_argument("--yes", action="store_true", help="accept defaults without asking")
    return ap


def load_config(ap, a):
    if not a.config:
        return a
    with open(a.config) as f:
        cfg = json.load(f)
    if "password" in cfg:
        ap.error("do not put the password in the config file; use --password-stdin")
    for k, v in cfg.items():
        key = k.replace("-", "_")
        if not hasattr(a, key):
            ap.error("unknown config key: %s" % k)
        setattr(a, key, v)
    return a


def pick_disk(a, candidates, input_fn):
    usable = [d for d in candidates if not d.in_use and d.size >= plan.MIN_DISK]
    print("Disks:")
    for d in candidates:
        status = "IN USE (%s)" % ", ".join(d.mounts) if d.in_use else ("too small" if d.size < plan.MIN_DISK else "ok")
        print("  %-14s %7.1f GiB  %-24s %s" % (d.path, d.size / GIB, d.model[:24], status))
    if a.disk:
        match = [d for d in candidates if d.path == a.disk]
        if not match:
            raise plan.PlanError("no such disk: %s" % a.disk)
        return match[0]
    if not usable:
        raise plan.PlanError("no usable disk found")
    default = usable[0].path if len(usable) == 1 else None
    path = ask("\nInstall on which disk? (ALL DATA ON IT WILL BE ERASED)", default, a.yes, input_fn)
    match = [d for d in candidates if d.path == path]
    if not match:
        raise plan.PlanError("no such disk: %s" % path)
    return match[0]


def main(argv=None, input_fn=input, getpass_fn=getpass.getpass, stdin=None):
    ap = build_parser()
    a = load_config(ap, ap.parse_args(argv))
    if a.execute and a.simulate:
        ap.error("--execute and --simulate are mutually exclusive")
    if a.execute and a.yes and a.confirm_erase != a.disk:
        ap.error("with --execute and --yes you must give --disk X --confirm-erase X")

    print(BANNER)
    if not a.simulate and sys.platform != "linux":
        print("The installer runs on Linux (the DiomedesOS live system). Try --simulate to see how it works.")
        return 2
    if a.execute:
        if os.geteuid() != 0:
            print("Run as root (sudo) to install.")
            return 2
        if not os.path.isdir("/sys/firmware/efi"):
            print("This machine did not boot in UEFI mode. DiomedesOS needs UEFI (BIOS is not supported yet).")
            return 2

    runner = Runner(execute=a.execute, simulate=a.simulate)
    print("Mode: %s%s\n" % ("EXECUTE" if a.execute else ("SIMULATE" if a.simulate else "DRY-RUN"),
                            "" if a.execute else " (nothing will be changed)"))
    try:
        candidates = disks.SIMULATED if a.simulate else disks.discover(runner)
        disk = pick_disk(a, candidates, input_fn)
        username = a.username or ask("User name?", "diomedes-user" if a.yes else None, a.yes, input_fn)
        if a.password_stdin:
            password = (stdin or sys.stdin).readline().rstrip("\n")
        elif a.execute:
            password = getpass_fn("Password for %s: " % username)
            if getpass_fn("Repeat password: ") != password:
                print("The passwords do not match.")
                return 1
        else:
            password = "dry-run-password"
        opts = plan.Options(disk, username, password, a.fullname, a.hostname, a.filesystem, a.timezone,
                            a.locale, a.keymap, a.suite, a.mirror, a.payload_dir, None, a.swap_gib, a.base_only)
        steps = plan.build_plan(opts, require_password=a.execute)
    except plan.PlanError as e:
        print("Cannot continue: %s" % e)
        return 5

    if a.execute and not a.base_only and not plan.find_payload(a.payload_dir):
        print("No diomedes-*.deb packages found (looked in %s). Use --payload-dir, or --base-only." %
              ", ".join(([a.payload_dir] if a.payload_dir else []) + list(plan.PAYLOAD_DIRS)))
        return 6

    print("\nPlan for %s (%.1f GiB, %s):" % (disk.path, disk.size / GIB, disk.model))
    for s in steps:
        print("  %s %s" % ("!" if s.destructive else "-", s.why))
    print("  (! = destroys data)\n")

    if a.execute:
        phrase = "ERASE %s" % disk.path
        if a.yes:
            confirmed = a.confirm_erase == disk.path
        else:
            confirmed = ask('Everything on %s will be erased. Type "%s" to continue:' % (disk.path, phrase), None, False, input_fn) == phrase
        if not confirmed:
            print("Aborted. Nothing was changed.")
            return 1

    print("Commands:")
    try:
        plan.apply(steps, runner)
    except Exception as e:      # a failed command: stop, and say where things stand
        print("\nFAILED: %s\nThe disk may be partly written. Re-run the installer to start over." % e)
        return 7
    print()
    if a.execute:
        print("Done. Remove the installation medium and reboot into DiomedesOS.")
    else:
        print("(Nothing was changed: this was a %s. Add --execute on the live system to install.)" %
              ("simulation" if a.simulate else "dry run"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
