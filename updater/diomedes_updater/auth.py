"""Finding, checking and storing the GitHub token.

Where a token can come from, in this order:
  1. the DIOMEDES_TOKEN environment variable (good for CI),
  2. the token saved by `login` in <home>/token (mode 0600 in a 0700 folder),
  3. the GitHub CLI, if `gh` is installed and logged in (`gh auth token`).

Best practice: use a fine-grained personal access token limited to this one repository with
read-only "Contents" permission. It cannot change anything even if it leaks.
"""
import json
import os
import re
import shutil
import subprocess
import time
import urllib.error
import urllib.parse
import urllib.request

from .errors import AuthError, UpdaterError

TOKEN_RE = re.compile(r"^[\x21-\x7e]{20,255}$")


def default_home():
    return os.environ.get("DIOMEDES_UPDATER_HOME") or os.path.join(os.path.expanduser("~"), ".diomedes", "updater")


def check_shape(token):
    if not TOKEN_RE.match(token or ""):
        raise AuthError("that does not look like a GitHub token (20 to 255 visible characters, no spaces)")
    return token


def _token_file(home):
    return os.path.join(home, "token")


def save_token(home, token):
    check_shape(token)
    os.makedirs(home, mode=0o700, exist_ok=True)
    os.chmod(home, 0o700)
    tmp = os.path.join(home, ".token.%d.tmp" % os.getpid())
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(fd, "w") as f:
        f.write(token + "\n")
    os.replace(tmp, _token_file(home))


def load_token(home):
    path = _token_file(home)
    try:
        st = os.stat(path)
    except FileNotFoundError:
        return None
    if st.st_mode & 0o077:
        raise AuthError("%s is readable by other users; run `logout` and `login` again" % path)
    with open(path) as f:
        return check_shape(f.read().strip())


def clear_token(home):
    try:
        os.remove(_token_file(home))
        return True
    except FileNotFoundError:
        return False


def from_gh_cli():
    exe = shutil.which("gh")
    if not exe:
        return None
    try:
        r = subprocess.run([exe, "auth", "token"], capture_output=True, text=True, timeout=10)
    except (OSError, subprocess.TimeoutExpired):
        return None
    tok = r.stdout.strip()
    return tok if r.returncode == 0 and TOKEN_RE.match(tok) else None


def resolve(home, use_gh=True, env=None):
    """Returns (token, source) or raises AuthError telling the user how to log in."""
    env = os.environ if env is None else env
    if env.get("DIOMEDES_TOKEN"):
        return check_shape(env["DIOMEDES_TOKEN"].strip()), "DIOMEDES_TOKEN"
    tok = load_token(home)
    if tok:
        return tok, "saved token"
    if use_gh:
        tok = from_gh_cli()
        if tok:
            return tok, "GitHub CLI (gh)"
    raise AuthError("not signed in. Run: login   (see docs/UPDATER.md)")


def device_login(client_id, scope="repo", base="https://github.com", out=print, sleep=time.sleep, timeout=900):
    """GitHub's device flow: the user types a short code at github.com. Needs an OAuth app's
    client id (no secret). Returns an access token."""
    def post(path, fields):
        url = base + path
        if urllib.parse.urlsplit(url).scheme != "https" and urllib.parse.urlsplit(url).hostname not in ("127.0.0.1", "localhost"):
            raise AuthError("refusing to use an insecure address")
        data = urllib.parse.urlencode(fields).encode()
        req = urllib.request.Request(url, data=data, headers={"Accept": "application/json", "User-Agent": "diomedes-updater"})
        try:
            with urllib.request.urlopen(req, timeout=30) as r:
                return json.loads(r.read().decode())
        except (urllib.error.URLError, OSError, ValueError) as e:
            raise AuthError("device login failed: %s" % e)

    d = post("/login/device/code", {"client_id": client_id, "scope": scope})
    if "device_code" not in d:
        raise AuthError("GitHub refused the device login: %s" % d.get("error_description", d.get("error", "unknown error")))
    out("Open %s and enter the code: %s" % (d["verification_uri"], d["user_code"]))
    interval = int(d.get("interval", 5))
    deadline = time.time() + min(int(d.get("expires_in", timeout)), timeout)
    while time.time() < deadline:
        sleep(interval)
        t = post("/login/oauth/access_token", {
            "client_id": client_id,
            "device_code": d["device_code"],
            "grant_type": "urn:ietf:params:oauth:grant-type:device_code",
        })
        if "access_token" in t:
            return t["access_token"]
        err = t.get("error")
        if err == "authorization_pending":
            continue
        if err == "slow_down":
            interval += 5
            continue
        raise AuthError("device login failed: %s" % t.get("error_description", err or "unknown error"))
    raise AuthError("device login timed out")
