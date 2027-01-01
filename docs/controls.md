# PC controls on Windows

The keyboard and mouse share port zero. Gamepads use separate
ports. The cursor is based on the center arrow from the Sullivan
stage, pointing up and left. Its 64-unit SVG has a hotspot at (4, 4).
Windows renders it at 40 px at 96 DPI and scales it for the monitor.
The cursor applies only to the client area of the game window.
On Windows it fades out over 120 ms when gameplay begins or resumes.
Mouse movement leaves it hidden while playing. Opening the pause menu
restores it immediately. Mouse bindings remain active during the song.

| Action | Keyboard | Mouse | Xbox | DualSense |
|---|---|---|---|---|
| Confirm | Enter or Z | Click the option | A | Cross |
| Back | Esc, Backspace or X | Left-click Back | B | Circle |
| Start | Space | Middle button | Menu | Options |
| Navigate | Arrow keys | Pointer over an item | D-pad or left stick | D-pad or left stick |
| Select | Tab | — | View | Create |
| Square and Triangle | A and S | — | X and Y | Square and Triangle |
| L1 and R1 | Q and W | — | LB and RB | L1 and R1 |
| L2 and R2 | 1 and 2 | — | LT and RT | L2 and R2 |

### Image Size

New profiles start with **Image Size** enabled in **Sound and Video**.
Turn it off to restore the original safe margins. Existing profiles keep their
saved choice. This setting is independent of fullscreen mode and resolution.

### Song Manager

Choose **Song Manager** from the main menu to browse installed extras by title.
Select **Add Song** to pick a local PS3 song ZIP. Review the cover, title,
album, year and vocal parts. The meters show the four raw instrument ranks
from the package, with a display scale of 0–500. A dash means a missing or
zero rank. Total time appears only when the descriptor provides a song length.
The instrument badges use the original BLES00532 font on the local disc,
including the two- and three-part vocal symbols. Instrument names and
meters remain visible if the font cannot be validated.
Confirm **Add Song** to save a copy or **Cancel** to discard the preview.

Select a listed song to inspect it. Choose **Remove Song** and confirm to
delete the library copy. The original download stays intact. Back cancels
removal, returns to the list or closes the manager. Navigate with the arrow
keys, D-pad, stick or mouse. Use left and right on a song, the page arrows
or the mouse wheel over the list to browse longer collections.

The importer expects one root-level UTF-8 DTA descriptor for a Beatles
song and its matching song folder. The folder must contain the main MOGG,
MID.EDAT and the PS3 Milo file under `gen`. A missing or unsupported cover
uses a record illustration. Additional voice
MOGGs are accepted. The limits are 128 entries, 128 MiB compressed,
256 MiB expanded, and 128 KiB for the descriptor. Import checks the
archive, metadata, matching paths and file signatures.

Added ZIPs live in `songs/` beside `controls.json`. Their managed filenames
encode the song ID and short name. A match on either prevents a second
import. Finish adding or removing songs and go back to the main menu.
Song Manager prepares the changed library in the background and asks the
game to rescan it once. Wait for **Updating Quickplay** to close before
entering Quickplay. Undoing all changes skips the scan.

Live updates support native packs. If the library requires the standalone
reader or the game cannot complete the scan, choose **Restart Now** or
**Later**. Back also defers the restart.

At startup the port builds a Quickplay catalog under `hdd0/game/BLES00532/USRDIR`. It
combines literal song records into one `songs.dta` per pack and omits
package scripts, including custom commands for stage animations.

- Supported PS3 custom packs use `CCF0001/songs`. The game opens the
  original MID.EDAT at song load, when the title can supply its reader
  context. A US chart ID can work on the European disc.
- Other imports use `band_imports/songs`. If the standalone reader cannot
  open a chart at startup, the ZIP remains in Song Manager outside Quickplay.
  Song details show the chart and game IDs when available for diagnostics.

The port only replaces its own generated folders. An existing unmanaged
`CCF0001` prevents publication there. Keep your ZIPs in Song Manager and
avoid editing generated files. An entry in Quickplay confirms catalog
discovery. The game still checks the chart and loads the audio and venue
when starting the song.

### Navigation

Hold the left stick to scroll. A diagonal tilt selects one direction at a
time. The D-pad takes priority. This navigation mapping is disabled while
playing or assigning gamepad buttons.

## Performance panel

Open **Graphics and Display** in Options, check **Show Performance** and
save the changes. On Windows the setting is under **Display**. The first
launch starts with the panel hidden. Enabling it opens the compact view.
On Windows **F9** cycles through compact, full and hidden. The checkbox
stays checked for either visible mode. A key assignment in the active
context or a binding capture takes priority over the shortcut.
Native Vulkan supports the compact view.

Use the left and right triangles to change the FPS limit. The same
controls select a language during profile setup, change MIDI routing
and move a joined player between instruments. A ready player cannot
move until they cancel readiness. The instrument picker only displays
directions available to that player.

- Compact shows FPS, mean frame time, 1% low and the longest interval.
  The graph covers the last 120 successful presentations. Its dashed line
  marks 16.67 ms (60 FPS). Orange dots mark intervals of 25 ms or longer.
- Full on Windows adds time spent waiting for GPU fences, executed draw groups, game
  and system CPU load, process RAM, local video memory usage, pipeline count,
  vertical sync, resolution and output range. GPU wait measures CPU blocking
  time. It cannot tell you the percentage of GPU capacity in use.

