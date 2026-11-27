"""cultivarOS installer, stage 1 (runs inside macOS on Apple Silicon)."""
import argparse
import os
import platform
import sys

from . import diskinfo, manifest, plan
from .runner import Runner, GIB

BANNER = """
  cultivarOS installer (stage 1)
  -----------------------------
"""
BACKUP_PHRASE = "I HAVE A BACKUP"


def ask(prompt, default=None, assume_yes=False):
    if assume_yes and default is not None:
        print("%s %s" % (prompt, default))
        return str(default)
    s = input("%s%s " % (prompt, (" [%s]" % default) if default is not None else "")).strip()
    return s or (str(default) if default is not None else "")


def main(argv=None):
    ap = argparse.ArgumentParser(prog="cultivaros_installer")
    ap.add_argument("--execute", action="store_true",
                    help="actually modify disks (default: print commands only)")
    ap.add_argument("--simulate", action="store_true",
                    help="use a fake disk; never runs any command")
    ap.add_argument("--manifest", default=os.path.join(os.path.dirname(__file__), "..", "manifest.json"))
    ap.add_argument("--payload-dir", default="~/.cultivaros-install/payload")
    ap.add_argument("--size", type=float, help="cultivarOS size in GiB")
    ap.add_argument("--name", default="cultivarOS")
    ap.add_argument("--no-homebrew", action="store_true", help="skip Homebrew on first boot")
    ap.add_argument("--yes", action="store_true", help="accept defaults (dry-run/simulate only)")
    a = ap.parse_args(argv)

    if a.execute and a.simulate:
        ap.error("--execute and --simulate are mutually exclusive")
    if a.execute and a.yes:
        ap.error("--yes cannot be combined with --execute")

    print(BANNER)
    if not a.simulate and (sys.platform != "darwin" or platform.machine() != "arm64"):
        print("This installer only runs on Apple Silicon Macs under macOS. Try --simulate.")
        return 2

    runner = Runner(execute=a.execute, simulate=a.simulate)
    mode = "EXECUTE" if a.execute else ("SIMULATE" if a.simulate else "DRY-RUN")
    print("Mode: %s%s\n" % (mode, "" if a.execute else " (no changes will be made)"))

    # Payload gate: in execute mode nothing is touched unless the payload verifies.
    mf = manifest.load(a.manifest)
    try:
        manifest.verify(mf, a.payload_dir)
        print("Payload: verified (%s %s)" % (mf["name"], mf["version"]))
    except manifest.ManifestError as e:
        if a.execute:
            print("Refusing to continue: %s" % e)
            return 3
        print("Note: %s\n" % e)

    containers = diskinfo.SIMULATED if a.simulate else diskinfo.discover(runner)
    macos = [c for c in containers if c.is_macos]
    if not macos:
        print("No macOS APFS container found.")
        return 4
    c = max(macos, key=lambda x: x.capacity)
    print("macOS container %s: %.1f GiB total, %.1f GiB used, %.1f GiB free" % (
        c.ref, c.capacity / GIB, c.used / GIB, c.free / GIB))
    cap = plan.max_cultivaros_size(c)
    print("Space available for cultivarOS: %.1f GiB (min %d GiB)\n" % (cap / GIB, plan.MIN_CULTIVAROS // GIB))

    default_gib = min(80, int(cap / GIB))
    size_gib = a.size if a.size else float(ask("cultivarOS size in GiB?", default_gib, a.yes))
    homebrew = not a.no_homebrew
    if not a.yes and not a.no_homebrew:
        homebrew = ask("Install Homebrew on first boot? (y/n)", "y").lower().startswith("y")

    opts = plan.Options(name=a.name, size=int(size_gib * GIB), homebrew=homebrew,
                        payload_dir=os.path.expanduser(a.payload_dir))
    try:
        steps = plan.build_plan(c, opts)
    except plan.PlanError as e:
        print("Cannot continue: %s" % e)
        return 5

    print("\nPlan:")
    for cmd, why in steps:
        print("  - %s" % why)

    if a.execute:
        print("\nThis resizes your macOS partition. A mistake can lose data.")
        if ask('Type "%s" to continue:' % BACKUP_PHRASE) != BACKUP_PHRASE:
            print("Aborted.")
            return 1

    print("\nCommands:")
    for cmd, why in steps:
        runner.mutate(cmd, why)

    print()
    print(plan.STEP2_INSTRUCTIONS % {"name": opts.name})
    if not a.execute:
        print("(Nothing was changed: this was a %s.)" % mode.lower())
    return 0


if __name__ == "__main__":
    sys.exit(main())
