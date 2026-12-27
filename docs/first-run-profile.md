# Local player profile

## First launch

The Windows executable and native SteamOS build use the offline profile at
`local/bles00532/profile.json`, next to the control settings. Set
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

Choose a language with Left and Right. Type a name directly or select Name
with a controller or mouse to open the editor. Backspace or Square erases
the last character. Start or Done accepts the edit. Escape, Circle or Cancel
restores the previous name. Tab and Up or Down move between fields.
Select Continue, press Enter in the name field or press Start outside the
editor to save. The original autosave notice then requires its own confirmation.

The offline name fits the native 16-byte
UTF-8 field. The guest still adds player numbers where appropriate. An
explicit NP identity remains separate from the local fallback.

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
