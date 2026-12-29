# The Beatle Band for Windows

## Install from your copy

Run one x64 MSI from `out`. The suffix selects the installer language.
The game has its own language setting. Allow at least 5 GB of free space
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

The per-user installation lives in
`%LOCALAPPDATA%\Programs\The Beatle Band`. Both editions keep the
existing `local\bles00532` storage layout for compatibility. The mounted
disc's title ID selects the in-game content directory. The recompiled PPU
reads the two regional instruction operands from the loaded ELF. The
remaining differences are in its writable segment.

Maintenance repairs the desktop program. Uninstall removes the
installer-owned disc copy and ELF, preserving settings, saves and
imported songs. To change editions, uninstall and run setup with the
other matching pair.

## Build the packages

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
`build/installer`. The unsigned outputs are
`out\TheBeatleBand-es-ES.msi` and `out\TheBeatleBand-en-US.msi`.

For unattended installs, pass absolute paths in the public MSI properties
`DISCIMAGE` and `GAMEELF`. The execute sequence repeats validation even
when the UI is skipped.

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
