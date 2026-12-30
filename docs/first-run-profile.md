# Local player profile

## First launch

The Windows executable and native SteamOS build use the offline profile at
`Profiles/profile.json` in [user storage](user-data.md). Set
`BAND_PROFILE_FILE` to a separate file in an existing directory for testing.
Press Start on the original title screen. After the save search, the blue
autosave dialog presents the profile until a valid profile is saved.
Closing the game without saving leaves setup pending. Rename the profile while
the game is closed to run setup again. PS3 save data stays in place.

On first launch the title supplies its active language. Sysutil uses the
Windows UI language or the Linux message locale, with a first-launch
`PS3_LANG` override for testing. Supported choices are English, Spanish,
French, German and Italian. The saved choice takes precedence on later boots.
The guest builds its locale before the movie. Changing the language therefore
restarts the game once and requests a skip of the movie on that launch.

Choose a language with Left and Right. Save with Continue or Start outside
the editor. Confirm the original autosave notice during first-time setup.

## Skipping the introduction

Press Start or Enter while the startup logos or movie are playing to skip
the remaining media for this launch. The title screen still waits for input.

Enable **Options → Game Settings → Skip Intro** to go straight to the main
menu on subsequent launches with a saved profile. The option defaults to off
and is stored in `Config/game.json`. A direct launch acknowledges the
informational autosave notice. Profile setup, save searches, errors and
decisions about save data remain under the game's control. Required loading
and shader preparation still run.

## Changing a profile

Open Options → Player Settings. The native Instrument Icon option remains
available. Move down to Language and Name, then choose Save Changes. A new
offline name takes effect immediately. A language change restarts the game.
Back outside the editor discards unapplied changes. PS3 save data and explicit
NP identities remain separate from this local preference.

Both screens edit the name in place. Click the field or confirm it to request
the system keyboard. Windows uses the touch input pane. SteamOS uses Steam's
game mode keyboard. A physical keyboard also works directly without opening
an on-screen keyboard. Left and Right move the caret and Backspace deletes
one Unicode character. Names fit the native 16-byte UTF-8 field.

Confirm or press Enter to accept the edit. Escape or Circle restores the
previous value. Enter after direct physical typing also saves the profile.
The game retains its own player numbering.

## Interface study

The local reference gallery compares 25 captures from Windows and SteamOS.
The screenshots contain game artwork and stay outside version control.
The observations cover startup, menus, training, song setup and gameplay.
Story submenus, online flows and unlocks have incomplete coverage.

| Screen family | Observed convention | Use in the profile flow |
| --- | --- | --- |
| Title and main menu | The logo leads. A single prompt or short list sits below it. | Preserve the title and its Start action. |
| Save search and autosave | A scalloped blue floral frame surrounds a short message on a dark stage. The player name sits above the message. | Reuse the original blue shell, transitions and help bar. |
| Calibration and confirmation | A short explanation precedes the choices. Yellow identifies the active action. | Keep validation or restart feedback to a single localized line. |
| Training, Extras and Options | The same hierarchy supports different section colors. Ornament stays at the perimeter. | Keep the center clear and the existing title scale. |
| Player and game settings | Labels align beside values. Arrows surround a choice. The whole focused row changes color. | Use native buttons for language selection and the name editor. |
| Song browsing and trophies | Lists and details use separate regions when the volume of information warrants it. | Keep the full keyboard out of the initial view. |
| Roles and difficulty | Participant columns express simultaneous choices. Some elements are PC extensions. | One local name needs one focus path. |
| Gameplay and pause | A subdued backdrop keeps the focused list readable. Native labels include the player number. | Leave identity presentation and numbering to the guest. |

### Native binding

The validated `splash_screen` supplies the initial language. Input stays
with the game until `save_screen` (class table `0x00abc8b0`) reaches its
interactive autosave acknowledgement (state `0x39`). Save searches and
other dialogs keep their own controls. The panel must own a visible
`username.lbl`, `msg.lbl` and a focused `option1.btn`.

The profile uses independent BandButton instances with the style and parent
of the acknowledgement button. Text metrics and the panel camera determine
pointer targets. The two native captions are hidden for this panel traversal
and restored before returning to the engine. On confirmation the offline
identity is published and the cached username caption is refreshed. The
game continues to own the help bar, save data and player numbering.

Player Settings binds to `options_gameplay_screen`, its `hardcore_icon.btn`,
`gamertag.lbl` and `gameplay_options.lbl`. The profile rows inherit the
button style and parent. Editing keeps the same rows, positions and pointer
targets. The active field follows the projected name column.
