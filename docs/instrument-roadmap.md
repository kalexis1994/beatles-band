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
| 2. Guitar discovery | Experimental on Windows | Match receivers by transport, USB identity and report layout. Preserve player ports across reconnects. Prevent duplicate HID, SDL and MIDI sources. Keep ordinary controllers working. |
| 3. Guitar profiles and UI | Vector prompts implemented | Provide localized bindings, whammy and tilt calibration, per-device mappings, a live input test and a visible compatibility mode. Show each player's own prompts. |
| 4. Guitar hardware qualification | Planned | Compare captures with simulated reports and test two players, menus, songs, pause, unplug and reconnect on Windows and SteamOS. Track stock and third-party receivers independently. |
| 5. Pro Drums | Research complete | Preserve strike time, velocity, channel and surface. Extend the five original bindings with independent cymbals. Verify judgment and distinct note shapes on both disc editions. |
| 6. Drum hardware qualification | Planned | Start with the owner's **NUX DM-210** over MIDI. Learn the actual kit assignments and verify pads, cymbals, pedal, dynamics, retriggers and simultaneous hits. Add Rock Band and Guitar Hero kits. |
| 7. Dedicated arrangements | Planned | Select six-button or string-specific rules only for compatible charts. Keep five-color compatibility for ordinary charts. Separate scores by ruleset. |

## Guitar matrix

| Family | First mapping | Preserve for later |
| --- | --- | --- |
| Rock Band five-fret, including Beatles replicas | Map both fret banks to the same five colors. Preserve the solo modifier where available. | Pickup switch, tilt, model-specific effects |
| Guitar Hero five-fret | Preserve the standard color order and both strum directions. | Touch strip, tilt and receiver-specific axis ranges |
| Guitar Hero Live | Offer a two-row preset for five colors with a duplicate center color. | All six independent positions, chords and receiver initialization |
| Mustang Pro, 17 frets | Project selected fret positions to five colors. Keep per-string picks distinct. | Six strings, open strings, mute, velocities and native Pro charts |
| Squier Pro, 22 frets | Use the same compatibility rules with its own fret range. | MIDI Pro Adapter modes, string and fret telemetry |
| Other hardware | Allow explicit assignment after its controls have been identified. | Riffmaster, Jaguar, bass variants, Wii adapters, Xbox receivers and Santroller |

Keep the physical device, per-player bindings, role and chart rules separate.
Preserve raw positions until the chart mode is known. Never synthesize a
performance from chart data. A player must still fret and strum. A missing
arrangement must never trigger an automatic transcription.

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
| [Guitar Hero Live](https://github.com/TheNathannator/PlasticBand/blob/main/Docs/Instruments/6-Fret%20Guitar/PS3%20and%20Wii%20U.md) | `12ba:074b` | Two rows of three positions | Both yellow positions share one action until both release |
| [Mustang Pro](https://github.com/TheNathannator/PlasticBand/blob/main/Docs/Instruments/Pro%20Guitar/PS3%20and%20Wii.md) | `12ba:2430`, `1bad:3430` | Numbered fret buttons | 17-fret limit, color flags, pick pulses |
| Squier Pro via MIDI Pro Adapter | `12ba:2538` | Numbered picks | 22-fret limit, color flags, pick pulses |

All five rows use simulated reports. Tests also render each vector legend
and check that two different guitars retain their own markers and footer
prompts. The Live diagram and input decoder use the same position table.
For each future family, add a device silhouette, matching action glyphs,
SVG exports and a mixed-player test. Include distinct pad, cymbal and pedal
prompts when starting Pro Drums.

### Next checks

- [ ] Replay independent captures through the receiver decoder. Check repeated
  Pro picks at equal velocity and whether the adapter signals open strings.
- [ ] Verify HID paths, Live keepalive, Pro setup, strum direction, whammy,
  disconnects and two-player prompts on real Windows hardware.
- [ ] Bring the same receiver tests to Linux and SteamOS. Check access rules
  and avoid double input with Steam Input or a kernel instrument driver.
- [ ] Add separate transports for Xbox and newer PlayStation receivers.
  Verify each adapter before assigning an existing layout.
- [ ] Compare glyph clarity in the selector and native menus at 1920×1080
  and on the Ally. Verify that each player's input changes only their hints.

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

## Disc research

Both local PS3 editions yielded 44 catalog charts. None had dedicated Live
or Pro guitar parts. For drums, 39 contain 704 tom markers in total.
Five unmarked charts need review before enforcing strict surface matching.
Start with The End, Hey Bulldog and Octopus's Garden. Test marker intervals
across all difficulties using the [drum format](https://thenathannator.github.io/GuitarGame_ChartFormats/Chart-File-Formats/mid-format/Tracks/Drums/).
Keep the NUX test profile separate from the chart's marker numbers.
