# Windows updates

Open **Options → Updates** to see the running version and check for releases.
The first eligible menu of every session triggers a background check. If the
game is current, it checks again after 15 minutes in a menu or when you next
return to a menu. Failed checks retry after one minute. A notification slides
into the upper right corner when a newer release is available. A menu transition
that interrupts it leaves it pending. Click the notification to open the same
page. Checking does not download an installer or retry an installation.

1. Choose **Update** to download the package. You can leave the page while
   it downloads.
2. Choose **Restart and update** when ready. The helper verifies the package
   again, waits for the game to exit, runs Windows Installer and launches
   the game from the registered folder after a successful installation.
3. If you leave without restarting, the downloaded package stays under
   `Cache\Updates` in [user storage](user-data.md). Return to Updates to
   finish later.

The updater only applies packages from an MSI installation on Windows.
A development build can check releases. A missing, damaged or unsigned
release cannot trigger a restart. A failed installation or relaunch is
reported outside the game. The helper monitors the first five seconds of
startup for an abnormal exit. In user storage, `Cache\Updates\install.log`
records Windows Installer activity and `Cache\Updates\restart.log` captures
diagnostics from the relaunched game. A Windows restart, if required,
stays under the user's control.

An in-app upgrade from 0.2.0 restarts the old executable path. For this
handoff the MSI installs a forwarding copy of the update helper under
the old name. It launches the registered `The Beatles Rock Band.exe`.
Running the new MSI directly skips this compatibility copy.

## Publish a stable release

Use the version in `crates/desktop-updates/Cargo.toml` for the game,
manifest, Git tag and MSI. Increase it for every new release. Keep the
private Ed25519 key outside the repository and back it up securely. The
matching public key is pinned in `config/update-public-key.txt`. Replacing
it without a migration would prevent existing clients from updating.

The `windows-msi` option in `windows-msi.yml` builds the source-only Windows engine, updater
and installer on a hosted runner. It derives the SDK declarations from a
synthetic PPU fixture. Neither a game module nor any disc, ELF, local SDK
add-ons or signing key is required. The engine contains no linked PPU game
translation. The optional local DLSS and FSR SDKs are excluded from CI.

1. Dispatch `windows-msi.yml` with `package=windows-msi` on the reviewed revision.
2. Download the `windows-msi` artifact and compare its SHA-256 with the job log.
3. Test a [first local build](windows-installer.md#first-local-build) and
   an update that reuses its module. An upgrade with neither a module nor
   valid build inputs must fail before replacing the existing installation.

For a hybrid release, use the
[hybrid packaging command](windows-installer.md#package-a-precompiled-hybrid-module)
on the build machine instead of publishing the source-only artifact.
Both the installed engine and setup must pin the exact DLL in the cabinet.
Extract the final MSI, compare all three installed files and setup actions
against the build outputs, and test both discs with empty accounts.
Test an upgrade without a disc image. Never attach standalone DLLs,
translated sources, loose startup tables or the module cache.

Prepare a short UTF-8 release note before signing the tested artifact.
For local packaging, run `tools\build_installer.cmd` instead of Actions.

~~~powershell
cargo build --locked --release -p desktop-updates --bin sign-update
$signer = ".\target\release\sign-update.exe"
$key = "$HOME\.config\the-beatle-band-signing\release.key"
& $signer sign $key config/update-public-key.txt release-notes.txt out
& $signer version
~~~

Prepare a draft release tagged `v<version>` in `kalexis1994/the-beatle-band`.
Use the same commit for the [Linux installer](steamos.md#package-a-release-in-github-actions)
and the Windows build. Verify the MSI version, test an upgrade and compare
the checksums with the uploaded assets. Publish only these files.

- `TheBeatleBand.msi`
- `updates.json`
- `updates.json.sig`
- `TheBeatleBand-x86_64.AppImage`
- `SHA256SUMS` covering both installers

Keep the signed files byte-for-byte unchanged. Any Authenticode signing
must precede manifest signing. The manifest signature authenticates
the package digest and size independently of Windows publisher signing.
The game resolves the latest manifest from GitHub Releases and retrieves
the signature and MSI from the corresponding version tag. Never attach
private keys, user files, a disc image or an ELF.