FPS and average counters use up to 60 intervals. The 1% low is 1000 divided
by the 99th percentile interval in milliseconds over the graph history.
These are presentation statistics. The game can update a scene less often
than it presents a frame. The panel never generates intermediate frames.

The panel remembers its mode in `performance.json` beside `display.json`.
With the game closed, set `corner` to `top_left`, `top_right`, `bottom_left`
or `bottom_right`. The default is `top_left`. Set `scale_percent` from 75 to
200 (default 100) and `opacity_percent` from 40 to 100 (default 86).

## Control Settings

Open Options, then select Control Settings below Calibrate System. Use
the pointer, arrow keys or D-pad. Enter, A and Cross confirm. Esc, B and
Circle go back one level. The Back and Select footer actions also accept clicks.

- The device tabs are Keyboard and Mouse, Gamepad and MIDI. Click a
  tab, use Left and Right on the tab row, or press Q/W or the shoulder
  buttons from any row. Down moves into the list.
- Keyboard and Mouse has one scrollable list with guitar and bass actions
  followed by drum actions. Use Up and Down, or scroll with the wheel
  over the list. Drag the gold thumb to move directly through the list.
  Clicking the track moves the thumb to that position. These gestures also
  work in the Gamepad and MIDI binding grids. The tabs and footer do not
  consume wheel events.
  Select a Primary or Alternate icon with a click or Left/Right and
  Confirm. The cell shows three dots while it waits for input. Pointer
  movement leaves the selected cell in place during capture.
  Press a letter, number, F1–F12, arrow, Tab, Enter, Shift,
  Space or a left, middle or right mouse button. Esc cancels capture.
  Assigning a key already in use swaps the two cells within that
  instrument. Both columns are active during play. Menu controls stay
  unchanged. Right Shift and US slash remain extra strum shortcuts
  unless reassigned.
- Gamepad opens the detected controller's bindings directly. With several
  controllers, click a subtab or move Down from Gamepad and use Left and
  Right to switch controllers. Hover previews focus without switching.
  Unplugging the edited controller cancels capture and selects the first
  remaining controller. With none connected, the tab shows a connection hint.
- Choose a guitar and bass or drum action and confirm the cell. Press one button on the
  selected controller. The editor ignores other controllers during capture.
  Esc or the selected gamepad's Menu (Xbox) or Options (PlayStation)
  button cancels. That button stays available to pause during gameplay.
  Face buttons, D-pad directions, stick clicks, shoulder buttons,
  digital triggers and View or Create are assignable. Reusing a button
  swaps actions within that instrument. Menu and role selection keep the
  standard controls. Reset This Gamepad resets only its gameplay buttons.
- Xbox and PlayStation glyphs follow the detected controller. Legacy icon
  choices in the settings file are ignored. Button profiles use vendor, product, controller family and
  the serial number reported by SDL when available. Identical controllers
  with missing or repeated serial numbers use connection order. XInput
  fallback uses the port.
- MIDI opens the only input automatically. If Windows lists several inputs,
  select the one to edit. Physical and virtual ports have separate profiles.
  Choose an instrument for All Channels, or choose Per Channel to route
  channels 1–16 separately to Off, Guitar, Bass or Drums. Left and Right
  change values. The two modes retain their own routing. Instruments start
  off. Enable an instrument and map controls to use the device as a player.
- Open **Map Controls**. Scroll with the wheel or Up and Down. Choose Primary
  or Alternate with Left and Right, then confirm, or click the cell. Play
  a note, press a pedal, turn a knob or move a fader or wheel. The badge
  shows the note, Pitch Bend, Modulation or CC number. Use Esc, Back or
  the gamepad Menu button to cancel.
  Learn the same input again in the same cell to clear it. Learning an input
  already used in the same section swaps those cells. Both columns work
  during play. **Back to Channels** returns to routing. Reset This Input
  restores the default bindings and clears routing for this input.
- General covers Start/Pause, Select, Confirm, Back and directions.
  Guitar and Bass share nine actions, including Whammy. Drums has a red pad,
  three toms, kick and separate yellow, blue and green cymbals.
  Enabled channels use the device's bindings for their instrument.
  General actions work on all channels. In a song the matching instrument
  bank takes precedence. Start and Select remain available on unassigned
  controls. A kick or orange fret used for menu navigation never pauses the
  song. To pause from MIDI, bind Start to a separate control.
- To set up an electronic kit, choose **Drums** for the kit's channel.
  Learn the toms and cymbals separately, even when they share a color.
  Use Alternate for a second trigger such as a different hi-hat opening.
  Previous profiles keep all five assignments. The three new cymbal rows
  start empty. If a cymbal already uses a pad row, move it by learning
  that note in the empty cymbal row.
- In Windows Local Quickplay, mapping separate MIDI notes to both the tom
  and cymbal of a color enables Pro Drums for that color on marked disc
  songs. Hit the cymbal for a round disc with a raised center and the
  tom for a rectangular note of the same color. The wrong surface cannot
  earn credit. A correct strike within the native timing window still can.
- A color with an empty row or a CC or axis binding keeps classic scoring.
  The five unmarked disc charts and imported songs also use classic scoring.
  Kick and red pad work as before. MIDI notes allow repeated hits without a
  note-off. Separate colors can land together. Consecutive accepted hits
  on one color require a release between game reports.
- Each configured Windows MIDI input can join Local Quickplay separately.
  The first enabled channel chooses the initial role. Select any role routed
  to that device. All channels on one input belong to one player.
