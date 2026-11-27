"""Pure planning logic: sizes, safety margins, and the ordered command list."""
from dataclasses import dataclass
from .runner import GIB

MIN_CULTIVAROS = 30 * GIB      # smallest cultivarOS container we'll create
MIN_MACOS_HEADROOM = 20 * GIB  # free space macOS must keep after shrinking


class PlanError(Exception):
    pass


def max_cultivaros_size(container) -> int:
    """Largest container we can carve out while leaving macOS its data + headroom."""
    return max(0, container.free - MIN_MACOS_HEADROOM)


def validate_size(container, size: int):
    if size < MIN_CULTIVAROS:
        raise PlanError("cultivarOS needs at least %d GiB." % (MIN_CULTIVAROS // GIB))
    cap = max_cultivaros_size(container)
    if size > cap:
        raise PlanError(
            "Not enough free space: max %.1f GiB while keeping %d GiB free for macOS."
            % (cap / GIB, MIN_MACOS_HEADROOM // GIB))


@dataclass
class Options:
    name: str = "cultivarOS"
    size: int = 80 * GIB
    homebrew: bool = True
    payload_dir: str = "~/.cultivaros-install/payload"


def build_plan(container, opts: Options):
    """Return [(command, why)]. Does not execute anything."""
    validate_size(container, opts.size)
    new_host = container.capacity - opts.size
    vol = "/Volumes/" + opts.name
    return [
        (["diskutil", "apfs", "resizeContainer", container.ref, "%dB" % new_host],
         "shrink the existing container to make room (reversible by resizing back up)"),
        (["diskutil", "addPartition", container.store, "APFS", opts.name, "%dB" % opts.size],
         "create the cultivarOS APFS container in the freed space"),
        (["asr", "restore", "--source", opts.payload_dir + "/system.dmg", "--target", vol, "--erase", "--noprompt"],
         "write the verified cultivarOS system image"),
        (["/bin/sh", "-c",
          "mkdir -p '%s/var/cultivaros' && printf 'homebrew=%d\\n' > '%s/var/cultivaros/firstboot.conf'" % (vol, int(opts.homebrew), vol)],
         "record first-boot options (Homebrew install on first login)"),
    ]


STEP2_INSTRUCTIONS = """\
Stage 1 is done. To finish (stage 2 runs in recoveryOS, like Asahi's):
  1. Shut down.
  2. Press and hold the power button until "Loading startup options" appears.
  3. Pick "cultivarOS", then follow the prompts (enter your macOS admin password).
  4. In Terminal inside recoveryOS run:  sh /Volumes/%(name)s/usr/share/cultivaros/step2.sh
"""
