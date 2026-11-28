# Notices

*This is a plain-language summary for people reading the project. It is not legal advice.*

## What this repository contains

Original code written for this project: the DiomedesOS Shell desktop, its `seed` toolkit and apps,
the Debian packaging, the installer, the updater, the Linux preview-VM scripts, the host window
app, and the logo and icons (drawn in code).

It contains **no third-party binaries and no vendored libraries**.

## Based on Debian

DiomedesOS is a derivative of [Debian](https://www.debian.org). Installed systems and live images
are assembled from Debian's own packages, downloaded from Debian's mirrors at install or build
time. Those packages keep their own licenses (mostly GPL and others), and Debian's source is
available from Debian. If you ever distribute an image, you are responsible for providing the
sources and license texts that its packages require.

- "Debian" is a registered trademark of Software in the Public Interest, Inc. DiomedesOS is **not**
  Debian, is not endorsed by or affiliated with the Debian project, and does not use the Debian
  name in its own name or the Debian logos in its branding. It says "based on Debian" only to
  describe what it is built from, as Debian's derivatives guidelines ask.
- DiomedesOS's `/etc/os-release` identifies the system as DiomedesOS (`ID=diomedesos`, `ID_LIKE=debian`).

## Things scripts can download for you (never included here)

| What | Used by | License | Notes |
| --- | --- | --- | --- |
| Debian packages (base system, kernel, GRUB, network manager, ...) | installer, live ISO | various (GPL, etc.) | From deb.debian.org at install/build time. |
| Alpine Linux `linux-virt` kernel and modules | `tools/vm/build.sh --download` | GPL and others | Only to boot the quick preview VM. |
| News feeds (BBC, NPR, The Guardian, Deutsche Welle, ...) | News app, desktop widget | the publishers' own terms | Headlines and short summaries are fetched on demand and cached in your home folder; nothing is bundled. Check each publisher's feed terms before relying on them. |
| Weather from wttr.in | Weather app, desktop widget | wttr.in's terms | Fetched on demand with `curl`; no data is bundled. |
| Rust standard library for extra targets | `rustup target add ...` | MIT / Apache-2.0 | Installed by `rustup` into your own toolchain. |

## Names and trademarks

- **DiomedesOS** and **DiomedesOS Shell** are the names of this project (the code, packages and binaries
  still use the short id `diomedes`). They have not been checked
  against any trademark register.
- Apple, Mac, macOS, Xcode and other Apple names are trademarks of Apple Inc. They appear here
  only because a development helper runs the desktop in a macOS window. This project is not
  affiliated with, endorsed by or sponsored by Apple Inc.
- Apple's trademark list includes "Launchpad", "Finder", "Safari", "Spotlight" and "Mission
  Control". DiomedesOS avoids them: its app launcher is called **App Grid**, its search is called
  **Search**, and it ships no apps with those names.
- The logo (a "D" with a leaf) and all icons are original artwork drawn in code.

## License

The code in this repository is released under the MIT License (see `LICENSE`). Artwork, icons and
the logo are original and covered by the same license. The third-party items above keep their
own licenses.

## Names that may conflict

DiomedesOS has **not** been searched against any trademark register or software index. Diomedes is
a hero of Greek myth, so the word is common, and other products or companies may use it. Before
relying on the name, search the registers (USPTO, EUIPO and your own country) for DIOMEDES in
classes 9 and 42, check package indexes and GitHub for clashes, and consider asking a trademark
lawyer. Renaming is cheap now and expensive later.
