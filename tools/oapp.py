#!/usr/bin/env python3
"""oapp: create, check and sign .app bundles for cultivarOS.

  oapp.py new --builtin grove --name Grove --out apps/     # in-process cultivar app
  oapp.py new --exe ./mytool --name MyTool --id org.me.mytool --out apps/   # external app
  oapp.py check apps/Grove.app
  oapp.py icon apps/Grove.app build/icons/grove.icns
  oapp.py sign  apps/MyTool.app        # ad-hoc codesign (Apple Silicon needs signed Mach-O)
"""
import argparse
import os
import plistlib
import shutil
import stat
import subprocess
import sys

STUB = """#!/bin/sh
# Built-in cultivarOS app: cultivar hosts it in-process. Open it from the cultivar dock.
echo "{name} is a built-in cultivarOS app. Launch it from cultivar." >&2
exit 1
"""
REQUIRED = ["CFBundleName", "CFBundleIdentifier", "CFBundleExecutable", "CFBundlePackageType"]


def create(out, name, builtin=None, exe=None, bundle_id=None, version="0.1"):
    if (builtin is None) == (exe is None):
        raise SystemExit("give exactly one of --builtin or --exe")
    app = os.path.join(out, name + ".app")
    if os.path.exists(app):
        raise SystemExit("already exists: %s" % app)
    macos = os.path.join(app, "Contents", "MacOS")
    os.makedirs(macos)
    os.makedirs(os.path.join(app, "Contents", "Resources"))
    exe_name = builtin or os.path.basename(exe)
    target = os.path.join(macos, exe_name)
    if builtin:
        with open(target, "w") as f:
            f.write(STUB.format(name=name))
    else:
        shutil.copy2(exe, target)
    os.chmod(target, os.stat(target).st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    info = {
        "CFBundleName": name,
        "CFBundleDisplayName": name,
        "CFBundleIdentifier": bundle_id or "org.cultivaros.%s" % (builtin or exe_name),
        "CFBundleExecutable": exe_name,
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": version,
    }
    if builtin:
        info["CultivarBuiltin"] = builtin
    with open(os.path.join(app, "Contents", "Info.plist"), "wb") as f:
        plistlib.dump(info, f, fmt=plistlib.FMT_XML)
    return app


def check(app):
    """Return a list of problems (empty = fine)."""
    problems = []
    if not app.rstrip("/").endswith(".app") or not os.path.isdir(app):
        return ["not a .app directory"]
    p = os.path.join(app, "Contents", "Info.plist")
    try:
        with open(p, "rb") as f:
            info = plistlib.load(f)
    except Exception as e:  # missing or malformed
        return ["Info.plist unreadable: %s" % e]
    problems += ["missing key %s" % k for k in REQUIRED if k not in info]
    exe = info.get("CFBundleExecutable")
    if exe:
        ep = os.path.join(app, "Contents", "MacOS", exe)
        if not os.path.isfile(ep):
            problems.append("executable not found: Contents/MacOS/%s" % exe)
        elif not os.access(ep, os.X_OK):
            problems.append("executable bit not set: %s" % exe)
    return problems


def set_icon(app, icns):
    """Copy an .icns into the bundle and point CFBundleIconFile at it."""
    problems = check(app)
    if problems:
        raise SystemExit("not a valid bundle: %s" % "; ".join(problems))
    if not os.path.isfile(icns):
        raise SystemExit("icon not found: %s" % icns)
    res = os.path.join(app, "Contents", "Resources")
    os.makedirs(res, exist_ok=True)
    shutil.copy2(icns, os.path.join(res, "AppIcon.icns"))
    plist_path = os.path.join(app, "Contents", "Info.plist")
    with open(plist_path, "rb") as f:
        info = plistlib.load(f)
    info["CFBundleIconFile"] = "AppIcon"
    with open(plist_path, "wb") as f:
        plistlib.dump(info, f, fmt=plistlib.FMT_XML)


def sign(app):
    if sys.platform != "darwin":
        raise SystemExit("codesign is only available on Darwin")
    subprocess.run(["codesign", "--force", "--deep", "--sign", "-", app], check=True)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    n = sub.add_parser("new")
    n.add_argument("--name", required=True)
    n.add_argument("--out", default=".")
    n.add_argument("--builtin")
    n.add_argument("--exe")
    n.add_argument("--id")
    n.add_argument("--version", default="0.1")
    c = sub.add_parser("check")
    c.add_argument("app", nargs="+")
    i = sub.add_parser("icon")
    i.add_argument("app")
    i.add_argument("icns")
    s = sub.add_parser("sign")
    s.add_argument("app")
    a = ap.parse_args(argv)
    if a.cmd == "new":
        print(create(a.out, a.name, a.builtin, a.exe, a.id, a.version))
    elif a.cmd == "check":
        bad = 0
        for app in a.app:
            probs = check(app)
            print("%s: %s" % (app, "ok" if not probs else "; ".join(probs)))
            bad += bool(probs)
        return 1 if bad else 0
    elif a.cmd == "icon":
        set_icon(a.app, a.icns)
        print("%s: icon set" % a.app)
    else:
        sign(a.app)
    return 0


if __name__ == "__main__":
    sys.exit(main())
