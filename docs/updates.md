# Windows updates

Open **Options → Updates** to see the running version and check for releases.
The first eligible menu triggers a background check when the last successful
check is more than a day old. A notification slides into the upper right
corner of the menu when a newer release is available. Click it to open
the same page. Checking does not download an installer.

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
reported outside the game. A Windows restart, if required, stays under
the user's control.

## Publish a stable release

Use the version in `crates/desktop-updates/Cargo.toml` for the game,
manifest, Git tag and MSI. Increase it for every new release. Keep the
private Ed25519 key outside the repository and back it up securely. The
matching public key is pinned in `config/update-public-key.txt`. Replacing
it without a migration would prevent existing clients from updating.

Build the optimized Windows dist target from the release commit.
The **Windows MSI** Actions workflow builds the installer and helper
without access to a disc, ELF, generated guest sources or signing key.
Create a draft release at the release commit, temporarily attach
`dist/TheBeatleBand.exe` and dispatch the workflow with its numeric
GitHub asset ID and the SHA-256 from `Get-FileHash`. Download the
`windows-msi` artifact into `out` and verify the MSI hash against the
workflow log. Remove the draft's standalone executable before publication.

Prepare a short UTF-8 release note before signing the tested artifact.
For local packaging, run `tools\build_installer.cmd` instead of Actions.

~~~powershell
cargo build --locked --release -p desktop-updates --bin sign-update
$signer = ".\target\release\sign-update.exe"
$key = "$HOME\.config\the-beatle-band-signing\release.key"
& $signer sign $key config/update-public-key.txt release-notes.txt out
& $signer version
~~~

Publish a stable GitHub Release tagged `v<version>` in
`kalexis1994/beatles-band`. Attach exactly the following files from
`out` after verifying the MSI version and testing an upgrade.

- `TheBeatleBand.msi`
- `updates.json`
- `updates.json.sig`

Keep the signed files byte-for-byte unchanged. Any Authenticode signing
must precede manifest signing. The manifest signature authenticates
the package digest and size independently of Windows publisher signing.
The game resolves the latest manifest from GitHub Releases and retrieves
the signature and MSI from the corresponding version tag. Never attach
private keys, user files, a disc image or an ELF.
