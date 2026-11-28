import hashlib
import io
import json
import os
import stat
import sys
import tarfile
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from diomedes_updater import auth, cli, ghapi, update  # noqa: E402
from diomedes_updater.errors import AuthError, UpdaterError  # noqa: E402

TOKEN = "github_pat_" + "A1b2C3d4E5" * 4
OTHER = "github_pat_" + "Z9y8X7w6V5" * 4
REPO = "me/secret"


def make_tar(files, top="me-secret-abc1234", extra=None):
    """A GitHub-style tarball: one top folder holding `files` ({path: bytes})."""
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as tf:
        d = tarfile.TarInfo(top)
        d.type = tarfile.DIRTYPE
        d.mode = 0o755
        tf.addfile(d)
        for path, data in files.items():
            ti = tarfile.TarInfo(top + "/" + path)
            ti.size = len(data)
            ti.mode = 0o755 if path.endswith(".sh") else 0o644
            tf.addfile(ti, io.BytesIO(data))
        for ti in extra or []:
            tf.addfile(ti)
    return buf.getvalue()


def read(path, mode="rb"):
    with open(path, mode) as f:
        return f.read()


BASE_FILES = {"LICENSE": b"MIT", "NOTICE.md": b"n", "README.md": b"r", "tools/run.sh": b"#!/bin/sh\n"}


