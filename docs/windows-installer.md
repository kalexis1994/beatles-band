# The Beatle Band for Windows

## Install from your copy

The split build uses a locally prepared game module. A retail ISO alone
cannot initialize a new account. Setup checks the current Windows account
for the module, then verifies and imports the selected disc. It does not
decrypt the disc executable or download a game module. The previously
published v0.2.0 MSI still asks for a matching readable ELF.

Run `out\TheBeatleBand.msi` on x64 Windows. The first page selects the
Windows language when supported, with English as the fallback. Choose
English, Spanish, French, German, Italian or Brazilian Portuguese and
continue. The game has its own language setting. Allow at least 5 GB of free space
for installation and additional space for graphics caches.

1. Select a readable ISO 9660 disc image (`.iso` or `.img`) or select
   `PS3_GAME\PARAM.SFO` from a complete extracted disc.
2. Check the title ID and destination, then select Install. Keep your
   image or extracted folder available until copying finishes.
3. Open The Beatle Band from the Start menu.

| Supported PS3 disc | Title ID | Application version |
| --- | --- | --- |
| Europe | BLES00532 | 01.00 |
| United States | BLUS30282 | 01.00 |

Setup checks the metadata, archive header and file sizes
before confirmation. During import it verifies every listed file against
the regional SHA-256 manifest. It stages files on the destination volume
and refuses to overwrite an existing game copy. The MSI contains no disc image or standalone ELF.

Setup takes the original artwork from the verified `PS3_GAME/ICON0.PNG` on
your disc. It embeds nine icon sizes from 16 to 256 pixels in the installed
`TheBeatleBand.exe`. Transparent padding keeps the full image visible. The
Start menu shortcut uses that executable. Upgrades and repairs reuse the
installed disc and do not require the ISO again.

New installations default to `C:\Games\The Beatle Band`. Select another
writable local folder on the review page or pass `INSTALLLOCATION` to
Windows Installer. Upgrades reuse the registered folder, including older
installations under `%LOCALAPPDATA%\Programs`. Both editions keep the
disc under `local\bles00532\disc`. On first launch, the game imports
[preferences, saves and songs](user-data.md) into the separate account
directory `%LOCALAPPDATA%\The Beatle Band`. The mounted
disc's title ID selects the in-game content directory. The Rust startup adapter uses the same
title ID to select the compiled tables and calculate regional limits. It
initializes memory before starting PPU workers. Native Linux and explicit
developer ELF launches still use the PS3Recomp loader.

Open **Options → Updates** for [signed Windows updates](updates.md).
Maintenance repairs the desktop program. Uninstall removes the
installer-owned disc copy, preserving settings, saves and
imported songs. To change editions, uninstall and run setup with the
other disc. A standalone ELF left from an earlier installation is preserved.

## Build the package

Use the Windows build environment from the [README](../README.md) with
PowerShell 7, the .NET SDK, the Windows Installer service and the Georgia Bold font.
Run from the repository root with the pinned PS3Recomp checkout and Python
dependencies from `requirements-analysis.txt`. A synthetic PPU probe supplies
the SDK header. The engine build does not read a translated game directory.

~~~powershell
.\tools\build_windows.cmd
.\tools\build_installer.cmd
~~~

The script installs WiX 5.0.2 and the matching UI extension under
`local\wix5` on first use. The source reference is the
[v5.0.2 tag](https://github.com/wixtoolset/wix/releases/tag/v5.0.2).
Edit the project dialogs, localization and vector illustration in
`installer/windows`. The Rust custom actions and disc reader live in
`crates/game-setup`. Artwork and intermediate files go under
`build/installer`. The single unsigned output is `out\TheBeatleBand.msi`.
The custom action library embeds all six WiX localization catalogs. Register
additional catalogs in `crates/game-setup/src/languages.rs` and the language
list in `Dialogs.wxs`. Run `cargo test -p game-setup` to check label coverage.

Build the MSI with an unsigned engine. The packaging script records its
SHA-256 in the installer actions. Setup verifies a staged copy against that
digest before changing its resources, then checks the written icon group
before replacing the file. The installed executable therefore has a different
digest from the one in the MSI. Release verification covers the MSI itself.

For unattended installs, pass the absolute disc path in the public MSI property
`DISCIMAGE`. The execute sequence repeats validation even
when the UI is skipped. To override the setup language, pass `SETUPLANG`
with a catalog tag such as `fr-FR`. Earlier Spanish and English packages
share the upgrade code. Upgrades keep the existing disc.

## Prepare a local module

This developer step requires an existing local PPU/SPU translation and both
reviewed, readable regional inputs. See [the build notes](feasibility.md).
Run it under the Windows account that will use setup.

~~~powershell
cargo run --locked -p startup-image -- local/EBOOT.ELF local/EBOOT-USA.ELF build/startup
.\tools\build_game_module.cmd
~~~

The build compiles the translated CPU functions, SPU programs and private
startup tables into `TheBeatleBand.Game.dll`. It publishes an immutable
copy under `%LOCALAPPDATA%\The Beatle Band\Modules\v1\<sha256>\` and
atomically selects it through `active.sha256`. Both setup and launch check
the file against this local digest. It detects corruption and is not a
signature. Never install modules from untrusted sources. For isolated tests
set `BAND_USER_ROOT` for the module builder and engine. The MSI always
uses the installing account's local app data directory.

The engine loads the v1 module by absolute path and checks the versioned
entry point, structure sizes and dispatch table. It holds the library for
the process lifetime. The engine owns guest memory, scheduling and per-thread
transfer slots. An incompatible change requires a new ABI and a new local
build. Normal engine updates leave the module in place.

## Regional verification

Use an isolated user profile for each test. Check each supported disc and a damaged image in the media dialog. On a clean installation,
the selected title must also appear in the Quickplay snapshot log.
Confirm a damaged image rolls back without creating a shortcut or leaving
the game registered. After a successful install, verify that uninstall
preserves a user-created file beside the disc directory.

On Windows x64, the BLUS30282 test at 1920×1080 reached the main menu
in Spanish, joined Local Quickplay on guitar and entered Hello Goodbye
on Easy. Pause and resume returned to the playable track. This covers
the opening of one on-disc song. Other songs and imported packs need
separate gameplay tests.
