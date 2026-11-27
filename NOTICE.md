# Notices

*This is a plain-language summary for people reading the project. It is not legal advice.*

## What this repository contains

Original code, written for this project: the cultivar Shell desktop, its `seed` toolkit and apps,
the installer scaffold, the Linux preview-VM scripts, the host window app, a UEFI loader
experiment, and the logo and icons (drawn in code).

It contains **no Apple software and no third-party binaries**: no Apple executables, frameworks,
system apps, installers, icons or fonts, and no vendored libraries. Nothing in the repository
copies software from a Mac.

## Things scripts can download for you (never included here)

| What | Used by | License | Notes |
| --- | --- | --- | --- |
| Darwin sources (XNU and others) from github.com/apple-oss-distributions | `system/fetch-darwin.sh`, research in `boot/` | Apple Public Source License (APSL) | You fetch them yourself. Modified versions you distribute must follow the APSL. |
| Alpine Linux `linux-virt` kernel and modules | `tools/vm/build.sh --download` | GPL and others | Used only to boot the preview VM. If you ever distribute a VM image, you must provide its source. |
| Rust standard library for extra targets | `rustup target add ...` | MIT / Apache-2.0 | Installed by `rustup` into your own toolchain. |
| Homebrew | first-boot step on an installed system | BSD-2-Clause | Downloaded from Homebrew on the installed machine, only if the user opts in. |

## Apple's software license

Apple's macOS Software License Agreement licenses macOS for use on Apple-branded systems, and
does not allow copying, modifying or making derivative works of Apple's software (apart from
specific open-source components it names). So this project does not bundle, copy or modify
macOS, and the installer never touches Apple's installers or apps. Anyone distributing builds
of this project should keep it that way.

## Names and trademarks

- **cultivarOS** (written with a lowercase c) and **cultivar Shell** are the names of this
  project. They have not been checked against any trademark register. Do a search for your
  country before relying on them.
- Apple, Mac, macOS, Xcode and other Apple names are trademarks of Apple Inc. (Darwin is the name of Apple's open-source core.) They appear
  here only to describe what the project is based on or runs next to. This project is not
  affiliated with, endorsed by or sponsored by Apple Inc.
- Apple's trademark list includes "Launchpad", "Finder", "Safari", "Spotlight" and "Mission
  Control". cultivarOS avoids them: its app launcher is called **App Grid**, and it ships no apps
  with those names.
- The logo (a stylised tree) and all icons are original artwork drawn in code.

## License

The code in this repository is released under the MIT License (see `LICENSE`). Artwork, icons and
the logo are original and covered by the same license. The third-party items in the table above
keep their own licenses.

## Names that may conflict (found in a quick web search, not a legal clearance)

A quick search found no existing operating system called cultivarOS or Cultivar OS, and no
GitHub project by that name. "Cultivar" is an ordinary English word (a cultivated plant
variety), so it is also used by others:

- **CULTIVAR**, pending US trademark applications by the Napa Valley Farmworker Foundation
  (class 41, education and entertainment, filed 2025) and by Trulieve, Inc. (filed 2026).
  Neither appears to cover operating systems, but check the goods and services yourself.
- **Cultivar**, a financial-operations (accounting) service for consumer-goods brands.
- **Best Cultivar**, a soybean-variety selection app, and many farming apps that use the plain
  word in a descriptive way.

Because the word is common and descriptive, the name is easy to search for but hard to claim
exclusively. Aggregator websites are not official records. Before relying on "cultivarOS",
search the trademark register (USPTO TSDR, EUIPO, and your own country) for CULTIVAR in
classes 9 and 42, and consider asking a trademark lawyer. Renaming is cheap now and
expensive later.

Other names mentioned here (Asahi Linux, Homebrew, Alpine Linux, QEMU, Rust) belong to their
owners and are used only to describe what the project works with.

## Before you publish

- Run `python3 tools/check-no-apple.py` before every release. It fails if a Mac executable, an
  installer image, or an Apple-trademarked product name ends up in the repository.
- Publish from a clean git repository (the build folders contain files with the old name).
