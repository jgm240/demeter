# DiomedesOS architecture

DiomedesOS is a Linux distribution **based on Debian**. It adds a small, software-rendered desktop
(DiomedesOS Shell), its own apps, an installer and an updater. Everything else (kernel, userland,
package manager, security updates) is Debian, installed from Debian's own mirrors.

## What "based on Debian" means

- The installed system is a normal Debian 13 ("trixie") system created with `debootstrap`.
- DiomedesOS adds a few packages on top: `diomedes-shell` (the desktop, the apps and a systemd
  session service) and `diomedes-desktop` (a metapackage that pulls in what a usable desktop
  needs). They are built from this repository (`debian/`).
- `/etc/os-release` says `ID=diomedesos`, `ID_LIKE=debian`, so tools that understand Debian
  derivatives treat it as one. Debian's own file is kept aside with `dpkg-divert`.
- Packages come from Debian (`apt`). The **Nursery** app is a front end for `apt`.
- DiomedesOS is not Debian and is not endorsed by the Debian project; see [NOTICE.md](../NOTICE.md).

## Design choices

1. **No display server, no GPU driver needed.** DiomedesOS Shell is software-rendered and draws
   to the Linux framebuffer (`/dev/fb0`), reading input from evdev. It works on any machine
   Linux can boot, at the cost of no GPU acceleration.
2. **Apps** use the `seed` toolkit and ship as bundles (a folder with an `Info.plist`). They run
   inside the shell process today; a panic in one app is caught and does not take the desktop down.
3. **Small and dependency-free.** The Rust workspace has no third-party crates, so it builds
   offline from this tree and is easy to package for Debian.

## Components

```
 live ISO (live-build) ──► installer (Python) ──► debootstrap Debian ──► + diomedes-desktop
                                                         │
 installed system                                        ▼
   Debian base ── systemd ── diomedes-session@USER.service ──► diomedes-session (DiomedesOS Shell)
                                                                 ├─ seed toolkit (canvas, widgets, theme)
                                                                 └─ apps (bundles in /usr/share/diomedes/apps)
 updater (Python) ── private GitHub repo ──► source/install folder (with rollback)
 apt ── Debian mirrors ──► the base system and packages (Nursery is its front end)
```

## Status

| Part | State |
| --- | --- |
| DiomedesOS Shell and apps | working; run in a macOS window ([HOST.md](HOST.md)) and a Linux preview VM ([VM.md](VM.md)) |
| Installer (`installer/`) | plan builder and dry-run tested; **not yet run on a real disk** |
| Debian packages (`debian/`) | written; **not yet built** |
| Live ISO (`packaging/live-build`, `tools/build-iso.sh`) | written; **not yet built** |
| Updater (`updater/`) | working against the private GitHub repo ([UPDATER.md](UPDATER.md)) |
| Apple Silicon | not supported by Debian itself; see below |

## Apple Silicon

Debian does not boot on Apple Silicon Macs by itself. The Asahi Linux project supplies the
bootloader chain and kernel for that. DiomedesOS's installer targets UEFI machines (PCs, ARM
servers, virtual machines). Running it on an Apple Silicon Mac would mean first installing
Asahi's UEFI environment; that path is untested here.

## DiomedesOS Shell

- `seed`: canvas (software rasteriser), bitmap font, widgets, events, PNG encoder, plist parser,
  theme and settings, 3D wallpapers, procedural icons and logo.
- `diomedes`: window manager, menu bar, dock, App Grid, search, bundle discovery. Backends:
  headless (PNG frames, used for tests), the Linux framebuffer (`diomedes-session`, and
  `diomedes-vm` for the preview VM), and a macOS window host for development.
- `diomedes-apps`: the built-in apps behind an `App` trait.
