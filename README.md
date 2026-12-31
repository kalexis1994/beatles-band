# The Beatle Band

This project explores a native PC port of the PS3 edition of *The Beatles: Rock Band*. The main branch
includes inspection tools and tests. The optimized Windows executable plays
the logos and intro with video and audio. On BLES00532, we verified
[navigation to the main menu and Extras](docs/startup.md#main-menu-after-calibration).

**[European edition feasibility report](docs/feasibility.md)** · [Architecture](docs/architecture.md)

The [Windows installer](docs/windows-installer.md) accepts the original
European (BLES00532) and US (BLUS30282) discs. Download the
[latest Windows release](https://github.com/kalexis1994/the-beatle-band/releases/latest),
run TheBeatleBand.msi and select your own readable PS3 disc image.
The release includes a precompiled hybrid module for both editions.
Source-only builds and older installers have separate
[local compilation requirements](docs/windows-installer.md#first-local-build).

For Linux and SteamOS, download the [native Vulkan AppImage](https://github.com/kalexis1994/the-beatle-band/releases/latest/download/TheBeatleBand-x86_64.AppImage).
Follow the [first launch instructions](docs/steamos.md#first-launch) to enable execution. Select your disc image once and launch the same file to play.
It shares the Rust role selector with Windows. Proton remains available for
the Windows input and rendering adapters.

## Rust development

The [development guide](AGENTS.md) applies to first-party code and documentation.
Install stable Rust with rustup. See the [Linux dependencies](docs/steamos.md#native-vulkan-build)
for a native Vulkan build. On Windows, install Visual Studio Build Tools with
the x64 C++ tools, the Windows SDK and CMake. If rustup defaults to GNU,
run `rustup override set stable-x86_64-pc-windows-msvc` in the repository root.
On Windows, Cargo builds the SDL3 gamepad subsystem from source and links
it statically into the desktop executable.

- [ps3-executable](crates/ps3-executable/src/lib.rs) parses SELF and ELF64
  headers from bytes without file, process or SDK dependencies.
- [inspect-eboot](crates/inspect-eboot/src/main.rs) reads a SELF from stdin
  and writes JSON. The disc inventory invokes it through Cargo. Python
  coordinates 7-Zip, PARAM.SFO parsing and SDK checks.
- [band-lobby](crates/band-lobby/README.md) models local device ownership,
  role reservations and vocal groups. Run `cargo test -p band-lobby` to
  replay the multiplayer cases without an ISO or connected hardware.

Run these checks without an ISO or reference clones.

~~~powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
~~~

## Windows executable

Double-click `dist\The Beatles Rock Band.exe` to run without the supervisor's time limit.
The executable looks for `local\bles00532\disc\PS3_GAME`
under the project root alongside `dist`. The launcher automatically imports
[user data](docs/user-data.md) into `%LOCALAPPDATA%\The Beatle Band`.
Session caches go in `Cache\play` under that directory. When started
without a console, the launcher writes diagnostics to `last-run.log` there.

After [configuring the optimized build](docs/feasibility.md), regenerate the
single output file from the project root in a Visual Studio build environment
with CMake, Ninja and Clang available.

~~~powershell
.\tools\build_windows.cmd
~~~

See [build inputs](docs/windows-installer.md#build-the-package) for local module preparation and CI packaging.

## Controlled startup

Once the local copy and executable are ready, run this from the repository root.

~~~powershell
cargo run --locked -p boot-check -- 75
~~~

The [Rust launcher](crates/boot-check/src/main.rs) limits this run to 75 seconds.
Exit code 124 indicates the expected timeout. Logs and diagnostic saves go in
`Cache/runs/` under the user data directory.
See [diagnostics and mounting](docs/startup.md).

## PC controls

Windows prompts follow the active device. Hover over a supported option for
a steady highlight and click to select it. Enter confirms and Escape goes back.
See the [control map and glyph export guide](docs/controls.md).

## Inspect a local copy

Run PowerShell from the repository root with Rust, Python 3.11 or later and 7-Zip.
The `--check-sdk` option and native tests require the PS3Recomp clone. Native
tests also use Clang and Ninja.

~~~powershell
.\.venv\Scripts\python.exe tools/inspect_disc.py ..\beatles-rock-band-ps3.iso --check-sdk
.\tools\check_native.cmd full
~~~

For a custom 7-Zip installation, add `--seven-zip "D:\path\7z.exe"`.
The reader checks the ISO 9660 directory, reads PARAM.SFO and EBOOT.BIN in
memory, computes the SHA-256 digest of the entire image and writes the inventory
to `local/disc.json`. The digest helps compare copies. It cannot verify origin.

The inspected image has 22 files including 10 ARK parts. PARAM.SFO reports
BLES00532 (Europe), APP_VER 01.00 and VERSION 01.01. Automatic UDF detection
in 7-Zip 26.02 reports a header error and trailing data. The `7z t -tIso`
read test succeeds. The UDF view remains unverified.

## Local references

Independent clones live under `references/` and are excluded from Git.
The analysis used the following revisions.

- [TBRBRecomp](https://github.com/ElGuslml/TBRBRecomp/tree/53e7c03909c46fb897370009d30076ee714dae28) · 53e7c03. Includes all three direct submodules.
- [thebeatlesrockband-pcport](https://github.com/mercurialw0rld/thebeatlesrockband-pcport/tree/2736d8b4c6282738417789e883fa76203988ec03) · 2736d8b. This clone uses `* text=auto !eol` in .git/info/attributes to preserve original line endings.
- [ps3recomp](https://github.com/sp00nznet/ps3recomp/tree/e85647a33ce5f9391788f0e3f52ab395a7fe6a89) · e85647a. Built library and synthetic validation.
- [Rock Band 3](https://github.com/DarkRTA/rb3/tree/5e34ff1a592632fcf7f0f067c56f8e91b403ae92) · 5e34ff1. Partial clone of the Wii rhythm, audio and file classes.

Keep game copies, reports and generated artifacts in `local/` or `build/`.
Exclude them from commits. The original disc image can stay outside the tree.
