# The Beatle Band for Windows

## Install from your copy

Starting with v0.2.5, Windows releases include a hybrid game module with recompiled
code and startup tables for both supported editions. Follow
[Install the disc](#install-the-disc) with your own readable disc image.
No ELF, local module cache or build tools are needed for this package.
Windows Installer owns the DLL in the installation's `dist` directory.
Setup and the engine verify its SHA-256 against the digest built into each.
Repair the installation if the DLL is missing or damaged. The packaged
engine never substitutes a previously cached copy.

## Source-only packages

The default developer build and the standalone CI artifact use the local
builder described below. They need a matching readable ELF for a first
build unless the account already has a verified compatible module.

When upgrading from 0.2.0 without a compatible module, setup can reuse
the verified `local\EBOOT.ELF` in the existing installation. Install the
build tools listed below before starting that update. Setup checks the ELF
against the installed disc edition before replacing the old program.

### First local build

1. Install Python 3.10 or newer, LLVM with clang-cl, Visual Studio C++ Build
   Tools with the Windows SDK, CMake and Ninja. Ensure Python and LLVM are
   available to the installing account. The installer includes the translation
   scripts and native adapters. This step needs neither Rust nor a Git checkout.
2. Put your matching readable `BLES00532.ELF` or `BLUS30282.ELF` beside the
   ISO. Setup also recognizes `EBOOT.ELF` in that directory. For an extracted
   disc use the directory containing `PS3_GAME`. The installer checks the
   file against the expected hash before scheduling a build.
3. Select the disc as described below. Keep both files available until setup
   finishes. Leave several GB of additional free space on the user profile
   drive for temporary sources, objects and the module.

When a module is missing, setup runs the local build after disc import.
It prepares the initial memory image, translates PPU functions and SPU
programs, compiles the DLL, and activates it in the account cache. Compilation
can take several minutes. Each build uses a temporary source tree. Its log
remains in `%LOCALAPPDATA%\The Beatle Band\Cache\Build\<title-id>.log`.
The cache for an individual edition lives in
`%LOCALAPPDATA%\The Beatle Band\Modules\v1\<title-id>\`. The engine checks
that edition before looking for the older dual-edition module.

### Install the disc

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
`The Beatles Rock Band.exe`. Transparent padding keeps the full image visible. The
Start menu shortcut uses that executable. Upgrades and repairs reuse the
installed disc and do not require the ISO again.

The package, Start menu entry and installation directory retain the name
**The Beatle Band**. The Windows game runs as `dist\The Beatles Rock Band.exe`.
Modules built for 0.2.0 still import the original executable name. Windows
startup resolves that dependency through a temporary hard link to the
running engine in a private directory beside it. Reusing these modules
requires a writable installation on a file system supporting hard links,
such as NTFS. The engine removes the temporary directory after loading.
New modules link directly to the renamed executable.

New installations default to `C:\Games\The Beatle Band`. Select another
writable local folder on the review page or pass `INSTALLLOCATION` to
Windows Installer. Upgrades reuse the registered folder, including older
installations under `%LOCALAPPDATA%\Programs`. Both editions keep the
disc under `local\bles00532\disc`. On first launch, the game imports
[preferences, saves and songs](user-data.md) into the separate account
directory `%LOCALAPPDATA%\The Beatle Band`. The mounted
disc's title ID selects the in-game content directory. The Rust startup adapter uses the same
title ID to select the compiled tables and calculate regional limits. It
initializes memory before starting PPU workers. The [native Linux module](steamos.md)
uses the same startup tables. Explicit developer ELF launches still use the
PS3Recomp loader.

Open **Options → Updates** for [signed Windows updates](updates.md).
Maintenance repairs the desktop program. Uninstall removes the
installer-owned disc copy. During interactive removal, select any of
these optional groups to erase for the current Windows account.

- Settings and profiles
- Saves, scores and trophies
- Imported copies of extra songs
- Graphics cache and temporary files
- Locally built game modules

All boxes start unchecked. **Keep all** and closing the chooser preserve
every group. **Review selection** lists the checked items and asks for
confirmation. Declining keeps all groups and continues uninstalling the
program. Deletion runs at commit only. Repairs, upgrades, silent removal
and progress-only removal preserve all groups. The cleanup action uses
only the application's named directories below local app data. It never
uses the original disc or song archive paths.

To change editions, uninstall and run setup with the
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
`DISCIMAGE`. For source-only packages, set `MODULESOURCE` to an absolute path to a readable ELF if it
is kept separately. The execute sequence repeats validation even
when the UI is skipped. To override the setup language, pass `SETUPLANG`
with a catalog tag such as `fr-FR`. Earlier Spanish and English packages
share the upgrade code. Upgrades keep the existing disc.

### Package a precompiled hybrid module

Prepare a dual-edition Release build with the hybrid profile enabled,
then pass the exact DLL to the installer build.

~~~powershell
.\tools\build_installer.cmd --hybrid "$PWD\build\game-module\TheBeatleBand.Game.dll"
~~~

This builds a separate engine in `build/bles00532/hybrid-engine`, pins
the module digest in the engine and setup actions, and embeds the DLL
in the MSI. The translation tool kit is omitted. Keep the DLL outside Git.
Test both regions before distribution. A single-region build is unsuitable.

## Test the local builder independently

The same Rust library runs inside the MSI and the diagnostic CLI. Set
`BAND_EMBED_MODULE_KIT` when building the CLI from a checkout with the
pinned SDK. Only the files in `crates/game-module-builder/kit.txt` enter
the kit. The local builder never needs to package an ELF.

~~~powershell
$env:BAND_EMBED_MODULE_KIT = '1'
cargo run --locked --release -p game-module-builder -- "$PWD\local\bles00532\disc" "$PWD\local\EBOOT.ELF" "$PWD\local\test-user"
~~~

## Module optimization

Windows Release builds with clang-cl use a hybrid profile by default,
both in the local setup kit and in developer builds. The profile optimizes
48 generated PPU translation units for size. The remaining units, including
the SPU programs, dispatch table, audio and animation replacements, retain
the usual Release speed settings. The build checks the partition when
the generated source layout changes.

For a speed-only comparison, configure a separate CMake build directory
for `native/game_module` with `-DBAND_HYBRID_MODULE=OFF`. Changing this
setting affects newly built modules. It does not replace a compatible
module already selected by setup.

## Prepare a dual-edition developer module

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
atomically selects it through `active.sha256`. Source-only setup and launch check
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
