# cultivarOS architecture

cultivarOS is an experimental operating system built from open-source parts. It contains **no
proprietary Apple software and does not need any to build or run**.

## What "based on Darwin" means here

Darwin is the open-source core that Apple publishes at <https://github.com/apple-oss-distributions>
under the Apple Public Source License (APSL): the XNU kernel, libSystem, dyld, launchd and BSD
tools. cultivarOS's plan is to build that published source itself. This repository does not
contain any of it; `system/fetch-darwin.sh` downloads pinned tags on request.

Constraints that shape the design:

1. **Kernel.** Only what Apple publishes can be used. The published XNU source for macOS 26.5
   refers to a few headers that are not published (TrustCache, CoreEntitlements), so building
   it needs workarounds. Research on this lives in `boot/xnu-uefi` and is not booting yet.
2. **Graphics.** There is no open GPU driver for Apple hardware. cultivar Shell is a
   **software-rendered** desktop drawing to a framebuffer; GPU acceleration is out of scope.
3. **Apps.** cultivarOS apps use the `seed` toolkit and ship as bundles (a folder with an
   `Info.plist`). Third-party programs that need other frameworks will not run.
4. **Homebrew.** Homebrew is open source and can be offered at first boot; see
   [HOMEBREW.md](HOMEBREW.md).

## Status

| Part | State |
| --- | --- |
| cultivar Shell and apps | working, run in a Linux preview VM ([VM.md](VM.md)) and in a macOS window ([HOST.md](HOST.md)) |
| Installer | dry-run scaffold; refuses to change disks until a real, checksummed payload exists |
| Bootable cultivarOS image | **does not exist yet** |
| Source-built XNU + UEFI loader | research, not booting |

## Components

```
 recoveryOS ── step2.sh ─ kmutil/bputil ──► boot policy for the cultivarOS volume
 host Mac ──── installer (Python) ────────► resize container, create volume, write system image
 cultivarOS volume
   ├─ System: Darwin userland (built from source), cultivar Shell, apps
   ├─ Data:   /Users, /Applications, /opt/homebrew
   └─ launchd ─► cultivar (shell) ─► apps (bundles, seed toolkit)
```

## cultivar Shell

- `seed`: canvas (software rasteriser), bitmap font, widgets, events, PNG encoder, plist parser,
  theme and settings, 3D wallpapers.
- `cultivar`: window manager, menu bar, dock, App Grid, bundle discovery. Backend-agnostic:
  headless (PNG frames, used for tests), a Linux framebuffer guest, and a macOS window host.
- Apps run in-process behind an `App` trait for now; out-of-process apps over IPC come later.

## Unverified assumptions (validate on a spare machine)

- A custom `launchd` payload boots on a volume with reduced security.
- The boot firmware's framebuffer is usable without a vendor display driver.
- Homebrew's bottles work on a source-built Darwin userland.