- MIDI, guitar and drum controls double as menu shortcuts. Green confirms,
  red goes back, yellow moves up and blue moves down. In the role selector
  yellow and blue move left and right. The strum bar also navigates.
  Kick or orange acts as Start in menus. Explicit General bindings take
  precedence for each MIDI trigger. Both instrument binding columns work.
- With just four MIDI pads and no Start binding, hit green at the title.
  In the selector, hit green to join and again to mark yourself ready.
  Once everyone is ready, the leader can hit green again to continue.
  With Start available, use Start to continue.
- The selector shows the MIDI input number from settings. Shared prompts
  follow the leader. Learned General controls display their note, CC or wheel
  badge. Instrument shortcuts display the pad or fret color. A dash marks
  an unavailable command. On a joined gamepad, the active role's green and
  red assignments control Confirm and Back. The icons follow the physical
  Xbox or PlayStation buttons. The D-pad, Start and Select keep their menu
  functions.
- Keyboard and mouse retain port zero. MIDI inputs and gamepads share three
  more ports. Already connected devices keep their ports. When all ports
  are occupied, disconnect a device to make room for another.
- Choose **Strum Up** or **Strum Down** and move Pitch Bend toward the
  desired end or sweep an absolute CC (0–119) a few steps. The arrow on
  the badge indicates the learned direction. The two directions can have
  separate bindings. A single sweep produces one stroke. Reverse the
  control or return Pitch Bend to center to prepare another stroke.
- Choose **Whammy** and move the desired control. CC values use their
  full range. Pitch Bend uses distance from center. A note works as an
  on/off switch. The strongest active binding wins. Assigning a whole
  axis replaces its directional bindings in the same bank and vice versa.
  By default Pitch Bend strums and Modulation (CC1) controls Whammy.
  Existing digital CC1 bindings are preserved when loading older profiles.
  Relative encoders that send increments instead of positions are unsupported.
- Windows checks for changes once per second. The editor listens only to
  the selected input. Outside the editor the port opens configured inputs
  with bindings. A busy input or a driver without an accessible interface
  may be listed as unavailable. Close other applications using the input
  and wait for the next check. Reconnection uses the device interface ID.
  Note Off or zero velocity releases a note. Digital CC switches engage at
  64 and release below 64. For continuous controls, move several steps so
  the editor can detect the direction and ignore small fluctuations.
- Restore Defaults resets all desktop and gamepad bindings,
  including disconnected controllers. Changes save automatically
  to `local/bles00532/controls.json` outside PS3 saved games. The file
  contains Windows virtual key codes, gamepad button masks and local device
  identifiers. Keep it private.

The Options popup shares its panel with other menus. The adapter checks
the active screen, owner and five button names and localization tokens.
It constructs independent BandButtons for the extra rows and settings
pages and releases them on exit. The original seven buttons keep their
names, navigation links, visibility and actions.

Focus changes, confirmations and back actions use the game's menu sound
sequences and follow its Sound Effects level. Moving within the same
control leaves the focus sound idle. The role selector also uses these
sequences for local actions that the native game does not receive.

## Audio devices

Open **Options → Audio Devices**. Use the arrows or Left and Right to
change a device. Confirm a selector to edit its value and use Back to undo
that edit. **Save Changes** applies the page. Back leaves unsaved changes
behind.

- **Audio Output** routes this game's mix through the system default or
  a specific WASAPI endpoint on Windows or SDL2 playback device on SteamOS.
  Changing the route reopens playback and can cause a brief gap. If the
  requested output cannot open, the mixer tries the system default.
- **Preferred Mic** chooses the first free device offered by **Add
  Microphone**. Automatic uses the first available input. A missing or
  already assigned preference falls back to a free input. Existing singers
  keep their devices. Opening this page does not start capture.
- **Test Microphone** starts the input meter. Speak at singing volume,
  then adjust **Mic Volume** with Left and Right or click its arrows.
  The white segment marks the peak. Red segments indicate clipping.
  The test plays nothing back and does not register a singer. It stops
  when you select **Stop Test**, change physical inputs, unplug the
  microphone, save changes or leave the page.
- **Mic Volume** adjusts each device separately from 0% to 200% in steps
  of 5%. The default is 100%. The meter previews the change immediately.
  Save changes to use the same level during songs. System levels stay
  unchanged. Testing and volume controls require an available input.
- **Hear My Voice** is off by default. It controls the game's delayed vocal
  monitor independently of capture, pitch detection and backing vocals.
  Turn it on to restore the original in-game mix. Headset sidetone and
  operating system monitoring are separate.

The launcher stores these local preferences in `audio.json` alongside
`controls.json`. The file contains device identifiers. Keep it private.

## Local Quickplay

1. Enter local Quickplay. Each device starts inactive. Press A or Menu on Xbox,
   Cross or Options on DualSense, or F1 or Enter on the keyboard. Only active
   players have markers. A gamepad can play alone with the keyboard
   connected. Clicking **Add microphone** in an empty lobby explicitly
   joins the desktop as the vocal player.
2. Move your device between bass, drums, vocals and guitar with Left or
   Right. Navigation stops at the first and last columns. Click a column
   or an arrow on the keyboard marker to move the desktop player. Arrows
   disappear while the selection is locked.
3. Press F1, Enter, A or Cross, or click your selected column, to mark Ready.
   Players can browse the same role. Only the first confirmation reserves
   it. If the role is taken, choose a free one. Vocals require a connected
   microphone. Singing alone is supported.
