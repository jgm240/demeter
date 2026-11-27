#!/usr/bin/env python3
"""Publishing check: fail if the repository contains Apple software or Apple-trademarked names.

Looks for (1) Apple executables (Mach-O / universal binaries), (2) installer or system images
and Apple bundle names, (3) bundle identifiers under com.apple., and (4) Apple product names that
are on Apple's trademark list and must not be used as cultivarOS feature or app names.
NOTICE.md and this script are exempt because they have to name them.

  python3 tools/check-no-apple.py [root]      exit status 1 if anything is found
"""
import os
import re
import sys

SKIP_DIRS = {"build", "target", ".git", "node_modules", ".build"}
EXEMPT_FILES = {"NOTICE.md", "check-no-apple.py", "test_check_no_apple.py"}
MACHO_MAGICS = {b"\xfe\xed\xfa\xce", b"\xfe\xed\xfa\xcf", b"\xce\xfa\xed\xfe", b"\xcf\xfa\xed\xfe"}
BAD_EXTENSIONS = {".dmg", ".pkg", ".ipsw", ".kext", ".dylib", ".tbd"}
BAD_NAMES = {"dyld_shared_cache", "Xcode.app", "Safari.app", "Finder.app", "Dock.app", "Terminal.app", "Disk Utility.app"}
# Apple trademarks that appear on https://www.apple.com/legal/intellectual-property/trademark/appletmlist.html
TRADEMARKS = ["Launchpad", "Finder", "Safari", "Spotlight", "Mission Control", "Siri", "Time Machine", "Stage Manager", "AirDrop", "FaceTime", "iMessage", "Retina"]
TEXT_EXTENSIONS = {".rs", ".swift", ".py", ".sh", ".md", ".toml", ".json", ".plist", ".h", ".c", ".txt", ".yml", ".yaml", ""}


def is_apple_binary(head):
    if head[:4] in MACHO_MAGICS:
        return True
    # Universal binaries share 0xCAFEBABE with Java class files; fat headers carry a small arch count.
    return head[:4] == b"\xca\xfe\xba\xbe" and 0 < int.from_bytes(head[4:8], "big") <= 30


def scan(root):
    findings = []
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
        for d in dirnames:
            if d in BAD_NAMES:
                findings.append((os.path.relpath(os.path.join(dirpath, d), root), "Apple bundle or system file name"))
        for f in filenames:
            p = os.path.join(dirpath, f)
            rel = os.path.relpath(p, root)
            ext = os.path.splitext(f)[1].lower()
            if f in BAD_NAMES or f.startswith("dyld_shared_cache") or ext in BAD_EXTENSIONS:
                findings.append((rel, "Apple installer, image or system file type"))
                continue
            try:
                with open(p, "rb") as fh:
                    head = fh.read(8)
                    if is_apple_binary(head):
                        findings.append((rel, "Mac executable (Mach-O)"))
                        continue
                    if f in EXEMPT_FILES or ext not in TEXT_EXTENSIONS:
                        continue
                    fh.seek(0)
                    text = fh.read(2_000_000).decode("utf-8", errors="ignore")
            except OSError:
                continue
            if "com.apple." in text and ext in (".plist", ".json", ".swift", ".rs", ".py"):
                findings.append((rel, "bundle identifier under com.apple."))
            for t in TRADEMARKS:
                if re.search(r"(?<![A-Za-z])" + re.escape(t) + r"(?![A-Za-z])", text):
                    findings.append((rel, "Apple trademark used as a name: " + t))
    return findings


def main(argv=None):
    argv = argv if argv is not None else sys.argv[1:]
    root = os.path.abspath(argv[0] if argv else os.path.join(os.path.dirname(__file__), ".."))
    found = scan(root)
    for path, why in sorted(found):
        print("%s: %s" % (path, why))
    print("%d finding(s) in %s" % (len(found), root))
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
