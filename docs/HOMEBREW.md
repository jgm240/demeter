# Homebrew on cultivarOS

Homebrew is open source (BSD) and runs on Darwin with its prefix at `/opt/homebrew`. cultivarOS
keeps that prefix. Whether it works on a booted cultivarOS is **unverified**, since no bootable
image exists yet.

## How it's wired in

1. The installer asks "Install Homebrew on first boot?" (`--no-homebrew` to skip) and writes
   `homebrew=1|0` to `/var/cultivaros/firstboot.conf` on the new volume.
2. `org.cultivaros.firstboot` (a LaunchAgent) runs `cultivaros-firstboot` once at first login.
3. That runs `install-homebrew.sh`, which downloads the **official** Homebrew installer to a
   file, prints its SHA-256 (pin with `CULTIVAROS_BREW_INSTALL_SHA256`), runs it
   non-interactively, adds `brew shellenv` to `/etc/zprofile`, and applies `Brewfile`.

Nothing in this repo downloads or runs Homebrew at install-stage-1 time; it happens on the
installed system, with the user's opt-in.

## Notes

- Homebrew chooses bottles by the OS version the system reports. If cultivarOS reports a version
  Homebrew does not know, it will build from source, which needs a compiler. cultivarOS should
  ship its own toolchain (for example Homebrew's `llvm`).
- Casks install third-party GUI apps, which cultivarOS cannot run. Command-line formulae are
  the expected use.