4. Esc, B or Circle cancels Ready. Press again to leave the lineup. With no
   participants, Back leaves the screen.
   Idle devices cannot play fret animations or toggle No Fail. Once joined,
   use Tab, View or Create to toggle No Fail. The selector consumes
   unassigned buttons and stick movement until you leave this screen.
5. Once everyone is ready and admitted, the first participant presses
   Space, Menu or Options to continue. A desktop leader can click Continue.
   Choose a song. The adapter submits the reserved string parts using
   the original buttons. Each player's difficulty panel stays in their
   instrument column. In the keyboard and mouse column, hover over a
   difficulty to highlight it. Press and release the left mouse button
   on that option to confirm. Each controller keeps its own selection.

The selector follows the game language chosen in the
[local player profile](first-run-profile.md). The footer shows the controls of the
participating devices together. Shared commands follow the leader.
Each instrument lights up when its player is ready and admitted.

### Gamepad detection

The port reads each controller's type, buttons and vibration through one
SDL3 gamepad handle. Xbox and DualSense players can join together. The
selector displays one prompt per participating family for shared actions
such as Confirm. Continue belongs to the leader. Check the `[gamepads]`
entries in the log for the assigned ports and detected families.

A virtual Xbox controller presented by a remapper may conceal the original
hardware. For that port, set `$env:BAND_PAD_ICON_1='dualsense'` before
launch for a diagnostic override.
The same setting exists for ports 2 and 3. Values `xbox` and
`dualsense` override both the icon and the prompts. Remove the variable
and restart to restore detection. The `midi` option only changes the icon.

