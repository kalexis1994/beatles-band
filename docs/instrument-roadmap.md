# Instrument compatibility plan

Let a player use a connected instrument with the existing catalog immediately
through a five-color arrangement whenever a dedicated chart is missing.
Preserve the player's choice of guitar or bass. Revisit this document in each
instrument change and record the platform, model, receiver and evidence.
A passing simulation establishes behavior for its inputs. Mark a device
**hardware verified** only after playing with that physical model and receiver.

## Delivery order

| Stage | Status | Exit criteria |
| --- | --- | --- |
| 1. Guitar compatibility | Simulated | Translate five-fret, Live and Pro inputs into five-color chords and strums. Verify releases, repeated strums and simultaneous controls with synthetic reports. |
| 1a. In-process guitar emulation | Implemented on Windows | Generate USB-shaped reports from two independent keyboard layouts. Exercise both ports through the same decoder, menu routing and CellPad output used for physical guitars. |
| 2. Guitar discovery | Experimental on Windows | Match receivers by transport, USB identity and report layout. Preserve player ports across reconnects. Prevent duplicate HID, SDL and MIDI sources. Keep ordinary controllers working. |
| 3. Guitar profiles and UI | Vector prompts implemented | Provide localized bindings, whammy and tilt calibration, per-device mappings, a live input test and a visible compatibility mode. Show each player's own prompts. |
| 4. Guitar hardware qualification | Planned | Compare captures with simulated reports and test two players, menus, songs, pause, unplug and reconnect on Windows and SteamOS. Track stock and third-party receivers independently. |
| 5. Pro Drums | Disc markers integrated | Validate longer rolls and mixed chords on physical kits. Review unmarked charts and imported songs. |
| 6. Drum hardware qualification | Experimental Windows USB HID and XInput discovery | Test the **NUX DM-210** over MIDI. Verify actual mappings, dynamics, retriggers and simultaneous hits. Compare real USB and Xbox 360 captures with the virtual receivers. |
| 7. Dedicated arrangements | Planned | Select six-button or string-specific rules only for compatible charts. Keep five-color compatibility for ordinary charts. Separate scores by ruleset. |

## Guitar matrix

| Family | First mapping | Preserve for later |
| --- | --- | --- |
| Generic five-fret joystick | Learn five buttons, strum switches, hat or axis, Start, Select and calibrated whammy in the Windows Controls menu. | Physical testing, tilt, overrides for individual units and SteamOS |
| Rock Band five-fret, including Beatles replicas | Combine both banks with the solo flag, digital tilt and five-position pickup axis. | Verify audible effects and receiver calibration |
| Guitar Hero five-fret | Translate tilt, pedal and model-specific touch strips alongside the main frets. | Calibrate tilt and identify ambiguous receivers |
| Guitar Hero Live | Map five authored slots to three strings and two rows of picks. | All six independent positions, chords and receiver initialization |
| Mustang Pro, 17 frets | Project selected fret positions to five colors. Keep per-string picks distinct. | Six strings, open strings, mute, velocities and native Pro charts |
| Squier Pro, 22 frets | Use the same compatibility rules with its own fret range. | MIDI Pro Adapter modes, string and fret telemetry |
| Other hardware | Allow explicit assignment after its controls have been identified. | Riffmaster, Jaguar, bass variants, Wii adapters, Xbox receivers and Santroller |

Keep the physical device, per-player bindings, role and chart rules separate.
Preserve raw positions until the chart mode is known. Never synthesize a
performance from chart data. A player must still fret and strum. A missing
arrangement must never trigger an automatic transcription.

### Conventional guitar priorities