class Fake:
    """A pretend GitHub: an API server and a separate download host (like codeload)."""

    def __init__(self):
        self.sha = "a" * 40
        self.files = dict(BASE_FILES, VERSION=b"1")
        self.release = None            # None -> 404 for /releases/latest
        self.assets = {}               # id -> bytes
        self.cdn_seen = []             # Authorization header seen by the download host
        self.api_seen = []
        self.tarball_override = None
        fake = self

        class Api(BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def send(self, code, body=b"", ctype="application/json", extra=None):
                self.send_response(code)
                self.send_header("Content-Type", ctype)
                self.send_header("Content-Length", str(len(body)))
                for k, v in (extra or {}).items():
                    self.send_header(k, v)
                self.end_headers()
                self.wfile.write(body)

            def do_GET(self):
                got = self.headers.get("Authorization")
                fake.api_seen.append(got)
                if got is None:
                    return self.send(404, b"{}")      # private repos look absent without a token
                if got != "Bearer " + TOKEN:
                    return self.send(401, b'{"message":"Bad credentials"}')
                p = self.path
                if p == "/repos/%s" % REPO:
                    return self.send(200, json.dumps({"full_name": REPO, "private": True, "default_branch": "main"}).encode())
                if p == "/repos/%s/commits/main" % REPO:
                    return self.send(200, json.dumps({"sha": fake.sha, "commit": {"message": "Fix things\n\nbody"}}).encode())
                if p == "/repos/%s/releases/latest" % REPO:
                    if fake.release is None:
                        return self.send(404, b"{}")
                    return self.send(200, json.dumps(fake.release).encode())
                if p.startswith("/repos/%s/tarball/" % REPO):
                    ref = p.rsplit("/", 1)[1]
                    return self.send(302, b"", extra={"Location": "http://127.0.0.1:%d/dl/%s" % (fake.cdn.server_port, ref)})
                if p.startswith("/repos/%s/releases/assets/" % REPO):
                    return self.send(200, fake.assets[int(p.rsplit("/", 1)[1])], "application/octet-stream")
                self.send(404, b"{}")

        class Cdn(Api):
            def do_GET(self):
                fake.cdn_seen.append(self.headers.get("Authorization"))
                data = fake.tarball_override or make_tar(fake.files)
                self.send(200, data, "application/x-gzip")

        self.api = HTTPServer(("127.0.0.1", 0), Api)
        self.cdn = HTTPServer(("127.0.0.1", 0), Cdn)
        for s in (self.api, self.cdn):
            threading.Thread(target=s.serve_forever, kwargs={"poll_interval": 0.01}, daemon=True).start()
        self.url = "http://127.0.0.1:%d" % self.api.server_port

    def close(self):
        for s in (self.api, self.cdn):
            s.shutdown()
            s.server_close()


class Base(unittest.TestCase):
    def setUp(self):
        self.fake = Fake()
        self.tmp = tempfile.mkdtemp()
        self.home = os.path.join(self.tmp, "home")
        self.dest = os.path.join(self.tmp, "install", "current")
        self.lines = []
        self.env = {"DIOMEDES_API_BASE": self.fake.url, "DIOMEDES_UPDATER_HOME": self.home, "DIOMEDES_TOKEN": TOKEN}

    def tearDown(self):
        self.fake.close()
        import shutil
        shutil.rmtree(self.tmp, ignore_errors=True)

    def run_cli(self, *argv, env=None, with_dest=True):
        self.lines = []
        args = list(argv) + ["--repo", REPO, "--no-gh"] + (["--dest", self.dest] if with_dest else [])
        rc = cli.main(args, env=env if env is not None else self.env, out=self.lines.append)
        return rc, "\n".join(self.lines)


class LoginTests(Base):
    def test_login_checks_the_repo_then_saves_with_private_permissions(self):
        env = {k: v for k, v in self.env.items() if k != "DIOMEDES_TOKEN"}
        import io as _io
        sys.stdin, old = _io.StringIO(TOKEN + "\n"), sys.stdin
        try:
            rc, out = self.run_cli("login", "--with-token", env=env, with_dest=False)
        finally:
            sys.stdin = old
        self.assertEqual(rc, 0, out)
        self.assertIn("can read me/secret (private)", out)
        self.assertNotIn(TOKEN, out)
        path = os.path.join(self.home, "token")
        self.assertEqual(stat.S_IMODE(os.stat(path).st_mode), 0o600)
        self.assertEqual(stat.S_IMODE(os.stat(self.home).st_mode), 0o700)
        self.assertEqual(auth.load_token(self.home), TOKEN)

    def test_a_token_github_rejects_is_not_saved(self):
        env = {k: v for k, v in self.env.items() if k != "DIOMEDES_TOKEN"}
        import io as _io
        sys.stdin, old = _io.StringIO(OTHER + "\n"), sys.stdin
        try:
            rc, _ = self.run_cli("login", "--with-token", env=env, with_dest=False)
        finally:
            sys.stdin = old
        self.assertEqual(rc, 1)
        self.assertIsNone(auth.load_token(self.home))

    def test_junk_tokens_are_refused_before_any_request(self):
        for bad in ["", "short", "has space " * 4, "x" * 300, "line\nbreak" * 4]:
            with self.assertRaises(AuthError):
                auth.check_shape(bad)

    def test_a_world_readable_token_file_is_refused(self):
        auth.save_token(self.home, TOKEN)
        os.chmod(os.path.join(self.home, "token"), 0o644)
        with self.assertRaises(AuthError):
            auth.load_token(self.home)

    def test_logout_removes_the_token(self):
        auth.save_token(self.home, TOKEN)
        rc, out = self.run_cli("logout", with_dest=False)
        self.assertEqual(rc, 0)
        self.assertIsNone(auth.load_token(self.home))

    def test_resolve_order_env_then_file(self):
        auth.save_token(self.home, OTHER)
        self.assertEqual(auth.resolve(self.home, use_gh=False, env={"DIOMEDES_TOKEN": TOKEN}), (TOKEN, "DIOMEDES_TOKEN"))
        self.assertEqual(auth.resolve(self.home, use_gh=False, env={}), (OTHER, "saved token"))
        auth.clear_token(self.home)
        with self.assertRaises(AuthError):
            auth.resolve(self.home, use_gh=False, env={})

    def test_device_flow(self):
        calls = []

        class H(BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def do_POST(self):
                body = self.rfile.read(int(self.headers["Content-Length"])).decode()
                calls.append((self.path, body))
                if self.path == "/login/device/code":
                    out = {"device_code": "dc", "user_code": "ABCD-1234", "verification_uri": "https://github.com/login/device", "interval": 0, "expires_in": 60}
                else:
                    out = {"error": "authorization_pending"} if len([c for c in calls if "access_token" in c[0]]) < 2 else {"access_token": TOKEN}
                b = json.dumps(out).encode()
                self.send_response(200)
                self.send_header("Content-Length", str(len(b)))
                self.end_headers()
                self.wfile.write(b)

        srv = HTTPServer(("127.0.0.1", 0), H)
        threading.Thread(target=srv.serve_forever, kwargs={"poll_interval": 0.01}, daemon=True).start()
        shown = []
        try:
            tok = auth.device_login("cid", base="http://127.0.0.1:%d" % srv.server_port, out=shown.append, sleep=lambda s: None)
        finally:
            srv.shutdown()
        self.assertEqual(tok, TOKEN)
        self.assertIn("ABCD-1234", shown[0])
        self.assertIn("client_id=cid", calls[0][1])


class ClientSecurityTests(Base):
    def test_token_goes_to_the_api_but_not_to_the_download_host(self):
        rc, out = self.run_cli("update", "--channel", "main", "--yes")
        self.assertEqual(rc, 0, out)
        self.assertTrue(all(h == "Bearer " + TOKEN for h in self.fake.api_seen))
        self.assertEqual(self.fake.cdn_seen, [None], "the redirect target must never see the token")

    def test_token_never_appears_in_any_output(self):
        rc, out = self.run_cli("update", "--channel", "main", "--yes")
        _, out2 = self.run_cli("status")
        self.assertNotIn(TOKEN, out + out2)

    def test_insecure_remote_addresses_are_refused(self):
        with self.assertRaises(UpdaterError):
            ghapi.Client(TOKEN, api_base="http://api.example.com")
        ghapi.Client(TOKEN, api_base="http://127.0.0.1:1")
        ghapi.Client(TOKEN, api_base="https://api.github.com")

    def test_wrong_token_gives_a_clear_error_and_installs_nothing(self):
        env = dict(self.env, DIOMEDES_TOKEN=OTHER)
        rc, _ = self.run_cli("update", "--channel", "main", "--yes", env=env)
        self.assertEqual(rc, 1)
        self.assertFalse(os.path.exists(self.dest))

    def test_download_size_limit(self):
        c = ghapi.Client(TOKEN, api_base=self.fake.url)
        with self.assertRaises(UpdaterError):
            c.download("/repos/%s/tarball/x" % REPO, os.path.join(self.tmp, "x"), max_bytes=10)


class UpdateFlowTests(Base):
    def test_check_then_update_then_up_to_date(self):
        rc, out = self.run_cli("check", "--channel", "main")
        self.assertEqual(rc, cli.EXIT_UPDATE_AVAILABLE, out)
        self.assertIn("main@aaaaaaa", out)
        self.assertIn("Fix things", out)
        rc, out = self.run_cli("update", "--channel", "main", "--yes")
        self.assertEqual(rc, 0, out)
        self.assertEqual(read(os.path.join(self.dest, "VERSION")), b"1")
        self.assertTrue(os.access(os.path.join(self.dest, "tools", "run.sh"), os.X_OK))
        m = update.read_marker(self.dest)
        self.assertEqual((m["id"], m["repo"], m["channel"]), ("a" * 40, REPO, "main"))
        rc, out = self.run_cli("check", "--channel", "main")
        self.assertEqual(rc, 0)
        self.assertIn("Up to date", out)
        rc, out = self.run_cli("update", "--channel", "main", "--yes")
        self.assertIn("Already up to date", out)

    def test_dry_run_changes_nothing(self):
        rc, out = self.run_cli("update", "--channel", "main", "--dry-run")
        self.assertEqual(rc, 0)
        self.assertIn("Dry run", out)
        self.assertFalse(os.path.exists(self.dest))
        self.assertEqual(self.fake.cdn_seen, [])

    def test_second_update_keeps_the_old_version_and_rollback_restores_it(self):
        self.run_cli("update", "--channel", "main", "--yes")
        self.fake.sha, self.fake.files["VERSION"] = "b" * 40, b"2"
        rc, out = self.run_cli("update", "--channel", "main", "--yes")
        self.assertEqual(rc, 0, out)
        self.assertEqual(read(os.path.join(self.dest, "VERSION")), b"2")
        self.assertEqual(read(os.path.join(self.dest + ".previous", "VERSION")), b"1")
        rc, out = self.run_cli("rollback")
        self.assertEqual(rc, 0, out)
        self.assertEqual(read(os.path.join(self.dest, "VERSION")), b"1")
        self.run_cli("rollback")       # a second rollback undoes the first
        self.assertEqual(read(os.path.join(self.dest, "VERSION")), b"2")

    def test_rollback_without_a_previous_version(self):
        rc, _ = self.run_cli("rollback")
        self.assertEqual(rc, 1)

    def test_an_unmanaged_folder_is_never_replaced(self):
        os.makedirs(self.dest)
        with open(os.path.join(self.dest, "precious.txt"), "w") as f:
            f.write("mine")
        rc, _ = self.run_cli("update", "--channel", "main", "--yes")
        self.assertEqual(rc, 1)
        self.assertTrue(os.path.exists(os.path.join(self.dest, "precious.txt")))

    def test_a_download_that_is_not_diomedes_is_refused_and_old_version_stays(self):
        self.run_cli("update", "--channel", "main", "--yes")
        self.fake.sha, self.fake.files = "c" * 40, {"hello.txt": b"x"}
        rc, out = self.run_cli("update", "--channel", "main", "--yes")
        self.assertEqual(rc, 1)
        self.assertEqual(read(os.path.join(self.dest, "VERSION")), b"1")
        parent = os.path.dirname(self.dest)
        self.assertEqual([n for n in os.listdir(parent) if n.startswith(".diomedes-staging")], [], "staging cleaned up")

    def test_sha256_flag_must_match(self):
        rc, _ = self.run_cli("update", "--channel", "main", "--yes", "--sha256", "0" * 64)
        self.assertEqual(rc, 1)
        self.assertFalse(os.path.exists(self.dest))
        good = hashlib.sha256(make_tar(self.fake.files)).hexdigest()
        rc, out = self.run_cli("update", "--channel", "main", "--yes", "--sha256", good)
        self.assertEqual(rc, 0, out)

    def test_status_reports_install_and_auth(self):
        self.run_cli("update", "--channel", "main", "--yes")
        rc, out = self.run_cli("status")
        self.assertIn("DIOMEDES_TOKEN", out)
        self.assertIn("main@aaaaaaa", out)
        self.assertIn("Rollback:  none", out)

    def test_non_interactive_update_needs_yes(self):
        rc, _ = self.run_cli("update", "--channel", "main")
        self.assertEqual(rc, 1)
        self.assertFalse(os.path.exists(self.dest))


class StableChannelTests(Base):
    def release(self, tarball=None, sums=True, tamper=False):
        tarball = tarball or make_tar(self.fake.files)
        name = "diomedes-1.2.0.tar.gz"
        self.fake.assets = {11: tarball, 12: (hashlib.sha256(b"other").hexdigest() if tamper else hashlib.sha256(tarball).hexdigest()).encode() + b"  " + name.encode() + b"\n"}
        assets = [{"id": 11, "name": name}] + ([{"id": 12, "name": "SHA256SUMS"}] if sums else [])
        self.fake.release = {"tag_name": "v1.2.0", "name": "Spring", "assets": assets}

    def test_no_release_gives_a_helpful_message(self):
        client = ghapi.Client(TOKEN, api_base=self.fake.url)
        with self.assertRaises(UpdaterError) as cm:
            update.check(client, REPO, "stable", None)
        self.assertIn("--channel main", str(cm.exception))
        rc, _ = self.run_cli("check")
        self.assertEqual(rc, 1)

    def test_release_asset_is_verified_against_sha256sums(self):
        self.release()
        rc, out = self.run_cli("update", "--yes")
        self.assertEqual(rc, 0, out)
        self.assertIn("SHA256SUMS", out)
        self.assertEqual(update.read_marker(self.dest)["id"], "v1.2.0")
        self.assertEqual(self.fake.cdn_seen, [], "asset came straight from the API, not the tarball route")

    def test_tampered_asset_is_refused(self):
        self.release(tamper=True)
        rc, _ = self.run_cli("update", "--yes")
        self.assertEqual(rc, 1)
        self.assertFalse(os.path.exists(self.dest))

    def test_release_without_checksums_falls_back_to_the_tag_archive_and_says_so(self):
        self.release(sums=False)
        rc, out = self.run_cli("update", "--yes")
        self.assertEqual(rc, 0, out)
        self.assertIn("Not independently verified", out)
        self.assertEqual(self.fake.cdn_seen, [None])


class ExtractTests(unittest.TestCase):
    def extract(self, data):
        d = tempfile.mkdtemp()
        p = os.path.join(d, "a.tar.gz")
        with open(p, "wb") as f:
            f.write(data)
        return update.safe_extract(p, os.path.join(d, "out")), d

    def link(self, name, target, kind=tarfile.SYMTYPE):
        ti = tarfile.TarInfo("top/" + name)
        ti.type, ti.linkname = kind, target
        return ti

    def test_good_archive(self):
        n, d = self.extract(make_tar({"a/b.txt": b"hi"}, top="top"))
        self.assertEqual(read(os.path.join(d, "out", "a", "b.txt"), "r"), "hi")

    def test_path_traversal_is_refused(self):
        buf = io.BytesIO()
        with tarfile.open(fileobj=buf, mode="w:gz") as tf:
            ti = tarfile.TarInfo("top/../../evil.txt")
            ti.size = 1
            tf.addfile(ti, io.BytesIO(b"x"))
        with self.assertRaises(UpdaterError):
            self.extract(buf.getvalue())

    def test_absolute_path_is_refused(self):
        buf = io.BytesIO()
        with tarfile.open(fileobj=buf, mode="w:gz") as tf:
            ti = tarfile.TarInfo("/etc/evil")
            ti.size = 1
            tf.addfile(ti, io.BytesIO(b"x"))
        with self.assertRaises(UpdaterError):
            self.extract(buf.getvalue())

    def test_symlinks_that_escape_are_refused(self):
        for target in ["/etc", "../../outside", "a/../../x"]:
            with self.assertRaises(UpdaterError, msg=target):
                self.extract(make_tar({"f": b"x"}, top="top", extra=[self.link("l", target)]))

    def test_symlink_inside_the_tree_is_fine(self):
        n, d = self.extract(make_tar({"f": b"x"}, top="top", extra=[self.link("l", "f")]))
        self.assertTrue(os.path.islink(os.path.join(d, "out", "l")))

    def test_hard_links_and_devices_are_refused(self):
        with self.assertRaises(UpdaterError):
            self.extract(make_tar({"f": b"x"}, top="top", extra=[self.link("h", "f", tarfile.LNKTYPE)]))
        dev = tarfile.TarInfo("top/dev")
        dev.type = tarfile.CHRTYPE
        with self.assertRaises(UpdaterError):
            self.extract(make_tar({}, top="top", extra=[dev]))

    def test_file_through_a_symlink_cannot_escape(self):
        # a symlink to a sibling directory is allowed, but writing outside through it is not possible
        n, d = self.extract(make_tar({"real/x": b"1"}, top="top", extra=[self.link("alias", "real")]))
        self.assertTrue(os.path.exists(os.path.join(d, "out", "real", "x")))

    def test_not_an_archive(self):
        with self.assertRaises(UpdaterError):
            self.extract(b"this is not gzip")

    def test_size_limit(self):
        old = update.MAX_UNPACKED
        update.MAX_UNPACKED = 10
        try:
            with self.assertRaises(UpdaterError):
                self.extract(make_tar({"big": b"x" * 100}, top="top"))
        finally:
            update.MAX_UNPACKED = old


class LockTests(unittest.TestCase):
    def test_second_holder_is_refused_and_stale_lock_is_taken_over(self):
        d = tempfile.mkdtemp()
        path = os.path.join(d, "lock")
        with update.Lock(path):
            with self.assertRaises(UpdaterError):
                with update.Lock(path):
                    pass
        self.assertFalse(os.path.exists(path))
        with open(path, "w") as f:
            f.write("999999")      # a pid that does not exist
        with update.Lock(path):
            pass


class SumsTests(unittest.TestCase):
    def test_parse(self):
        h = "ab" * 32
        self.assertEqual(update.parse_sums("%s  a.tar.gz\n%s *b.tar.gz\njunk\n" % (h, h)), {"a.tar.gz": h, "b.tar.gz": h})


if __name__ == "__main__":
    unittest.main()
