# The Beatle Band for Windows

## Install from your copy

Run `out\TheBeatleBand.msi` on x64 Windows. The first page selects the
Windows language when supported, with English as the fallback. Choose
English, Spanish, French, German, Italian or Brazilian Portuguese and
continue. The game has its own language setting. Allow at least 5 GB of free space
for installation and additional space for graphics caches.

1. Select a readable ISO 9660 disc image (`.iso` or `.img`) or select
   `PS3_GAME\PARAM.SFO` from a complete extracted disc.
2. Choose the readable `EBOOT.ELF` belonging to that exact release. Setup
   looks for a sibling file beside the image. The original `EBOOT.BIN`
   stays on the disc. Supply the ELF separately.
3. Check the title ID and destination, then select Install. Keep the
   source files available until the copy finishes.
4. Open The Beatle Band from the Start menu.

| Supported PS3 disc | Title ID | Application version |
| --- | --- | --- |
| Europe | BLES00532 | 01.00 |
| United States | BLUS30282 | 01.00 |

Setup checks the metadata, archive header, file sizes and regional ELF
before confirmation. During import it verifies every listed file against
the regional SHA-256 manifest. It stages files on the destination volume
and refuses to overwrite an existing game copy. Both the ISO and the ELF
remain outside the MSI.

New installations default to `C:\Games\The Beatle Band`. Select another
writable local folder on the review page or pass `INSTALLLOCATION` to
Windows Installer. Upgrades reuse the registered folder, including older
installations under `%LOCALAPPDATA%\Programs`. Both editions keep the
disc under `local\bles00532\disc`. On first launch, the game imports
[preferences, saves and songs](user-data.md) into the separate account
directory `%LOCALAPPDATA%\The Beatle Band`. The mounted
disc's title ID selects the in-game content directory. The recompiled PPU
reads the two regional instruction operands from the loaded ELF. The
remaining differences are in its writable segment.

Open **Options → Updates** for [signed Windows updates](updates.md).
Maintenance repairs the desktop program. Uninstall removes the
installer-owned disc copy and ELF, preserving settings, saves and
imported songs. To change editions, uninstall and run setup with the
other matching pair.

## Build the package

Use the Windows build environment from the [README](../README.md) with
the .NET SDK, the Windows Installer service and the Georgia Bold font.
Run from the repository root after configuring the optimized build.

~~~powershell
cmake --build build/bles00532/optimized --target dist -j 6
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

For unattended installs, pass absolute paths in the public MSI properties
`DISCIMAGE` and `GAMEELF`. The execute sequence repeats validation even
when the UI is skipped. To override the setup language, pass `SETUPLANG`
with a catalog tag such as `fr-FR`. Earlier Spanish and English packages
share the upgrade code. Upgrades keep the existing disc and ELF.

## Regional verification

Use an isolated user profile for each test. Check both matching pairs
and both cross-region pairs in the media dialog. On a clean installation,
the selected title must also appear in the Quickplay snapshot log.
Confirm a mismatch rolls back without creating a shortcut or leaving
the game registered. After a successful install, verify that uninstall
preserves a user-created file beside the disc directory.

On Windows x64, the BLUS30282 test at 1920×1080 reached the main menu
in Spanish, joined Local Quickplay on guitar and entered Hello Goodbye
on Easy. Pause and resume returned to the playable track. This covers
the opening of one on-disc song. Other songs and imported packs need
separate gameplay tests.
