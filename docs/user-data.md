# User data

The desktop launcher keeps writable data separate from installed media.
Windows uses `%LOCALAPPDATA%\The Beatle Band`. Linux uses
`$XDG_DATA_HOME/the-beatle-band`, falling back to
`~/.local/share/the-beatle-band`. Native Vulkan and Proton share this
directory through the SteamOS launcher. Test runs can set
`BAND_USER_ROOT` to an absolute directory before launching.

| Directory | Contents |
| --- | --- |
| `Config` | Controls, display, audio, performance and startup settings in separate JSON files |
| `Profiles` | Name and game language in `profile.json` |
| `Saves/dev_hdd0/home/00000001/savedata` | Complete regional PS3 save slots including `TBRB.SAV` and companion files |
| `Saves/trophies` | Trophy records |
| `Saves/dev_hdd0/game` | Per-title game data including generated Quickplay content |
| `Songs` | Imported song ZIPs |
| `Media` | Verified native Linux disc import, shared across application updates |
| `Cache` | Rebuildable shaders, textures, glyphs, logs and diagnostic runs |

Close the game before backing up Config, Profiles, Saves and Songs.
Keep each save folder together. Switching discs selects the corresponding
`BLES00532-AUTOSAVE` or `BLUS30282-AUTOSAVE` folder. Setup language does
not change the player's language.

## First launch after an upgrade

The launcher reads the previous `local/bles00532` directory next to the
installation. It copies the five known settings files when present, song
archives and trophy records. It imports regional save slots from
`play/gamedata` and `vulkan/gamedata`, then checks the old `hdd0` mount.
If both launchers have the same slot, Windows prefers the desktop copy
and Linux prefers the Vulkan copy. Existing destination files take priority.
The launcher keeps the originals in place and builds new graphics caches.

An interrupted copy retries on the next launch. The launcher publishes
whole save directories and never combines two versions of a slot.
The `.legacy-import-v1` marker records completion so deleting an imported
song or resetting settings does not bring them back from the old folder.
A clean installation without legacy data leaves migration available.