1. **Generic five-fret input** is experimental on Windows. The
   [probe and profile format](controls.md#generic-five-fret-guitars-on-windows)
   cover raw SDL joysticks and gamepads. A valid profile takes precedence for
   a matching instance. The neutral guitar icon and fret prompts use the
   existing five-color gameplay mode. Tests cover all 32 fret combinations,
   simultaneous virtual devices, release, disconnection and reconnection.
   The Guitar tab captures press and release on a selected instance, reviews
   the draft and updates matching ports after confirmation. Tests exercise
   the SDL learner with a second virtual joystick, optional steps, reversed
   whammy, duplicate inputs, cancellation and profile persistence.
   [Generic USB trials](../tools/song-benchmark/README.md#windows-guitar-setup-review)
   now cover four independent SDL layouts. Physical verification remains open.
2. **Licensed five-fret receivers** share the physical decoder with the
   Windows emulator. Rock Band forwards the solo flag, R1 tilt and
   [pickup positions](https://github.com/TheNathannator/PlasticBand/blob/main/Docs/Instruments/5-Fret%20Guitar/Rock%20Band/General%20Notes.md)
   on right Y. The idle byte retains the last position. Guitar Hero maps
   R1 to the pedal and accelerometer X to tilt. The simulated thresholds
   engage at 430 and release at 470 in the valid 384–640 range. Confirm
   those thresholds on hardware before treating them as calibrated.
   [Touch formats](https://github.com/TheNathannator/PlasticBand/blob/main/Docs/Instruments/5-Fret%20Guitar/Guitar%20Hero/General%20Notes.md)
   differ even for the same byte. Enable GH5 for `12ba:0100` revision
   `0005` and World Tour for `1430:474c`. Revision `0108` is shared by
   several PS3 models. Leave touch disabled on ambiguous hardware.
   See the [Quickplay accessory results](#quickplay-accessory-results).

### Live layout for five-fret charts

The instrument-layout crate resolves an instrument mode independently for
each port. Guitar and Guitar Pro use the standard five-slot contract for
these charts. Guitar Live requests a 3 × 2 layout. Input, simulated reports,
glyphs and the highway share one mapping. Device drivers normalize physical
buttons into row-major order. Scoring retains the original chart slot IDs.

| Row | Lane 1 | Lane 2 | Lane 3 |
| --- | --- | --- | --- |
| Black (upper) | Blue | Orange | Inactive |
| White (lower) | Green | Red | Yellow |

This keeps the three introductory colors on the lower row, following the
[controller's beginner design](https://blog.activision.com/guitar-hero/archives/the-guitar-hero-live-controller-six-things-you-need-to-know).
The upper picks point up and the lower picks point down. Each string has
one contact on the curved bridge above the streak meter. The local user
and active track must agree on the instrument. Guitar uses a chrome plate
inspired by the Rickenbacker 325. Bass uses a two-piece dark wood bridge
with metal inlays and side wheels inspired by the [Höfner 500/1](https://www.hofner.com/shop/h72-20b-l-h72-20b-l-bass-bridge-2720).
Both designs keep the same three positions for Live gameplay. The track
camera projects the front and rear edges of each saddle. The strings, notes
and blocks share the same local elevation at the strike line, leaving the
chart clock unchanged. Holding a mapped fret raises a translucent
block with more clearance above and below the pick than at its sides.
Each glass floor samples the same projected surface as the saddles. Its
front and rear edges bend with the bridge while the pick stays upright.
A chord with both rows on one string uses a single rounded barre with
black enamel above ivory. This applies to Green + Blue and Red + Orange.
The third upper button stays inactive on five-fret charts. Two separate
notes never form a barre. The glass uses the same mapping for the held
buttons, returning to one pick when either row is released. The block is
drawn over incoming notes and tails and disappears on full release. The custom track uses the player's
GemTrackDir, camera, slot table and active GemManager records. All target
objects must resolve before updating the original track. The projected
faces and beveled sides are drawn through the port's shared UI surface.
The original animated neck material continues below the bridge. Only its
rail mesh needs replacing because it also draws four interior separators.
The rails and three strings share their vertices at the bridge, leave room
for the local streak meter and continue to the near edge of the track.
Pick faces keep a constant 23-degree pitch. The center string uses a frontal
view. The outer views expose the inward-facing side of the rim with a
ten-degree lateral angle. All three faces stay upright and the barre
seam stays horizontal. Incoming notes and held indicators
use the same view throughout the approach, including in mirrored layouts.
The renderer caches the shaded profiles and projects the phrase and HOPO
markings onto the same front plane. Both rows retain their contact shadows.

### Live hit feedback

The native guitar has five separate smasher objects. Pressing a button and
hitting a note take different paths. The Live bridge keeps the held glass
blocks on the input path. Its light follows the per-player GemManager
judgment, including notes whose widget disappeared on the scoring tick.
In the European build the hit path from 0x720148 through 0x71af88 sets
byte 0x2c of the gem. Misses set 0x2d. The original five-slot effect group
stays hidden. The renderer uses the chart mask to light each mapped string
once, including both buttons of a barre.

The standard guitar shows a short bright contact, widening elliptical rings
and four-point stars that turn into outlines. Live uses warm ivory and gold
for both rows. The bridge surface supplies the position, slope and scale.
A burst lasts 235 ms of track time. Rebinding a track or moving backward
clears the history. The effect does not write to the chart or change scoring.

### Sustains and Beatlemania

The tail follows the gem end time even after the head disappears. Holding
opens two white strands with concentric sparks at the saddle. An early
release (byte 0x2e) drops the sparks and leaves a dim guide. The gem end
time retires the tail. The renderer uses one ribbon per string in a chord.

The native star and star HOPO widgets mark phrase notes. A gold bevel
follows each pick or barre, with white stars on a successful hit. Remember
the widget classification by chart index through the hit and sustain.
Beatlemania activation is separate. Follow the owning BandUser to its
GemPlayer and check the native deployment flag read by 0x60fe0. An
unverified player never lights another player's strings. The three strings
turn gold while the original floral material and multiplier keep playing.

### Live verification

Windows Quickplay at 1920 × 1080 showed three strings, raised black and white
picks and sustain tails on Paperback Writer. A virtual Live receiver delivered
100 of 100 strums before the failure screen. The sweep is independent of
chart timing. This is a rendering and input check, not a full-song score test.

A separate diagnostic run on Paperback Writer verified phrase widgets, a
held tail and the native 8× multiplier during Beatlemania. Synthetic chords
cover every combination of the five slots, including two simultaneous barres.

Still to verify on hardware are mirrored play, long sustains, special phrases,
two players with different modes and a real Live receiver.

A chart with a dedicated six-button part can use all six positions. A native
Pro arrangement needs string, fret and picking information. The current
five-color parts cannot identify those fingerings.

## First implementation

The Windows adapter reads selected USB receivers through SDL HID. Each reader
owns one handle and a bounded queue of button changes. The game consumes one
change per fresh pad poll. A stalled poll drops changes older than 100 ms.
The [control guide](controls.md#usb-guitars-on-windows-experimental) describes
the five-color presets. The following IDs are candidates for hardware testing.

| Driver layout | USB vendor and product IDs | Vector prompts | Evidence |
| --- | --- | --- | --- |
| [Rock Band](https://github.com/TheNathannator/PlasticBand/blob/main/Docs/Instruments/5-Fret%20Guitar/Rock%20Band/PS3%20and%20Wii.md) | `12ba:0200`, `1bad:0004`, `1bad:3010` | Rounded fret buttons | All 32 five-color states, solo modifier and strum edges |
| [Guitar Hero](https://github.com/TheNathannator/PlasticBand/blob/main/Docs/Instruments/5-Fret%20Guitar/Guitar%20Hero/PS3.md) | `12ba:0100`, `1430:474c` | Angled fret buttons | All 32 states compared with Rock Band, including yellow and blue |
| [Guitar Hero Live](https://github.com/TheNathannator/PlasticBand/blob/main/Docs/Instruments/6-Fret%20Guitar/PS3%20and%20Wii%20U.md) | `12ba:074b` | Two rows of three positions | All 32 five-slot combinations with the spare pressed or released |
| [Mustang Pro](https://github.com/TheNathannator/PlasticBand/blob/main/Docs/Instruments/Pro%20Guitar/PS3%20and%20Wii.md) | `12ba:2430`, `1bad:3430` | Numbered fret buttons | 17-fret limit, color flags, pick pulses |
| Squier Pro via MIDI Pro Adapter | `12ba:2538` | Numbered picks | 22-fret limit, color flags, pick pulses |

All five rows use simulated reports. Tests also render each vector legend
and check that two different guitars retain their own markers and footer
prompts. The Live diagram and input decoder use the same position table.
For each future family, add a device silhouette, matching action glyphs,
SVG exports and a mixed-player test. Include distinct pad, cymbal and pedal
prompts when starting Pro Drums.

### Emulation coverage

Use the [virtual guitar controls](controls.md#testing-with-virtual-guitars-on-windows)
to reproduce these cases without owning a receiver. Set the model order at
launch. The player still chooses whether to join and which part to play.

| Check | Evidence | Remaining risk |
| --- | --- | --- |
| Frets and input separation | Rust tests cover all 32 color states in each slot for every model and check key conflicts across all 49 model pairs. | Physical keyboard rollover and keyboard layout differences |
| Receiver decoding | Tests cover both solo and touch banks, pickup positions, pedal edges, tilt hysteresis, Pro picks, both strum directions and whammy. The benchmark test checks 1,000 strum edges per model over three simulated minutes. | Radio timing, calibration, setup commands and repeated identical pick velocities |
| Guest pad integration | The hidden Windows test sends keyboard messages to Live and Mustang, then Rock Band and GH5. It checks peripheral class, held buttons, whammy, drain reads, focus loss and menu isolation. | Real receiver discovery, reconnects and device duplication |

Simulation starts at the input report. It does not install a virtual USB
device or validate the operating system's HID driver. The Pro keyboard
preset covers five positions and six independent picks. It does not model
the full fretboard.

### Quickplay accessory results

Windows, BLES00532, 1920×1080, guitar, Paperback Writer. Four isolated
[accessory trials](../tools/song-benchmark/README.md#licensed-guitar-accessory-check)
used the same elapsed-time fret sequence and a single 65% energy fixture.
The game handled activation and drain. Times are readings of the song clock
in one run per case. They include polling and the game's tilt filter.

| Receiver | Input at the pad | First active observation | Empty and inactive |
| --- | --- | --- | --- |
| Rock Band | Tilt at 11.501 s | 11.701 s | 19.584 s |
| GH5 | Tilt at 11.501 s | 11.739 s | 19.623 s |
| GH5 | Pedal at 11.510 s | 11.526 s | 19.417 s |
| Rock Band | Pickup only | Never active | Still 65% at 21.178 s |

With Guitar Effects off, the Rock Band controller delivered right Y values 25, 76, 150, 178 and
229 before and during activation. The GemPlayer selector stayed at 4 and
its guitar FX processor was absent throughout. A repeat of Rock Band tilt
queried the active GameMode object directly. Quickplay returned
`disable_guitar_fx=true`, the condition that skips processor creation in
this build. The probe leaves that setting intact. These runs used muted
playback. They establish input delivery and activation behavior only.
Earning energy from phrases, physical tilt thresholds and the audible
response of an enabled processor remain unverified.

### Native Quickplay guitar effects

The opt-in Game Settings checkbox enables the processor before the player
constructor runs. The port checks the GameMode and its Hmx::Object, resolves
the integer property by name and restores only an override it owns when
leaving Quickplay. The native player still owns FX loading and timing.

Enabling the processor alone left the pickup at 4. Routing switch changes
through the local GemPlayer method at `0x8de58` produced the following
readings in Paperback Writer, both before and during Beatlemania.

| Receiver axis | 25 | 76 | 150 | 178 | 229 |
| --- | --- | --- | --- | --- | --- |
| Player switch | 0 | 1 | 2 | 3 | 4 |
| Processor preset | 3 | 2 | 1 | 0 | -1 (bypass) |

In the enabled Windows trial, the gain and reverb flags turned on at
11.708 s and off at 19.592 s. The independent energy fixture supplied the
initial charge. The input path did not set the flags.

In Hello, Goodbye the test returned from difficulty through the setlist
warning to the song list and reselected the song. All five positions
worked before and during activation on the second entry. The run ended
with energy remaining. Verify the final mix with a physical guitar,
bass and two players.

### Guitar mix comparison

Windows, BLES00532, 1920×1080, Paperback Writer, local Quickplay.
Two bypass runs and three switch sweeps used the same virtual receiver,
tilt timing and energy fixture. The native mixer kept track 2 audible
through missed notes and restored its previous setting after 20 seconds.
The [paired mix test](../tools/song-benchmark/README.md#paired-guitar-mix-measurements)
compared the stereo output before device mute. Exclude early trials
without the track check and any changes in song or difficulty.

| Pickup | Native preset | Beatlemania window (s) | Median level change vs bypass across pairs (dB) |
| --- | --- | --- | --- |
| 0 | 3 | 12.3–13.3 | −0.12 to +0.02 |
| 1 | 2 | 13.8–14.8 | −0.07 to +0.12 |
| 2 | 1 | 15.3–16.3 | −0.01 to +0.06 |
| 3 | 0 | 16.8–17.8 | −0.06 to +0.15 |
| 4 | bypass | 18.3–19.3 | −0.03 to +0.02 |

The range contains six pairwise comparisons per row. Correlation fell
even when both runs used bypass. The spectral and level differences
did not reliably distinguish a preset from normal variation. The
selectors and gain flags alone do not establish an audible effect.

A separate Paperback Writer sweep monitored the effect directory from
7 ms to 20.59 s. It remained null across all four presets and bypass,
including while gain and reverb were active. The native GetFxSend
routine at `0x9a230` returns null when the processor's directory at
`+0x40` is absent. Hello, Goodbye also had a null directory at entry.

### Native guitar bank availability

Both retail test images (BLES00532 and BLUS30282) mounted a catalog
with 2,983 nonempty strings. Both contain `sfx/gen`, the audio mixer,
the in-game bank and microphone effects. Neither lists
`guitar_fx.milo_ps3` or `bass_fx.milo_ps3`. The loader at `0x9b4d0`
requests `sfx/guitar_fx.milo` for track type 2 and `sfx/bass_fx.milo`
for type 1. The guitar trial also found no per-track configuration or
pending loader when playback began.

A separate local scan of all ten ARK parts per region decoded 1,185
Milo containers per image with the 2,064-byte chunk header. The four
containers with FxSend objects held instrument reverb, mixer EQ,
microphone processing and drum trainer effects. None contained
`fx_reset.trig`, `fx_0.trig` through `fx_3.trig`, `gains_on.trig`,
`reverb_on.trig` or `feedback.send`. This covers the tested disc images
and container format only. It does not establish the contents of updates.

The native poll at `0x9a8c0` derives the preset from the switch and
looks up the corresponding trigger in the loaded directory. Its state
can advance even if that lookup fails. No original preset routing or
parameters have been recovered. Keep the existing mode opt-in. Do not
connect an unrelated mixer or microphone bank to the guitar track.
Next, test a compatible bank if one becomes available, or build a
separate set of original port presets on the isolated guitar and bass
channels. Verify stage zero and repeat the paired test before claiming
an audible effect.

### Quickplay smoke tests

Windows, BLES00532, 1920×1080, isolated test profile, muted playback.
Each model joined separately using its green fret, confirmed its role and
continued with Start. Green also confirmed the song and difficulty.
The benchmark uses the first virtual receiver when the host reports one.

| Virtual receiver | Song | Observed song clock |
| --- | --- | --- |
| Rock Band | And Your Bird Can Sing | 4.0 s |
| Guitar Hero | I Am the Walrus | 4.0 s |
| Guitar Hero Live | And Your Bird Can Sing | 5.0 s |
| Mustang Pro | Good Morning Good Morning | 4.0 s |
| Squier Pro | Helter Skelter | 4.0 s |

Each trial stopped after the gameplay screen appeared and the note clock
advanced. No notes were played for score. These checks cover menu navigation
and song entry.

### Generic USB calibration and input delivery

All four synthetic guitars were mapped from the Windows Guitar tab. Each
reopens with its own saved GUID. Automated tests run the whammy through all
256 values in both directions while holding each strum direction. The two
analog strum models also exercise both sides of the learned thresholds.
With `song-benchmark` enabled, each model receives 1,000 timed strums through
SDL, checking direction, fret and whammy on fresh polls.

| Model | Strum hardware | Whammy hardware | In-game verification |
| --- | --- | --- | --- |
| Five-Fret USB Guitar | Hat | Zero to positive | Menu and full song, 824/824 strums before the whammy sweep was added |
| USB Switch Guitar | Two buttons | Full reversed range | Menu, saved calibration and navigation after restart |
| USB Analog Guitar | Negative up, positive down | Full signed range | Menu, saved calibration and navigation after restart |
| USB Reverse Guitar | Positive up, negative down, unequal travel | Short reversed range | Menu and full song, 824/824 strums and all five whammy levels |

Both complete trials used Paperback Writer on Easy with No Fail enabled.
These results check delivery through the saved mapping. They do not measure
whammy scoring, USB radio timing or compatibility with a physical receiver.

### Full-song scoring and visual checks

Each virtual receiver completed Paperback Writer individually on Easy guitar
in Quickplay on Windows (BLES00532, 1920×1080). Each run used a fresh copy
of the same test save. The [diagnostic sweep](../tools/song-benchmark/README.md#optional-windows-guitar-trial)
replayed a fixed sequence of buttons at 180 ms intervals using only the song
clock. Read points, percentage and streak from the final in-game results.
The receiver counters measure strums issued and decoded before guest judgment.

| Virtual receiver | Sent / decoded | Points | Notes hit | Best streak | Visual check |
| --- | ---: | ---: | ---: | ---: | --- |
| Rock Band | 824 / 824 | 1075 | 29% | 1 | Rounded frets |
| Guitar Hero | 822 / 822 | 1075 | 29% | 1 | Angled frets |
| Guitar Hero Live | 824 / 824 | 1075 | 29% | 1 | Two rows of three |
| Mustang Pro | 823 / 823 | 1075 | 29% | 1 | Numbered buttons |
| Squier Pro | 822 / 822 | 1025 | 27% | 1 | Numbered picks |

The game awarded points on all five runs. Sampling and exit times varied
between sessions. Exact scores can vary. Streak multipliers remain untested.
A separate deterministic test feeds 1,000 strums to each receiver and checks
the fret, direction and pulse count at each edge, including duplicate polls.
All models still play the five-color arrangement.

Reviewed the selector before and after ready, the difficulty prompts and
the results footer. With expanded image size enabled, the selector used
the default safe area while the native footer used the full viewport.
The corrected layout uses the validated Back target and the active viewport
for rendering and pointer input. Repeat on SteamOS and with two players.

### Next checks

- [ ] Replay independent captures through the receiver decoder. Check repeated
  Pro picks at equal velocity and whether the adapter signals open strings.
- [ ] Verify HID paths, Live keepalive, Pro setup, strum direction, whammy,
  disconnects and two-player prompts on real Windows hardware.
- [ ] Bring the same receiver tests to Linux and SteamOS. Check access rules
  and avoid double input with Steam Input or a kernel instrument driver.
- [ ] Add separate transports for Xbox and newer PlayStation receivers.
  Verify each adapter before assigning an existing layout.
- [ ] Compare glyph clarity on the Ally with the Windows captures. Complete
  a two-player song and verify that each player retains their own hints.

## Verification

- Use deterministic Rust inputs with no disc or hardware dependency. Include
  invalid reports, unplug while held, two identical controllers, chords,
  fast repeated strums and slow or irregular polling.
- Compare decoded reports with independent examples from [PlasticBand](https://github.com/TheNathannator/PlasticBand)
  and physical captures. Test virtual SDL joysticks, Linux UHID and a USB
  adapter where appropriate. Never treat a device name alone as its identity.
- Test on Windows and native Linux at 1920×1080. Record the transport, OS,
  active player and exact controls tested. Include the ROG Ally at low power.
- Keep existing keyboard, gamepad and MIDI profiles readable. Check that
  an instrument can join, select a role, confirm, cancel and navigate alone.

### MIDI drum input

The Windows MIDI profile appends three cymbal rows after the original
five bindings. Both columns use the same channel routing and conflict
rules. Dedicated vector hints identify cymbals when they supply a menu
shortcut. General assignments take precedence.

Each player's note queue keeps the surface, zero-based channel, velocity
and callback arrival time until the fresh pad report. The queue retains
up to 32 strikes, dropping the oldest on overflow. CC switches and axes
keep their existing behavior. The diagnostic build reports `drum-strike`
with the one-based channel and queue age. Velocity does not affect points.

Windows Local Quickplay loads a marker index from the mounted disc on a
worker when a MIDI kit has a pair of independently playable note bindings.
For each difficulty, the active drum track supplies the owner, time, slot
mask and original tick of each note. In PART DRUMS, 110, 111 and 112 mark
yellow, blue and green tom intervals. The release tick is excluded. Outside
these intervals, a marked chart calls for cymbals on the paired colors.

The track camera projects a 3D cymbal with a turned bell and metallic rim.
The drum head uses the original Gem's widget references. Only a batch
containing a cymbal hands its geometry to the port. A tom sharing that
batch keeps its rectangular shape. Other batches, kick notes, receptors,
hit triggers and stage effects remain native. The port shades phrase and
miss heads from their named widgets. The software rasterizer tests depth
and resolves four samples per pixel within the projected bounds of each
head. Track visibility and note projection reset when the player leaves.

The closest unresolved note per
color identifies which surface can reach the native judge. The 250 ms
lookup bound does not award points or set the hit window. The game still
handles timing, misses, chords and multipliers. A rejected strike cannot
delay another surface in the same report. Missing bindings and unverified
track objects preserve classic gameplay.

Synthetic tests cover marker boundaries, partial kits, malformed tracks,
owner changes, mixed chords, rolls and resets. On both editions a short
Yellow Submarine probe registered a miss for a tom and a hit for the
matching yellow cymbal on separate cymbal notes. On BLUS30282 the inverse
probe on green tom notes registered a miss for the cymbal and a hit for
the tom. Test NUX mappings and timing before adding a device preset.

The [Windows visual trial](../tools/song-benchmark/README.md#visual-beatlemania-check-on-windows)
checked Yellow Submarine on Easy at 1920×1080 with emulated input.
On BLES00532 the native player deployed at 50.76 s. A blue cymbal and
green toms remained distinct against the gold floral track. On BLUS30282,
delaying the optional crash until after 55 s produced deployment at
59.37 s. The next tom phrase retained the rectangular white heads and
replenished energy while the 8× multiplier was active. These are visual
checks of short passages, not a full-song scoring or hardware test.

### USB drum discovery on Windows

The [receiver list](controls.md#usb-drum-receivers-on-windows) follows the
PlasticBand reports linked below. SDL supplies a joystick instance and
interface path. The reader checks the opened VID, PID and joystick or
gamepad usage. Drum interfaces receive no guitar setup or keep-alive
writes. A failed open cannot fall through to a generic gamepad.
One reader per instance queues decoded contacts. Only fresh pad reads
project them against the current player's chart. The registry preserves
other players' ports on removal and clears contact history on reconnect.

The shared PS3 Rock Band ID uses revision 1000 for RB1 and 0200 for RB2.
With an unknown revision, accept RB1 colors until a valid pad or cymbal
flag identifies the newer layout. Pair only observed cymbal lanes for
the lifetime of this receiver. Guitar Hero pairs green on connection.

SDL virtual fixtures cover the four supported USB identities, removal,
gamepad overlap and an unavailable interface. Independent report tests
cover menu edges, optional Windows report IDs, malformed packets,
partial cymbal sets and rapid repeated hits. Physical pairing, actual HID
reads, latency, pressure calibration, Rock Band 4
and SteamOS still need separate qualification.

### Xbox 360 drum discovery on Windows

The [XInput path](controls.md#xbox-360-drums-on-windows) shares the SDL
player registry with USB HID. SDL's Windows XInput driver supplies the
user slot as `XInput#0` through `XInput#3`. Never infer a slot from the
player port or enumeration order. Check both SDL's drum type and
[XInput capabilities](https://learn.microsoft.com/en-us/windows/win32/api/xinput/nf-xinput-xinputgetcapabilities).
Both families use controller type 1 and subtype 8.

| Protocol | Identification and interpretation |
| --- | --- |
| [Rock Band](https://github.com/TheNathannator/PlasticBand/blob/main/Docs/Instruments/4-Lane%20Drums/Xbox%20360.md) | Force feedback identifies the newer layout. RB1 has zero trigger and stick capability masks. Normalize the sign and polarity of each velocity before resolving pad and cymbal flags. |
| [Guitar Hero](https://github.com/TheNathannator/PlasticBand/blob/main/Docs/Instruments/5-Lane%20Drums/Xbox%20360.md) | Nonzero axes without force feedback require the left thumb marker. The 12-byte state carries packed velocities but lacks the extended MIDI pedal tag. |

Each reader requests a sample every 2 ms and skips unchanged packet
numbers. The interval is a scheduling target. XInput exposes only the
latest state. Verify short strikes, actual polling intervals and wireless
reconnection on physical hardware. Synthetic tests cover simultaneous
hits, independent players, shared lanes, direction flags, button-only
input, packet number wraparound and gamepad exclusion.

### Four-lane Rock Band receiver emulation

The [virtual drum kit](controls.md#virtual-rock-band-drums-on-windows)
uses the [PS3 and Wii report layout](https://github.com/TheNathannator/PlasticBand/blob/main/Docs/Instruments/4-Lane%20Drums/PS3%20and%20Wii.md)
and [surface flag rules](https://github.com/TheNathannator/PlasticBand/blob/main/Docs/Instruments/4-Lane%20Drums/General%20Notes.md)
documented by PlasticBand. The decoder accepts a 27-byte report or the
same report with a single zero Windows report ID. It rejects malformed
lengths and unsupported hat states before updating held contacts.

| Emulated profile | Wire behavior | Gameplay |
| --- | --- | --- |
| RB1 | Unflagged colors, no pressure, one pedal | Four pads and kick |
| RB2 without cymbals | Pad flag, inverted pressure, two pedal bits | Four pads and kick |
| Pro | Pad and cymbal flags, shared color bits, hat hints | Independent cymbal targets on marked songs |

The keyboard and automated player generate packets independently of the
decoder. The receiver consumes edges and shares the final strike queue
with MIDI. The two kick switches share one scoring lane. A same-color
pad and cymbal in one frame can produce only one scoring edge. Tests
cover all 21 two-surface combinations with a kick, repeated snapshots,
truncation, both pedal edges and 128 rapid changes per paired lane.

The emulation covers gameplay on the desktop port. The physical USB path
uses independent player ports and shares the same contact decoder.

### Five-surface Guitar Hero receiver emulation

The [Guitar Hero profiles](controls.md#virtual-guitar-hero-drums-on-windows)
share the desktop key queue with the Rock Band profiles. Each family
builds and decodes its own input reports before submitting strikes to the
same guest-facing queue. The encoder has no access to the song or the
current targets.

| Receiver | Format | Emulated profiles |
| --- | --- | --- |
| [PS3](https://github.com/TheNathannator/PlasticBand/blob/main/Docs/Instruments/5-Lane%20Drums/PS3.md) | 27-byte HID input, optional Windows zero ID | World Tour (revision 0108), GH5, Band Hero and Warriors of Rock (0005) |
| [Xbox 360](https://github.com/TheNathannator/PlasticBand/blob/main/Docs/Instruments/5-Lane%20Drums/Xbox%20360.md) | 12-byte XInput gamepad or 18-byte body including XUSB MIDI bytes | gh-xbox360 |

The PS3 revisions share a report layout. Both formats use seven-bit
velocities. A face button without velocity does not strike a drum.
The [hi-hat pedal](https://github.com/TheNathannator/PlasticBand/blob/main/Docs/Instruments/5-Lane%20Drums/General%20Notes.md)
shares the kick bit. The embedded MIDI message identifies it on PS3
and extended Xbox reports. The game still receives a single kick.

Only green has a separately playable pad and cymbal. Match the orange
crash to green cymbal markers and the green pad to green tom markers.
Yellow and blue each have one physical playing surface, so both accept
their entire color lane. With no matching target, either orange or
green can trigger green. A simultaneous pair never queues a second edge.
Tests use hand-built packets in addition to round trips, all 32 guest
button combinations for both green targets and repeated wrong-surface
attempts alongside snare and kick.

Physical receivers, Wii extensions and wireless discovery are unverified.
The emulators run on port zero and preserve the ordinary keyboard menus.

The [Windows trials](../tools/song-benchmark/README.md#guitar-hero-receiver-trials)
used BLES00532 at 1920×1080, the 60 FPS limit, Expert and a 55 s deployment
delay. Both songs finished with five gold stars, 100% accuracy, no missed
judgments and no mismatched controller polls.

| Receiver | Song | Orange crashes | Green toms | Switches | Simultaneous groups | Deployments | Streak | Points |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| PS3 World Tour | Come Together | 226 | 32 | 32 | 317 | 3 | 1,137 | 129,875 |
| Xbox 360 extended | Yellow Submarine | 160 | 9 | 2 | 224 | 2 | 550 | 61,675 |

Crash counts include optional activation hits. Come Together covered
35 rapid hand runs. Yellow Submarine covered 53 triple groups. The PS3
Warriors of Rock profile has synthetic coverage only.

### Full-song drum scoring

Two isolated [Quickplay runs](../tools/song-benchmark/README.md#paired-quickplay-drum-scoring-check)
completed Yellow Submarine on Easy drums on Windows (BLES00532, 1920×1080).
Both selected the individual song and reached `coop_endgame_screen` with
five stars, 100% accuracy and zero invalid drum samples. Points and best
streak come from the final in-game results. Strike counts come from MIDI
input before judgment.

| Deployment delay | Kick | Red pad | Toms | Cymbals | Deployments | Strikes while active | Best streak | Points |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 300 s (control) | 79 | 53 | 6 | 136 | 0 | 0 | 274 | 25,975 |
| 55 s | 82 | 53 | 6 | 144 | 2 | 34 | 283 | 30,275 |

The native meter entered Beatlemania at 59.365 s and 102.954 s. Each
interval covered 17 strikes. The second run issued 285 strikes including
two optional crashes. The 4,300-point gain is consistent with 34 strikes
earning an extra 100 points at 8× and nine additional scoring notes
worth 100 points each at 4×. This is a cross-check of the displayed totals,
not a separate score implementation. Physical kit timing is still untested.

### Expert drum stress tests

The [Expert trial](../tools/song-benchmark/README.md#expert-drum-coverage)
keeps one emulated MIDI player for a full song and groups contacts by
chart tick. The Windows fixture uses BLES00532 at 1920×1080 and a 60 FPS
limit. Synthetic tests alternate each of the three paired lanes every
50 ms with kick and snare. They also check wrong-surface rejection and
the release between repeated strikes on the same color.

An offline scan of 44 Expert charts identified Good Morning Good Morning
for its 14 fast hand runs and 192 triple groups. I Feel Fine has 22
same-color switches, including 13 within 250 ms. In-game counts can
differ because fills replace chart notes. The former trial with one
contact per poll undercounted simultaneous groups.

Continuous 1080p frame dumps every 90 frames interfered with timing.
In Good Morning Good Morning, all 84 frame intervals above 80 ms followed
a capture. In I Feel Fine, 87 of 89 did. These diagnostic runs scored
108,200 (99%) and 99,775 (98%) respectively. Follow-up runs defer captures
and aim closer to the note, so the comparison does not isolate either
change on its own.

| Expert song | Points | Accuracy | Best streak | Groups | Simultaneous | Triple | Beatlemania |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Good Morning Good Morning | 112,575 | 100% | 1,140 | 608 | 345 | 187 | 0 |
| I Feel Fine | 114,575 | 100% | 1,059 | 611 | 447 | 1 | 2 |

Both follow-up runs reached the results screen with zero mismatched
button reports, invalid samples or observed misses. Triple groups count
toward simultaneous groups. Good Morning Good Morning used the 300 s
control delay and covered all 14 fast runs, the longest spanning 13
hand groups. One capture occurred just before the final input. I Feel
Fine used the 55 s delay and covered all 22 switches including the 13
close ones. The kit sent 1,061 contacts including two activation crashes.
The native player registered 1,059 hits and awarded five gold stars.
No captures occurred during playable notes on that pass.

### Expert receiver comparison

Windows Quickplay, BLES00532, I Feel Fine, 1920×1080, 60 FPS limit,
55 s deployment delay. Each virtual receiver finished at 100% with a
1,059-note streak, 447 simultaneous groups, two deployments, no observed
misses and no mismatched polls. Each run included 234 kick and 105 red
pad contacts in addition to the contacts below.

| Receiver | Toms | Cymbals | Same-color switches | Strikes while active | Points |
| --- | ---: | ---: | ---: | ---: | ---: |
| RB1 | 722 | 0 | 0 | 103 | 114,775 |
| RB2 without cymbals | 722 | 0 | 0 | 101 | 114,575 |
| Pro | 127 | 595 | 22 | 103 | 114,775 |

The 200-point difference is consistent with two fewer strikes during
Beatlemania. The RB2 score comes from a repeat run because the first
run completed before its scheduled results capture. Both RB2 logs
reported identical contact totals, hits and strikes during deployment.

## Disc research

Both local PS3 editions yielded 44 catalog charts. None had dedicated Live
or Pro guitar parts. For drums, 39 contain 704 tom markers in total.
Five unmarked charts need review before enforcing strict surface matching.
Start with The End, Hey Bulldog and Octopus's Garden. Test marker intervals
across all difficulties using the [drum format](https://thenathannator.github.io/GuitarGame_ChartFormats/Chart-File-Formats/mid-format/Tracks/Drums/).
Keep the NUX test profile separate from the chart's marker numbers.