The MIDI mark uses [this vector reference](https://commons.wikimedia.org/wiki/File:MIDI_LOGO.svg).

## Microphones in local Quickplay

Move to **Vocals** and confirm. Focus moves to the microphone controls and
the player marker disappears until you return to an instrument.
Confirming selects the first
available microphone if none is assigned. Once the game accepts the vocal
player, press Space, Menu or Options to continue. A configured MIDI input
can also lead a vocals-only session. Move to Vocals with the instrument
shortcuts, confirm the microphone and wait for the ready indication.
Use MIDI Start, or hit green again if Start is unassigned. The MIDI input
operates the menus and the microphone provides the voice. This does not
require a second player or a MIDI channel assigned to singing.
Choose the vocal part and difficulty in the song setup.

**Add microphone** also joins the vocal seat when used alone with no
confirmed instrument. Up to three input devices share that seat.
The button is available only when a row and an unused input are available.
Each row owns one device. Its original singer symbol and input meter follow
the microphone registered with the game. Stereo inputs count once.
Arrows cycle through unused devices without taking
another singer's input. Click the cross to remove a row.

On a joined keyboard or gamepad, press Up or Down to reach microphone
controls, even after confirming an instrument. Navigate between the device,
its remove button and Add with Up and Down. Use Left or Right on a device
to switch it, Confirm to activate the focused control and Back to leave
editing. Editing the microphone list on a confirmed instrument preserves
that instrument. In a band, use a separate controller for the vocal seat.

A disconnected input stays in its row until removed, replaced or
reconnected. Confirm again if the primary microphone disconnects.
Removing the last microphone cancels vocal readiness. Capture continues
outside the selector only for a confirmed vocal player. The game receives
mono 48 kHz audio for each selected input. The port keeps up to 100 ms
of samples per input in memory and does not save recordings.

### Checking microphone inputs

The local lobby tracks audio inputs separately from controllers. Connecting
a microphone does not add a player or claim the keyboard. The background
worker checks WASAPI on Windows and the PulseAudio server provided by
PipeWire on SteamOS every 750 ms. Output monitors are excluded on SteamOS.

To inspect devices for ten seconds, run the first command from the checkout.
The second command explicitly opens all available inputs for ten seconds,
including inputs connected during the test. It prints the meter fill, RMS
and peak per channel without saving audio or sending it to the speakers.

~~~sh
cargo run --locked -p microphone-input --example microphones
cargo run --locked -p microphone-input --example microphones -- --levels
~~~

The meter spans -60 dBFS to full scale. A zero fill can mean a quiet input.
`waiting` means that no recent samples were received. Check microphone
permissions if a capture error appears. A failed stream retries after three
seconds without closing other inputs.

In the game, discovery alone does not open capture streams. The selector
requests preview only for assigned endpoints.

## Playing guitar or bass

The desktop starts with a virtual five-fret guitar. A first-run tutorial
still illustrates the console guitar.

| Action during a song | Primary | Alternative |
|---|---|---|
| Green, red, yellow, blue, orange | F1, F2, F3, F4, F5 | V, C, X, Z, Left Shift |
| Strum up | Up arrow | Right click or Right Shift |
| Strum down | Down arrow | Left click or / on a US keyboard |
| Beatlemania | Tab | Middle click |
| Pause | Esc | Space |

Hold the fret keys together for chords. A fret press alone does not strum.
The alternative fret order follows the keyboard presets in Guitar Hero III
and World Tour for PC. The function row is this port's default. The game
keeps its usual lane order and left-handed setting. Pausing restores the
menu bindings. Re-press held frets after resuming.

The original World Tour PC profile also accepts Enter for green. This port
uses Enter for menu confirmation and leaves it unassigned in songs by default. Both strum directions work with
either the arrow keys or the mouse. The mouse layout follows the one
[described by Aspyr](https://www.shacknews.com/article/49081/guitar-hero-iii-pc-interview).

### USB guitars on Windows (experimental)

Connect a compatible receiver and press Start to join. Choose guitar or bass.
Green confirms, red goes back and orange acts as Start in menus. Yellow and
blue move through options. The strum bar also moves through options or
changes roles. Each player has a device icon and matching control prompts.

| Instrument | Five-color controls |
| --- | --- |
| Rock Band | Use either fret bank. The lower bank also sets the solo flag. Tilt the neck to send the tilt button. The five-position effect switch uses the guest pickup axis. |
| Guitar Hero | Use the five frets and strum bar. Tilt uses the neck accelerometer. The pedal sends Beatlemania. A recognized touch strip adds held colors during gameplay. |
| Guitar Hero Live | Three strings, two rows. Upper picks point up (black), lower picks point down (white). White 1–3 play the first three chart slots. Black 1–2 play the last two. Black 3 is inactive on five-fret songs. |
| Mustang Pro and Squier Pro | The receiver's five color flags take priority. When none are active, frets 1–5 on any string map to green through orange. Pick a string to strum. |

Touch, tilt, pickup changes and the pedal stay out of menu navigation.
Touch still requires a strum where the chart calls for one. GH5 accepts
any combination. World Tour accepts one segment or two adjacent segments.
Release the strip once after connecting. The shared PS3 receiver ID alone
cannot distinguish every model. Touch is enabled for GH5 revision 0005 and
the dedicated World Tour PC receiver. Other revisions keep normal frets.

**Options → Game Settings → Guitar Effects** enables the game's native
guitar and bass processor for the next local Quickplay session. It is off
by default. The setting is saved next to Skip Intro in `Config/game.json`.
On Windows, each supported Rock Band receiver can select four presets or
bypass with its own five-position switch. The fifth position bypasses the
preset. The game still controls when gain and reverb engage. Controllers
without a pickup switch keep the native default position.

The processor state has been tested with an emulated receiver. Physical
switch calibration and the audible differences between presets still need
verification.

On Live, a rounded black-and-white **barre** means hold both buttons on
that string and strum once. For the first virtual receiver the pairs are
**1 + Q** and **2 + W**. Keep holding the indicated buttons for the full
length of a sustain. Its two strands dim on early release. Gold rims mark
Beatlemania phrases. The three strings light up when you activate it.

These presets play the existing five-color parts. Open strings add no color.
Pro picking currently requires a change in reported velocity, so identical
successive readings on one string can miss a strum. Physical verification
is pending. See the [receiver list and test plan](instrument-roadmap.md#first-implementation).

### Generic five-fret guitars on Windows

Open **Options → Control Settings → Guitar**. This experimental page lists
SDL joysticks and gamepads because some generic receivers identify as ordinary
controllers. Pick your guitar by its device name. Known guitar receivers with
built-in layouts usually won't appear. For an adapter that sends keystrokes,
use **Keyboard and Mouse**.

1. Leave the strum and whammy bars at rest. Choose **Map Controls**.
2. Press and release the indicated fret, one at a time, from green to orange.
   Strum up and down with the same bar. The editor accepts two buttons, a
   directional pad or a centered axis.
3. Assign Start and Select, then move the whammy bar all the way and release
   it to calibrate both ends. Use **Skip** for any of these optional controls.
   Use the mouse or keyboard for navigation while the guitar is listening.
4. Review the assignments. Choose **Save Changes** to apply them immediately,
   or **Start Over** to retry. Escape or disconnection during capture discards
   the draft and leaves the saved layout intact.

The layout applies to all devices with the same SDL GUID. Identical units
still join as separate players. To restore normal detection, select the
device, choose **Remove Mapping** and confirm. Keep a keyboard or another
controller available if the guitar has no dedicated menu buttons.

#### Manual configuration and diagnostics

1. Connect the guitar. From the source repository, run
   `cargo run -p input-bridge --example guitar_probe` to list device numbers
   and GUIDs. Run it again with `-- 0` appended to inspect device 0, or
   substitute the number next to your guitar. Press Ctrl+C to finish.
2. Press each fret separately in green, red, yellow, blue, orange order.
   Record the button numbers, then check which buttons, hat or axis change
   when you strum. Axis and hat positions in the output start at zero.
3. Create `%LOCALAPPDATA%\The Beatle Band\Config\guitars.json` beside
   `controls.json`. Replace the sample GUID and controls with your readings
   and restart the game.

~~~json
[
  {
    "guid": "03000000abcd00001234000000000000",
    "mapping": {
      "frets": [4, 0, 2, 1, 3],
      "strum": { "hat": 0 },
      "start": 5,
      "select": 6,
      "whammy": { "axis": 0, "rest": 0, "full": 32767 }
    }
  }
]
~~~

For two strum switches use `"strum": {"up": 7, "down": 8}`. For a centered
axis use `"strum": {"axis": 1, "up_threshold": -16000, "down_threshold": 16000}`.
Swap the signs for an inverted strum bar. Thresholds must have opposite signs.
Start, Select (Beatlemania) and whammy are optional. Measure whammy at rest
and fully pressed, even if pressing it decreases the reading.

Each GUID can have one layout. Manual edits take effect after restarting.
Duplicate button assignments and missing controls invalidate a layout.
Malformed JSON or duplicate GUIDs disable the entire file for that session.

### Testing with virtual guitars on Windows

Use PowerShell 7.4 or newer from the repository root after building the game.
This example starts one Live controller and one Mustang. To test one guitar
alone, use a single name. Valid names are `rock-band`, `les-paul` (standard
Guitar Hero controls), `world-tour`, `gh5` (also `guitar-hero`), `live`,
`mustang` and `squier`. The same model can appear twice.

~~~powershell
Start-Process -FilePath '.\dist\The Beatles Rock Band.exe' -Environment @{ BAND_VIRTUAL_GUITARS = 'live,mustang' }
~~~

The setting applies to that launch only. Each virtual receiver occupies one
controller port. The desktop stays on port zero. Real controllers and MIDI
inputs use the remaining ports. An invalid list disables emulation and logs
the reason. Launch normally to recover all keyboard bindings.

| Control | First receiver | Second receiver |
| --- | --- | --- |
| Start or join | Space | P |
| Select or Beatlemania | Tab | O |
| Five colors, green through orange | 1 2 3 4 5 | Z X C V B |
| Live upper row (third key inactive) | 1 2 3 | A S D |
| Live lower row | Q W E | Z X C |
| Up and down or strum bar | Up, Down | I, K |
| Left and right | Left, Right | J, L |
| Full whammy on five-fret and Live models | R | N |
| Half whammy on five-fret models | 8 | 0 |
| Rock Band solo modifier | T | M |
| Rock Band solo bank or GH5 and World Tour touch strip | Q W E Y U | A S D F G |
| Rock Band or Guitar Hero neck tilt | 6 | H |
| Rock Band next pickup position or Guitar Hero pedal | 7 | 9 |
| Pro string picks, strings 1–6 | Q W E R T Y | A S D F G H |

Join each guitar with Start, move to a role and press its green fret to
confirm. For the example above, green is **Q** for Live and **Z** for Mustang.
The leader presses Start once everyone is ready. Prompts show the simulated
instrument. Text entry and binding capture retain keyboard priority.

For example, launch with `BAND_VIRTUAL_GUITARS = 'rock-band,gh5'`.
Hold **Q** to play solo green on the first receiver and **A + G** to hold
green and orange on the second. Press **7** once per pickup position.
Holding the key does not repeat. Release the full whammy key while holding
half whammy to return to the middle of the range. On World Tour, unsupported
touch combinations leave the strip neutral. The regular frets remain active.

On Pro models the color keys hold fret N on string N for positions 1–5.
Use the six pick keys to exercise string input. String six remains open.
The emulator alternates two pick velocities so repeated strikes register.
Switching away from the game releases all held virtual controls. Keyboard
rollover can limit the number of simultaneous keys.

## Playing drums

F1 through F5 play red, yellow, blue, green and the kick pedal. The
alternate bindings are A, S, D, F and Space in the same order. Esc pauses.
These are initial bindings pending in-song calibration and scoring tests.

### USB drum receivers on Windows

Connect a supported kit or its matching USB receiver and pair the wireless
kit normally. In Local Quickplay, press **Start** on the kit to join as
**Drums**. A connected kit has its own player port and drum icon. The
keyboard remains available for another player. No guitar profile or
virtual drum setting is required.

| Family | Experimental USB support |
| --- | --- |
| Rock Band for PS3 | `12BA:0210` |
| Rock Band for Wii | `1BAD:0005` and `1BAD:3110` |
| Guitar Hero for PS3 | `12BA:0120` including World Tour and Warriors of Rock |

Rock Band starts with four pads and kick. Strike each attached cymbal
once to enable its separate chart markers on supported songs. The game
remembers each detected cymbal until the USB receiver disconnects.
Drum hits also control menus. Reconnect the receiver after removing
optional cymbals or if another program prevented the game from opening it.

On Guitar Hero, play green toms on the green pad and green cymbal notes
on the orange crash. Both work for an unmarked green lane. Yellow and
blue each use one surface. Wii Remote extensions are outside this USB
HID path. Hardware validation is pending.

### Xbox 360 drums on Windows

Connect a wired kit or pair a wireless kit with an Xbox 360 receiver for
Windows. Press **Start** on the kit in Local Quickplay. Each kit occupies
one available player port, even if Windows also offers gamepad controls.
The game detects the following layouts automatically through XInput.

| Kit | Gameplay |
| --- | --- |
| Rock Band 1 | Four pads and one kick pedal |
| Rock Band 2 and 3 | Four pads, two kick inputs and optional Pro cymbals. Strike each cymbal once to identify it. |
| Guitar Hero | Five surfaces with orange crash and green tom sharing the green lane. Both pedal inputs share one kick signal. |

Windows must report a drum kit. If a remapping tool presents a regular
controller instead, use the original device directly. The game leaves
ordinary Xbox gamepads on their existing profiles. These layouts have
been tested with simulated XInput packets. Physical verification is pending.

### Virtual Rock Band drums on Windows

Use PowerShell 7.4 or newer from the project root after building the game.
The setting applies only to the launched process.

~~~powershell
Start-Process -FilePath '.\dist\The Beatles Rock Band.exe' -Environment @{ BAND_VIRTUAL_DRUMS = 'pro' }
~~~

Join on the keyboard and choose **Drums** in Local Quickplay. The receiver
uses the desktop player during drum gameplay. Menus and other players keep
their usual inputs. Use the following keys to exercise the receiver.

| Profile | Pads (red, yellow, blue, green) | Kick | Second pedal | Cymbals (yellow, blue, green) |
| --- | --- | --- | --- | --- |
| `rb1` | A S D F | Space | — | — |
| `rb2` | A S D F | Space | B | — |
| `pro` | A S D F | Space | B | W E R |

Tap once per hit. Holding a key does not repeat it. On marked songs,
`pro` distinguishes cymbals from pads of the same color. Both pedals
play the same kick lane. A normal launch restores the usual key layout.
This mode does not install a virtual device or connect a physical receiver.

### Virtual Guitar Hero drums on Windows

Use the same desktop player as for Rock Band. In PowerShell 7.4 or newer,
run this command from the project root and select **Drums** in Local Quickplay.

~~~powershell
Start-Process -FilePath '.\dist\The Beatles Rock Band.exe' -Environment @{ BAND_VIRTUAL_DRUMS = 'world-tour' }
~~~

Use `world-tour` or `warriors-of-rock` for the PS3 receiver layouts.
`gh5` and `band-hero` select the same generation as Warriors of Rock.
Use `gh-xbox360` for Xbox 360 input reports.

| Physical control | Key | Rock Band target |
| --- | --- | --- |
| Red snare | A | Red |
| Yellow cymbal | W | All yellow notes |
| Blue tom | D | All blue notes |
| Orange cymbal | R | Green cymbal and activation crash |
| Green tom | F | Green rectangular note |
| Kick pedal | Space | Kick |
| Hi-hat pedal | B | Same kick input |

The five surfaces use the existing four lanes. When the song has drum
markers, play green cymbal notes with the orange cymbal and green pad
notes with the green tom. Without a surface requirement, either triggers
green. Striking both together produces a single green hit. The two pedals
also share a single lane. Press Esc to pause.

## Device profiles

Switching glyphs preserves membership. Windows supports four ports total.
Ports 1 through 3 keep their current gamepads as long as they remain
connected. Unplugging one leaves the other ports in place. A new controller
takes a free port. Assignments do not persist across application restarts.

The desktop and standard gamepads default to the guitar profile.
The original session still controls admission. The drum selection changes
the virtual device profile before admission. A quick confirmation is held
until the game has updated the available seats. You can cancel with Back.
After choosing a song, the drummer goes directly to difficulty selection.
Set `$env:BAND_INSTRUMENT='gamepad'` before launching to use the standard
controller profile for vocals on the desktop port only.
The profile is read once at startup. Desktop whammy control is not implemented yet.

## Pointer and focus

Hovering over a supported button gives it a steady yellow highlight.
Dialog text uses its parent component's scale throughout hover, even if
the pointer arrives during a focus pulse. Refreshing a footer action
only cancels gestures on that action. Other rows keep their hover state.
Keyboard and controller navigation retain the original focus animation.
Press and release the left button on the same item to click it. The
caption and icon of each footer action share one hit area. Esc and the
Back prompt go back. Right-click is unbound in menus. Press the middle button or
Space to skip the intro or advance past the title. Alt+F4 closes the game.

### Volume sliders

In Audio Settings, click a track to set Music, Crowd, Sound Effects or
Voice Chat volume. Drag the handle to preview changes. The original channel
keeps the mouse until release, even across another row. Moving beyond an
endpoint selects the minimum or maximum. Release to confirm. Esc during
the edit uses the game's Cancel action.

The adapter projects the handle's translation keys through the slider
transform and the panel camera. It reads the current step and step count
from UISlider. Each poll maps the latest pointer position to the nearest
native setting. A changed value goes straight to UISlider::SetCurrent,
followed by one component_scroll message to BandUI in the same poll.
The next snapshot must confirm the new value before another update or
commit. A second track click can wait for the first edit to finish.
A change of screen, loss of mouse capture or keyboard navigation stops
pending mouse actions. If the editor stays open, Enter confirms
and Esc cancels.

### Event handling

On Windows with BLES00532, the BandUI adapter captures the active panel on
each valid primary controller poll. It projects line metrics through the
component transform and the panel or UI camera. Projection uses the active
viewport when available and falls back to the original 95% safe area at 16:9.

Rust resolves hover, focus, press and cancellation against that snapshot.
The polling PPU thread dispatches actions after releasing the input lock.
A focus change must be confirmed in a stable snapshot before the component
can be activated for the local player. Rejected requests and panel changes
cancel pending clicks. After navigating back, the newly active panel can
receive pointer events as soon as its transition ends. The game retains scripts, transitions and drawing.
The renderer stabilizes highlight size and color. Hit testing runs independently
of draw calls.

- Visible, enabled single-line buttons in the active directory support direct
  focus in rows, columns and grids regardless of D-pad navigation order.
- When the active panel has no focusable component, the visible Back action
  still works if the footer belongs to that screen.
- Pointer movement and wheel steps over a scrollable BandList use its
  scroll event. In Quickplay, use the wheel over the song list or its
  scrollbar. Each notch scrolls the window by up to three rows. The song
  stays selected while it remains visible. At either
  end, scrolling farther leaves the selection alone. The thumb lights up
  under the pointer and stays highlighted while dragging. Drag the thumb or
  click its track to jump through the catalog.
  Releasing outside the scrollbar ends the drag. On other lists the wheel
  acts within the bounds of the visible rows.
  This updates dependent panels, including the details column in Trophies.
  Rows without a visible Confirm action only change the selection.
  A completed click on an actionable list row sends one Cross input after
  focus verification, so screen scripts can reject stale actions. Buttons
  normally use direct component activation. The pause overlay uses Cross
  for the player who paused and shares the underlying song's help bar.
  The Back prompt sends Circle.
- Each label maps to a logical index. The extra animation slot is excluded.
  During recentering, the list exposes no hit targets. Only a completed
  click on the requested item can survive a window change. Activation
  requires the same screen, directory, player, list, provider and item
  count. A second press or 300 ms without a stable snapshot cancels it.
- Supported lists have stable windows of up to 64 slots and labels of up
  to eight lines. Keyboard and controller navigation remain available during
  scrolling and for circular, padded or unknown layouts. Wheel input
  outside a scrollable viewport leaves the selection unchanged.

To test at 1920×1080, move between Story, Training and Options. Click Options,
move between entries and click Back in the footer. Repeat with Extras.
In Sound and Video, sweep quickly between the toggles and the two adjustment
buttons, then hold the pointer still. Check that the rows keep their size
as the footer changes. Use an arrow key to restore the native pulse and
move the pointer again to stop it.
Check the Back caption and icon separately and verify Esc. In Trophies,
scroll in both directions and move the pointer over a visible title.
Check that selecting the second trophy populates the details column.
Return from Local Story with Esc and verify that the main menu accepts
mouse clicks again.

In Audio Settings at 1920×1080, click the middle of Crowd, then drag Music
from maximum to minimum and back over the other channels. Check that a
single click near the opposite endpoint jumps directly to that value. Release halfway
and verify that only Music changed during the drag. Try clicking two tracks
in quick succession. Open an editor with Enter and check that Esc restores
its previous value.

### Grid validation

The 1920×1080 integration check used a temporary two-by-two arrangement of
the first four Options buttons in the running game. The original components,
camera, drawing, focus callbacks and submenu actions were retained. The test
covered horizontal and diagonal movement, all four submenu destinations
and the gap between buttons. A second layout in Extras covered a disabled
cell. These layouts are confined to the test session. The release executable
retains the original arrangements. The Rust tests reproduce grid geometry,
direct dispatch and cancellation without needing a game copy.

## Integrated prompts

The game controls prompt visibility, text, position, size, color and transitions.
Pressing a button, stepping the wheel or hovering over an option switches
the glyph profile. Losing focus releases desktop input. The game reads button
words even when `cellPadGetData` returns zero length. Each port retains its
last routed button state for those reads, without consuming queued taps or
dispatching menu actions again. A new sample replaces that state. Disconnects
and device changes invalidate it. Windows uses a high-resolution clock for
the SDK's 4 ms polling interval.

Direct3D with buffered constants and native Vulkan identify the BLES00532
button font by content. Its 17 cells identify actions. The GPU evaluates SVG
outlines inside the original draw call. Other fonts and the Direct3D
`literal` diagnostic mode keep the game's rendering.

On SteamOS, the SDL menu prompts show Z for Confirm, X for Back and Enter
for Start. The profile form uses Enter and Escape while it owns input.
Holding a button during a device switch leaves the new prompts in place
until the next press.

Unrecognized gamepads use Xbox glyphs. The legacy `BAND_ORIGINAL_PAD`
setting forces PlayStation prompts unless a port explicitly selects a family.
`BAND_NO_KEYBOARD=1` disables adapter keyboard input for testing.

## Edit a glyph without rebuilding

The launcher looks for overrides in `local/bles00532/glyphs/`. Copy only
the SVGs you want to change, edit them and restart the game. Remove a file
to restore its built-in design. The next section covers catalog export.

| Prompt | Keyboard | Mouse | Xbox | PlayStation |
|---|---|---|---|---|
| Confirm | key-RETURN | mouse-LEFT | xbox-A | pad-CROSS |
| Back | key-ESC | key-ESC | xbox-B | pad-CIRCLE |
| Square | key-A | key-A | xbox-X | pad-SQUARE |
| Triangle | key-S | key-S | xbox-Y | pad-TRIANGLE |
| R1 | key-W | key-W | xbox-RB | pad-R1 |
| Start | key-SPACEBAR | mouse-MIDDLE | xbox-MENU | pad-OPTIONS |
| Select | key-TAB | key-TAB | xbox-VIEW | pad-CREATE |

Append `.svg` to each name. Virtual guitar and drum menu prompts use the
same physical controller or desktop actions, including during song exit.
Instrument files use `fret-*` and `drum-*`
with green, red, blue and yellow suffixes, plus `instrument-pedal.svg`
and `instrument-mic.svg`.

Guitar prompts use `mapped-800.svg` through `mapped-829.svg`. Each family
has six consecutive files for green, red, yellow, blue, orange and Select.
Rock Band starts at 800, Guitar Hero at 806, Live at 812, Mustang at 818
and Squier at 824.

Use a 64 × 64 canvas and a few high-contrast outlines. Use solid fills
and strokes. Convert letters to paths. Avoid images, fonts, gradients,
masks, filters and dashed strokes. The adapter accepts up to 64 KiB per file
and 32 layers per symbol. Invalid files or excess segments trigger the
built-in design. The `[glyphs]` logs identify the compiled variant.
Profiles 1 through 5 represent desktop keyboard, mouse, Xbox, PlayStation
and SDL menu keyboard, respectively.

## Export assets

From the repository root, run PowerShell with Rust installed.

~~~powershell
cargo run --locked --release -p input-bridge --bin export-controls -- build/controls
~~~

Open `controls.html` to test the pointer and compare device samples.
The directory contains cursor.svg, cursor.png and cursor.cur with seven
sizes from 32 to 128 px. The svg subdirectory contains individual glyphs
and three catalog samples. Letters, numbers and symbols are paths and
require no installed fonts.

CMake includes the Rust library. The full native test creates a private
window and a synthetic controller packet to verify integration without game data.
