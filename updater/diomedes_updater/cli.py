"""Command line: login, logout, status, check, update, rollback."""
import argparse
import getpass
import os
import sys
import tempfile

from . import DEFAULT_REPO, __version__, auth, update
from .errors import UpdaterError
from .ghapi import API, Client

EXIT_UPDATE_AVAILABLE = 10


def build_parser():
    ap = argparse.ArgumentParser(prog="diomedes_updater",
                                 description="Update DiomedesOS from its private GitHub repository.")
    ap.add_argument("--version", action="version", version=__version__)
    common = argparse.ArgumentParser(add_help=False)
    common.add_argument("--repo", default=os.environ.get("DIOMEDES_REPO", DEFAULT_REPO), help="owner/name")
    common.add_argument("--dest", default=update.default_dest(), help="install folder (default: %(default)s)")
    common.add_argument("--no-gh", action="store_true", help="do not borrow the GitHub CLI's login")
    sub = ap.add_subparsers(dest="cmd", required=True)

    p = sub.add_parser("login", parents=[common], help="sign in and save a token")
    p.add_argument("--with-token", action="store_true", help="read the token from stdin")
    p.add_argument("--device", action="store_true", help="GitHub device login (needs --client-id)")
    p.add_argument("--client-id", default=os.environ.get("DIOMEDES_OAUTH_CLIENT_ID"))
    sub.add_parser("logout", parents=[common], help="forget the saved token")
    sub.add_parser("status", parents=[common], help="who you are signed in as and what is installed")
    p = sub.add_parser("check", parents=[common], help="look for an update (exit code 10 if there is one)")
    p.add_argument("--channel", choices=update.CHANNELS, default="stable")
    p = sub.add_parser("update", parents=[common], help="download and install the newest version")
    p.add_argument("--channel", choices=update.CHANNELS, default="stable")
    p.add_argument("--dry-run", action="store_true", help="show what would happen; change nothing")
    p.add_argument("--yes", action="store_true", help="do not ask for confirmation")
    p.add_argument("--force", action="store_true", help="reinstall even if up to date; replace an unmanaged folder")
    p.add_argument("--sha256", help="require the archive to have this SHA-256")
    sub.add_parser("rollback", parents=[common], help="go back to the previous version")
    return ap


def _client(a, home, env):
    token, source = auth.resolve(home, use_gh=not a.no_gh, env=env)
    return Client(token, api_base=env.get("DIOMEDES_API_BASE", API)), source


def cmd_login(a, home, env, out):
    if a.device:
        if not a.client_id:
            raise UpdaterError("--device needs the client id of a GitHub OAuth app (--client-id or DIOMEDES_OAUTH_CLIENT_ID)")
        token = auth.device_login(a.client_id, base=env.get("DIOMEDES_OAUTH_BASE", "https://github.com"), out=out)
    elif a.with_token:
        token = sys.stdin.readline().strip()
    else:
        if not sys.stdin.isatty():
            raise UpdaterError("no terminal to ask on; pipe the token and use --with-token")
        out("Paste a GitHub token that can read %s." % a.repo)
        out("Best: a fine-grained token for just this repo with read-only 'Contents'.")
        token = getpass.getpass("Token (hidden): ").strip()
    auth.check_shape(token)
    info = Client(token, api_base=env.get("DIOMEDES_API_BASE", API)).get_json("/repos/%s" % a.repo)
    auth.save_token(home, token)           # only saved once GitHub confirmed it can see the repo
    out("Signed in: can read %s (%s). Token saved to %s" % (info.get("full_name", a.repo),
        "private" if info.get("private") else "public", os.path.join(home, "token")))
    return 0


def cmd_logout(a, home, env, out):
    out("Token removed." if auth.clear_token(home) else "No saved token.")
    out("(DIOMEDES_TOKEN and the GitHub CLI login, if any, are untouched.)")
    return 0


def cmd_status(a, home, env, out):
    try:
        _, source = auth.resolve(home, use_gh=not a.no_gh, env=env)
        out("Auth:      signed in via %s" % source)
    except UpdaterError as e:
        out("Auth:      %s" % e)
    m = update.read_marker(a.dest)
    out("Install:   %s" % a.dest)
    out("Installed: %s" % ("%s (%s, updated %s)" % (m["label"], m["channel"], m["updated_at"]) if m else "nothing managed by the updater"))
    out("Rollback:  %s" % ("available" if os.path.isdir(os.path.abspath(a.dest) + ".previous") else "none"))
    return 0


def _show(found, out):
    out("Repository: %s (%s)" % (found["repo"], "private" if found["private"] else "public"))
    out("Channel:    %s" % found["channel"])
    out("Installed:  %s" % (found["installed"] or "nothing"))
    out("Newest:     %s%s" % (found["label"], ("  - " + found["notes"]) if found["notes"] else ""))


def cmd_check(a, home, env, out):
    client, _ = _client(a, home, env)
    m = update.read_marker(a.dest)
    found = update.check(client, a.repo, a.channel, m["id"] if m else None)
    _show(found, out)
    out("Update available." if found["update_available"] else "Up to date.")
    return EXIT_UPDATE_AVAILABLE if found["update_available"] else 0


def cmd_update(a, home, env, out):
    client, _ = _client(a, home, env)
    m = update.read_marker(a.dest)
    found = update.check(client, a.repo, a.channel, m["id"] if m else None)
    _show(found, out)
    if not found["update_available"] and not a.force:
        out("Already up to date.")
        return 0
    how = "release asset, checksum-verified" if found["asset"] and found["sums"] else "source archive over HTTPS"
    out("Source:     %s" % how)
    out("Target:     %s" % os.path.abspath(a.dest))
    if a.dry_run:
        out("Dry run: nothing was downloaded or changed.")
        return 0
    if not a.yes:
        if not sys.stdin.isatty():
            raise UpdaterError("not interactive; pass --yes to proceed")
        if input("Install %s? [y/N] " % found["label"]).strip().lower() not in ("y", "yes"):
            out("Cancelled.")
            return 1
    with update.Lock(os.path.join(home, "lock")):
        with tempfile.TemporaryDirectory(prefix="diomedes-update-") as work:
            path, sha, verified = update.fetch(client, found, work, a.sha256)
            update.install(path, a.dest, found, sha, force=a.force)
    out("Installed %s. SHA-256 %s" % (found["label"], sha))
    out("Verified by %s." % verified if verified else "Not independently verified (no checksum published); transport was HTTPS with your token.")
    out("Previous version kept for `rollback`.")
    return 0


def cmd_rollback(a, home, env, out):
    with update.Lock(os.path.join(home, "lock")):
        m = update.rollback(a.dest)
    out("Rolled back to %s." % (m["label"] if m else "the previous version"))
    return 0


COMMANDS = {"login": cmd_login, "logout": cmd_logout, "status": cmd_status, "check": cmd_check,
            "update": cmd_update, "rollback": cmd_rollback}


def main(argv=None, env=None, out=print):
    env = dict(os.environ) if env is None else env
    a = build_parser().parse_args(argv)
    home = env.get("DIOMEDES_UPDATER_HOME") or auth.default_home()
    try:
        return COMMANDS[a.cmd](a, home, env, out)
    except UpdaterError as e:
        print("error: %s" % e, file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("cancelled", file=sys.stderr)
        return 130
