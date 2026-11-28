# DiomedesOS Shell on macOS (host window)

Runs DiomedesOS Shell in a normal window under the host's own window manager. This is a
development and preview tool; it is not part of DiomedesOS itself. It needs Xcode's command-line
tools to build (for `swiftc`). The Swift front-end (`host/macos/main.swift`) only owns the
window, mouse and keyboard; all desktop logic is in the Rust core.

```bash
tools/host/run.sh                 # build and open the window
tools/host/run.sh --size 1440x900
tools/host/run.sh --dark --accent "#ff9f0a" --wallpaper orbs
tools/host/run.sh --pin "/path/to/Some.app"   # add your own app to the dock
```

Full screen: View > Enter Full Screen (⌃⌘F) for a desktop-like experience.

## What works

- All DiomedesOS apps run inside DiomedesOS Shell windows. Grove and Stem work on your real home folder.
- Apps you add with `--pin` sit after the separator in the dock. Clicking one opens it with the
  host system, as its own window outside DiomedesOS Shell. Nothing is pinned by default.
- Resizable window; the clock shows local time (12 or 24 hour, from Settings).

## Limits

- The host system still draws its own menu bar and dock around the window.
- Pinned apps are not embedded in DiomedesOS Shell.
- The picture is software-rendered and scaled up with crisp pixels on high-DPI screens.
- Tasks saves to `~/.diomedes/tasks.txt`; Stem runs real shell commands.

## How it fits together

`de/crates/host` exposes a small C interface (`de/crates/host/include/diomedes.h`) over the Rust
shell: create, resize, pointer/key events, `diomedes_render` (RGBA frame), bundle info, icons.
The Swift app calls it from a 30 fps timer and an `NSView`. `--snapshot out.png` renders the real
view headlessly, which is how it is tested without a display.
