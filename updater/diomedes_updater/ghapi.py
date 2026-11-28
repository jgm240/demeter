"""A tiny GitHub client on the standard library.

Security rules this module enforces:
  * the token is only ever sent to the API origin, in an Authorization header (never in a URL);
  * redirects are followed by hand, and the token is dropped as soon as a redirect leaves the
    API origin (GitHub sends downloads to a different host);
  * the token is never sent over plain http, except to localhost (used by the tests);
  * error messages never include request headers.
"""
import hashlib
import json
import urllib.error
import urllib.parse
import urllib.request

from .errors import ApiError, AuthError

API = "https://api.github.com"
LOCAL_HOSTS = ("127.0.0.1", "localhost", "::1")
CHUNK = 64 * 1024


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def origin(url):
    u = urllib.parse.urlsplit(url)
    return (u.scheme, u.hostname, u.port or (443 if u.scheme == "https" else 80))


def check_transport(url):
    u = urllib.parse.urlsplit(url)
    if u.scheme == "https" or (u.scheme == "http" and u.hostname in LOCAL_HOSTS):
        return
    raise ApiError("refusing to use an insecure address: %s://%s" % (u.scheme, u.hostname))


class Client:
    def __init__(self, token=None, api_base=API, timeout=30):
        check_transport(api_base)
        if token is not None and (not token.isprintable() or " " in token):
            raise AuthError("the token contains characters that are not allowed")
        self.token = token
        self.api_base = api_base.rstrip("/")
        self.timeout = timeout

    def _map(self, e):
        if e.code == 401:
            return AuthError("GitHub rejected the token (wrong, expired or revoked). Run: login", 401)
        if e.code == 403:
            if e.headers.get("X-RateLimit-Remaining") == "0":
                return ApiError("GitHub rate limit reached; try again later", 403)
            return AuthError("the token is valid but not allowed to read this repository", 403)
        if e.code == 404:
            return ApiError("not found. For a private repository this also means the token cannot see it", 404)
        return ApiError("GitHub returned HTTP %d" % e.code, e.code)

    def _open(self, url, accept):
        opener = urllib.request.build_opener(_NoRedirect)
        for _ in range(6):
            check_transport(url)
            req = urllib.request.Request(url, headers={
                "Accept": accept,
                "User-Agent": "diomedes-updater",
                "X-GitHub-Api-Version": "2022-11-28",
            })
            if self.token and origin(url) == origin(self.api_base):
                req.add_header("Authorization", "Bearer " + self.token)
            try:
                return opener.open(req, timeout=self.timeout)
            except urllib.error.HTTPError as e:
                if e.code in (301, 302, 303, 307, 308) and e.headers.get("Location"):
                    url = urllib.parse.urljoin(url, e.headers["Location"])
                    e.close()
                    continue
                raise self._map(e)
            except urllib.error.URLError as e:
                raise ApiError("network error: %s" % (e.reason,))
            except OSError as e:
                raise ApiError("network error: %s" % e)
        raise ApiError("too many redirects")

    def get_json(self, path):
        with self._open(self.api_base + path, "application/vnd.github+json") as r:
            return json.loads(r.read().decode("utf-8"))

    def download(self, path, dest_path, max_bytes, accept="application/vnd.github+json"):
        """Stream `path` to `dest_path`; returns the SHA-256 hex digest. Aborts past `max_bytes`."""
        h = hashlib.sha256()
        total = 0
        with self._open(self.api_base + path, accept) as r, open(dest_path, "wb") as f:
            while True:
                chunk = r.read(CHUNK)
                if not chunk:
                    break
                total += len(chunk)
                if total > max_bytes:
                    raise ApiError("download is larger than the %d MiB limit" % (max_bytes >> 20))
                h.update(chunk)
                f.write(chunk)
        return h.hexdigest()
