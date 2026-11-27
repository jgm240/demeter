"""Runs the plan. Read-only commands always run; anything that changes the machine only runs
with --execute. Secrets (passwords) are passed on stdin and never printed or logged."""
import os
import shlex
import subprocess


class Runner:
    def __init__(self, execute=False, simulate=False, out=print):
        self.execute = execute
        self.simulate = simulate          # simulate: never run anything at all
        self.out = out
        self.log = []                     # every mutating step, in order (secrets masked)

    @property
    def live(self):
        return self.execute and not self.simulate

    def read(self, argv):
        """Run a read-only command; returns stdout bytes (empty in simulate mode)."""
        if self.simulate:
            return b""
        try:
            return subprocess.run(argv, check=True, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL).stdout
        except (OSError, subprocess.CalledProcessError):
            return b""

    def mutate(self, argv, why="", stdin=None):
        line = " ".join(shlex.quote(a) for a in argv)
        self.log.append(("run", argv))
        self.out("  [%s] %s%s%s" % ("RUN" if self.live else "DRY", line, "   < <secret>" if stdin else "",
                                    ("   # " + why) if why else ""))
        if self.live:
            subprocess.run(argv, check=True, input=stdin.encode() if stdin else None)

    def write(self, path, content, why="", mode=0o644):
        self.log.append(("write", path))
        self.out("  [%s] write %s (%d bytes)%s" % ("RUN" if self.live else "DRY", path, len(content), ("   # " + why) if why else ""))
        if self.live:
            os.makedirs(os.path.dirname(path), exist_ok=True)
            tmp = path + ".tmp"
            fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, mode)
            with os.fdopen(fd, "w") as f:
                f.write(content)
            os.replace(tmp, path)
