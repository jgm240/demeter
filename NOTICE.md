# Notices

*This is a plain-language summary for people reading the project. It is not legal advice.*

## What this repository contains

Original code written for this project: the DemeterOS Shell desktop, its `seed` toolkit and apps,
the Debian packaging, the installer, the updater, the Linux preview-VM scripts, the host window
app, and the logo and icons (drawn in code).

It contains **no third-party binaries and no vendored libraries**.

## Based on Debian

DemeterOS is a derivative of [Debian](https://www.debian.org). Installed systems and live images
are assembled from Debian's own packages, downloaded from Debian's mirrors at install or build
time. Those packages keep their own licenses (mostly GPL and others), and Debian's source is
available from Debian. If you ever distribute an image, you are responsible for providing the
sources and license texts that its packages require.

- "Debian" is a registered trademark of Software in the Public Interest, Inc. DemeterOS is **not**
  Debian, is not endorsed by or affiliated with the Debian project, and does not use the Debian
  name in its own name or the Debian logos in its branding. It says "based on Debian" only to
  describe what it is built from, as Debian's derivatives guidelines ask.
- DemeterOS's `/etc/os-release` identifies the system as DemeterOS (`ID=demeteros`, `ID_LIKE=debian`).

## Things scripts can download for you (never included here)

| What | Used by | License | Notes |
| --- | --- | --- | --- |
| Debian packages (base system, kernel, GRUB, network manager, ...) | installer, live ISO | various (GPL, etc.) | From deb.debian.org at install/build time. |
| Alpine Linux `linux-virt` kernel and modules | `tools/vm/build.sh --download` | GPL and others | Only to boot the quick preview VM. |
| Rust standard library for extra targets | `rustup target add ...` | MIT / Apache-2.0 | Installed by `rustup` into your own toolchain. |

## Names and trademarks

- **DemeterOS** and **DemeterOS Shell** are the names of this project (the code, packages and binaries
  still use the short id `demeter`). They have not been checked
  against any trademark register.
- Apple, Mac, macOS, Xcode and other Apple names are trademarks of Apple Inc. They appear here
  only because a development helper runs the desktop in a macOS window. This project is not
  affiliated with, endorsed by or sponsored by Apple Inc.
- Apple's trademark list includes "Launchpad", "Finder", "Safari", "Spotlight" and "Mission
  Control". DemeterOS avoids them: its app launcher is called **App Grid**, its search is called
  **Search**, and it ships no apps with those names.
- The logo (a "D" with a leaf) and all icons are original artwork drawn in code.

## License

The code in this repository is released under the MIT License (see `LICENSE`). Artwork, icons and
the logo are original and covered by the same license. The third-party items above keep their
own licenses.

## Names that may conflict (found in a quick web search, not a legal clearance)

A quick search found no software or operating system called Demeter or DemeterOS. The word has other uses,
and from general knowledge (not confirmed by that search) at least these are worth checking:

- **Demeter**, a well-known certification mark for biodynamic farming (Demeter International).
  That is agriculture, not software, but the mark is old and widely registered.
- Various other registered or pending marks and products named Demeter in unrelated fields.
- A listing on a download site for a small Linux app called Demeter (alpha, unknown maintainer).

Adding "OS" does **not** make the name safe: a mark is judged on likelihood of confusion, and a
registered mark plus a generic word like "OS" is usually considered confusingly similar when the
goods are software. DemeterOS is also not cleared. Demeter is the name of a Greek goddess, so the
word is common.

Before relying on the name, search the trademark registers (USPTO, EUIPO and your own country)
for DEMETER in classes 9 and 42, and consider asking a trademark lawyer. Renaming is cheap now
and expensive later.

Other names mentioned here (Debian, Asahi Linux, Alpine Linux, QEMU, Rust) belong to their
owners and are used only to describe what the project works with.

## Before you publish

- Run `python3 tools/check-no-apple.py` before every release. It fails if a Mac executable, an
  installer image, or an Apple-trademarked product name ends up in the repository.
- Publish from a clean git repository (the build folders may contain files with old names).
