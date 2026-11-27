"""Command runner. Read-only commands always run; mutating commands only run with --execute."""
import subprocess
import shlex

GIB = 1024 ** 3


class Runner:
    def __init__(self, execute=False, simulate=False, out=print):
        self.execute = execute
        self.simulate = simulate  # simulate: never run anything at all
        self.out = out
        self.log = []  # every mutating command, in order

    def read(self, cmd):
        """Run a read-only command and return stdout bytes (empty in simulate mode)."""
        if self.simulate:
            return b""
        return subprocess.run(cmd, check=True, stdout=subprocess.PIPE).stdout

    def mutate(self, cmd, why=""):
        """Run (or, by default, just print) a command that changes the system."""
        line = " ".join(shlex.quote(c) for c in cmd)
        self.log.append(cmd)
        tag = "RUN " if (self.execute and not self.simulate) else "DRY "
        self.out("  [%s] %s%s" % (tag.strip(), line, ("   # " + why) if why else ""))
        if self.execute and not self.simulate:
            subprocess.run(cmd, check=True)
