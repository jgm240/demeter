# Updater (private repository)

`updater/` updates a DiomedesOS install from the GitHub repository, including a **private** one,
using your own GitHub token. Python standard library only (works with macOS's `/usr/bin/python3`).

```sh
updater/update.sh login          # sign in once (see below)
updater/update.sh check          # exit code 10 means an update is available
updater/update.sh update         # download, verify, install (asks first; --yes to skip)
updater/update.sh rollback       # go back to the previous version
updater/update.sh status         # who you are signed in as, what is installed
```

Common options: `--channel stable|main` (stable = latest GitHub release, main = newest commit on the
default branch), `--dest DIR` (install folder, default `~/.diomedes/current`), `--repo owner/name`
(default `jgm240/diomedesos`), `--dry-run`, `--sha256 HEX`.

## Signing in

The updater looks for a token in this order:

1. `DIOMEDES_TOKEN` in the environment (for CI).
2. The token saved by `login` in `~/.diomedes/updater/token` (file mode 0600, folder 0700).
3. The GitHub CLI's login (`gh auth token`), if `gh` is installed. Skip with `--no-gh`.

`login` accepts a pasted token (hidden prompt), `--with-token` (read from stdin), or `--device`
(GitHub's device flow: you type a short code at github.com; needs the client id of an OAuth app,
`--client-id` or `DIOMEDES_OAUTH_CLIENT_ID`; no app is registered for this project yet). `login`
asks GitHub whether the token can read the repository **before** saving it.

**Use a fine-grained personal access token limited to this one repository with read-only
"Contents" permission** (GitHub, Settings, Developer settings, Fine-grained tokens). It cannot
change anything even if it leaks. A classic `repo` token or `gh`'s login works, but can do far more.

## What it protects against

- The token is sent only to `api.github.com`, in a header, never in a URL. GitHub redirects
  downloads to another host; the updater follows redirects itself and **drops the token** there.
  It refuses plain `http` (except `localhost`, for tests). Output and errors never contain the token.
- The archive is unpacked by the updater, not by `tar`: it rejects `..` and absolute paths, links
  that leave the tree, hard links and devices, and stops at size and file-count limits.
- The new version is unpacked beside the old one, checked (`LICENSE`, `NOTICE.md`, `README.md` must
  be present), then swapped in. The old version stays in `<dest>.previous` for `rollback`. A failed
  update leaves the old version in place.
- The updater only replaces a folder that carries its marker file (`.diomedes-managed`), so a
  wrong `--dest` cannot wipe an unrelated directory. One update runs at a time (lock file).

## Verification, honestly

- **Stable channel with a checksummed release:** if the release has an asset `diomedes-*.tar.gz`
  and a `SHA256SUMS` asset listing it, the archive is verified against it and refused on mismatch.
  This is what protects you if the GitHub account or repo were tampered with only partially, but note
  both files come from the same release, so it is integrity, not a signature.
- **Otherwise** (main channel, or a release without checksums) the archive is GitHub's generated
  source archive, trusted because it came over HTTPS from the repository you authenticated to.
  The updater says so after installing. Pass `--sha256` if you know the expected hash.
- There is no code signing yet. Do not point `--repo` at repositories you do not trust: an update
  is code that you will run.

## Not covered yet

- Nothing runs automatically; there is no background check, and the Settings app has no update screen.
- It updates a DiomedesOS source/install folder. An installed system's Debian packages are updated
  with `apt` (the Nursery app does this); DiomedesOS's own packages will come from a package
  repository once one exists.

Tests: `python3 -m unittest discover -s updater/tests` (a fake GitHub on localhost; no network).
