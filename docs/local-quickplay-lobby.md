# Local Quickplay lobby study · BLES00532

## Decision

Keep the game's session, participants, song selection, difficulty and gameplay.
Move input ownership, role reservations and the explicit ready check into a
Rust lobby model. A seat is a place in the game session. A role describes
the part a person has chosen to perform. They become distinct as soon as two
people bring guitar controllers.

## What the running game did

The tests used the local European ELF with an isolated copy of the save,
1920 × 1080 rendering and the optimized Windows build based on `e234080`.
A temporary PS3Recomp extension observed the active screen, user manager,
slot objects and local users on the PPU input thread. Additional pads were
synthetic SDK reports. No guest session fields were written directly.

| Experiment | Observed result | Consequence |
|---|---|---|
| One virtual guitar, join, leave, join again | The first seat gained a user ID, cleared it and regained the same ID. The track stayed unset. Start led to song selection. | Joining and selecting a musical part are separate operations. |
| Choose bass, cancel, choose guitar | The same user went from unset to bass, back to unset, then guitar. The seat and controller family stayed unchanged. | A seat can keep its identity across role changes within the same family. |
| Standard pad only, no microphone | The game opened `vocalist_must_have_mic_screen` from `main_screen_2` before reaching the local lobby. | A general-purpose pad needs a navigation profile before the user picks a role. |
| Two guitars, drums and a standard pad without a microphone | All four seats offered Join. Three instruments joined. The pad triggered the microphone warning on Join. Dismissing it still allowed the three players to continue. | A device appearing in the lobby does not guarantee that the game will accept it. |
| Both guitar users confirmed guitar after song selection | The first waited. When the second confirmed, both advanced to difficulty. The first was assigned bass and the second guitar. Both retained guitar as their preference. | The original conflict resolution can override a confirmed choice. This single trial does not establish a general tie-break rule. |

### Native flow

1. In local group/solo Quickplay, `main_screen_2` and `main_screen_3` precede
   `matchmaking_screen`. The standard controller can encounter the vocal
   requirement before the second transition.
2. In `matchmaking_screen` each pad is offered a compatible seat. Empty
   seats can remain empty. The leader can advance with Start after joining.
3. In `song_select_screen` the group chooses a song. In
   `qp_seldiff_screen` the two string players can both be offered guitar
   and bass. The drummer goes straight to difficulty. Back can clear a
   confirmed part without removing the player from the session.
4. The existing game then handles difficulty, loading and `game_screen`.
   These findings cover local Quickplay only. Story, competitive and online
   modes require their own checks.

## Guest objects and evidence

Addresses below are big-endian PS3 virtual addresses for BLES00532. They
are inspection landmarks, not a portable interface. The field names describe
observed behavior. Vtables were identified by following ELF type information
and the OPD entries, then checked against live objects.

| Object | Evidence | Interpretation |
|---|---|---|
| BandUI | Global `0x00bc1558`, active screen at `+0x20` | Read only after the screen transition settles, as in the existing [snapshot reader](../crates/input-bridge/src/menu/guest_ui.rs). |
| MatchmakingScreen | Vtable `0x00ab8800`, message handler `0x000e8e08` | The range at `+0x4c` and `+0x50` contained four pointers. Its length was 16 bytes. The ordinary directory had no focused row in the observed lobby. |
| MatchmakingSlot | Vtable `0x00ab8998`, handler `0x000f3cb0` | Owner at `+0x2c`, seat index at `+0x30`, panel at `+0x34`. The index and panel getters are at `0x000ea328` and `0x000ea320`. |
| BandUserMgr | Global pointer `0x00bbe9d8`, vtable `0x00ab3930`, handler `0x00044b18` | The local pointer range at `+0x34..+0x38` held seven entries even before joining. Count occupied seats separately. |
| Seat ownership | `0x00042c48` computes `manager + 0x4c + index * 16`. `0x00043660` looks up the corresponding user. | The observed 16-byte ID was nonzero after join and zero after leaving. Use guest identity and validate against the local list. Never identify a player by column or last input alone. |
| LocalBandUser | Vtable `0x00ab32f4`, BandUser subobject at `+0x04`, Hmx::Object at `+0x134` | The different base pointers matter for message dispatch. Check their vtables and ownership before passing an object to the engine. |

### Controller, track and difficulty

The BandUser handler at `0x000418f0` resolves distinct getters. Offsets below
are from the **LocalBandUser allocation**, including the four-byte adjustment
to its BandUser subobject.

| Field | Getter | Offset | Observed values |
|---|---|---|---|
| Difficulty | `0x0003f828` | `+0x08` | Easy 0, medium 1 |
| Track | `0x0003f830` | `+0x0c` | Drums 0, bass 1, guitar 2, vocals 3, unset 4 |
| Controller family | `0x0003f840` | `+0x10` | Drums 0, guitar 1, vocal controller 2, unassigned 3 |
| Preferred score type | `0x0003f838` | `+0x18` | Bass 1, guitar 2, solo 3, harmonies 4. This can differ from the assigned track. |
| Ready to load | `0x00041b6c` | `+0x1c` | A single byte, 1 on confirming vocal difficulty and 0 on cancellation. |

The local user also handles `connected_controller_type` separately. In the
three-instrument run the controllers appeared in port order as guitar,
guitar, drums and standard. The four columns displayed ports **0, 2, 3, 1**
in that order. The first and last columns are string seats, not fixed
guitar and bass tracks. The test used class/profile pairs `1/0x7fff`
and `2/0xbf` for the guitar and drum pads respectively.

### Readiness

The screen's `all_ready` branch at `0x000e9be8` calls `0x000e5930`.
Its code and helper at `0x000e56b0` iterate the seat range and consult
readiness. The slot's `is_ready` branch at `0x000f404c` calls `0x000ea668`.
An empty seat returns true there. The occupied path consults the user and
can reject an unset track in ranked play. In local Quickplay Start worked
while the track was still unset. Native readiness is insufficient for the
proposed explicit acceptance of a unique role.

The screen handles `add_local_user_result_msg`, `get_panel_from_slot_num`,
`get_user_with_invalid_controller` and `session_busy`. The slot handles
`remove_player` and `verify_controller_types`. These are integration points
to trace, not proof that invoking them directly will perform a join.
Treat a join request as pending until the native session acknowledges it
and the expected seat resolves to that user.

### Microphone service boundary

The normal executable imports twelve `cellMic` functions. The existing
[coverage report](feasibility.md) counts eight registered handlers. The
[SDK implementation](../references/ps3recomp/libs/audio/cellMic.c) reports
no attached microphone. The game also imports four audio input functions
through `cellSysutilAvconfExt`. All four lacked handlers in the local scan.

| Service | Import NID | Guest call sites |
|---|---|---|
| cellAudioInSetDeviceMode | `0xeb6c50fb` | `0x005355b0` requests multi-device mode |
| cellAudioInGetAvailableDeviceInfo | `0x65bf9ea3` | `0x0053561c` requests up to eight records of 224 bytes |
| cellAudioInRegisterDevice | `0xeb6fcff1` | `0x00537218` registers a device by type and name |
| cellAudioInUnregisterDevice | `0xfa6bcc17` | `0x0053717c` releases a device number |
| cellMicOpenEx | `0x05709bbf` | `0x005358c8` |
| cellMicGetFormatRaw | `0x4e0b69ee` | `0x005358f8` |
| cellMicReadRaw | `0x72165a7f` | `0x005353cc` requests up to 24,576 bytes |
| cellMicSetDeviceAttr | `0xb2c16321` | `0x005326ec`, `0x00535a7c`, `0x00535a98` |

The import names were matched to the ELF stubs using PS3Recomp's NID
database utility. For the test fixture, compare RPCS3's
[device information layout](https://github.com/RPCS3/rpcs3/blob/master/rpcs3/Emu/Cell/Modules/cellAudioIn.h)
and [microphone entry points](https://github.com/RPCS3/rpcs3/blob/master/rpcs3/Emu/Cell/Modules/cellMic.cpp).
Eight enumeration records do not imply eight singers.

## Vocals in a full band

Providing only synthetic `cellMic` handlers still produced the missing
microphone warning. Adding discovery and registration through the audio input
services made the same fixture usable. The test advertised three USB-style
mono inputs with distinct IDs and names, returned a valid 16-bit format
and returned zero bytes on reads. There was no host capture or sound input.

- The game registered all three devices, opening each at 48,000 Hz with one
  channel. The lobby displayed three microphone indicators below **one**
  vocal seat. The session still had four occupied seats and four user IDs.
- On *Yellow Submarine*, the vocal player could choose harmonies or solo,
  then choose one difficulty. Switching to solo and back changed the
  preferred score type between 3 and 4. The track remained 3 and the
  controller family remained 2. Confirming difficulty changed the vocal
  user's ready-to-load flag. Back cleared it.
- After distinct choices for guitar and bass, all four players confirmed
  difficulty. The session reached `game_screen` with the following state.

| Input port | Lobby seat (zero-based) | Role | Controller family | Track | Preferred score type |
|---|---|---|---:|---:|---:|
| 0 | 0 | Guitar | 1 | 2 | 2 |
| 1 | 3 | Bass | 1 | 1 | 1 |
| 2 | 1 | Drums | 0 | 0 | 0 |
| 3 | 2 | Vocals, harmonies | 2 | 3 | 4 |

The UI explicitly requests one to three microphones, one per singer.
Represent the vocal section as one native session member with up to three
microphone assignments. Separate per-singer identities and ready states can
live in the PC lobby. Keep solo/harmonies as a song-dependent choice. The
test establishes admission, mode selection and loading. It says nothing
about pitch tracking, latency, mixing, individual singer scoring or how many
harmony lines each song contains.

## Recommended boundary for the PC lobby

| Responsibility | Owner |
|---|---|
| Physical device identity, connection changes, keyboard and mouse grouping, bindings and glyph source | Rust input layer |
| Participants, cursor positions, role preferences, exclusive reservations and explicit readiness | Rust lobby model |
| Four native seats, joins, session membership, song availability, scoring and loading | Original game |
| Controller families per virtual port, guest messages, verified snapshots and acknowledgment of changes | Edition-specific adapter |
| Existing panel artwork, localization, fonts, animated feedback and difficulty controls | Native UI with new role and ready controls |

### Rules for the first implementation

1. Keep device ID, participant ID, guest port and seat index separate.
   Separate sources before building pad reports. A change of glyph source
   must never transfer a participant.
2. Offer a default based on the joining device. Leave unclaimed devices
   outside the participant list. Allow shared hover or tentative selections.
   Reserve a unique role on confirmation. For simultaneous confirmations
   use deterministic event order, preserve the winner and show the other
   participant the conflict. Never silently switch the winner to bass.
3. Each vocalist needs a distinct input channel and one participant owns
   the vocal menu controls. The section is ready only when its participating
   singers are ready. Only one guest vocal user is submitted.
4. The leader may continue with at least one participant, every participant
   ready, valid bindings and connected sources, no role conflict, and no
   outstanding native session operation. Back releases a reservation before
   leaving. A lost source clears readiness and blocks continuation until
   reconnect, explicit reassignment or departure.
5. Apply the confirmed lineup using native session operations. Validate
   each seat against the expected user and controller family. Reconcile
   failed joins before advancing. After song selection, apply the two
   reserved string parts and verify actual tracks before proceeding to
   difficulty. Preserve song-specific vocal options and the separate
   ready-to-load check. Reopen selection on a mismatch.

### Implementation status

The [Rust lobby model](../crates/band-lobby/README.md) implements device
ownership, selection, reservations and the proposed four-part lineup.
The [pad adapter](../native/desktop_ports.c) reserves guest port zero
for the desktop. The [Rust registry](../crates/input-bridge/src/gamepads.rs)
keeps up to three SDL3 gamepad instances in stable slots, including vibration.
The same open handle supplies the controller family and the input report.
The build links SDL3 statically. If initialization fails, all physical ports
fall back to XInput together. Empty SDL slots never poll a second backend.
The SDK owns
polling and report freshness. In local Quickplay the [stage adapter](../crates/input-bridge/src/menu/guest_ui/stage.rs)
binds the named instrument labels and groups of `matchmaking_screen`.
All four original instrument glyphs stay visible. Their projected transforms
anchor the player markers and pointer targets. The game owns the background,
help bar and no-fail control. Rust adds the localized role names, player
markers and footer commands in a cached transparent layer.

Input polling binds the stage and establishes the initial transforms for
pointer anchors. Seat admission can then restore the old join prompts,
glow groups and instrument glyphs before the next poll. The root
`PanelDir::DrawShowing` callback [prepares the selector](../crates/input-bridge/src/menu/guest_ui/stage/presentation.rs)
after those scripts run and before the game draws any child panels.
It verifies the bound screen, slots and component owners, writes only
changed properties and leaves other directories alone. BandLabel queues
text animations before the draw pass. While the selector owns the four
`slot_instrument_icon.lbl` instances, it declines queued changes to those
labels so the previous seat glyph cannot appear in an intermediate frame.
Seat availability also animates the font size at `BandLabel + 0x18c`.
The selector preserves each label's initial size and calls the native
`SetDisplayText` when the size or glyph changes. This updates the child
`RndText` without taking ownership of its layout.

The native seat script sends the same `button_pulse.tnm animate` command
on join and leave. The first string seat can represent guitar while its
display column represents bass. The [role effects](../crates/input-bridge/src/menu/guest_ui/stage/role_effects.rs)
consume only that command on a validated selector icon. When the session
admits a newly confirmed role, Rust invokes the original
`RndAnimatable::OnAnimate` handler on the corresponding column. The game
still evaluates the authored curve. Canceling clears the glow without
playing the pulse. Restoring a ready lineup shows the glow immediately.

The icon label and `ready_glow.grp` share a parent. Moving the common
pulse pivot preserves their alignment. The draw callback uses the same
confirmed-role snapshot as the background bands to set glow visibility.
Leaving the stage restores the original position and visibility.

The leader owns the shared prompt profile through song and difficulty
selection. The per-seat handedness action uses the confirmed user's device.
When its glyph differs from the shared one, the stage binds the named
`style_icon.lbl` in that seat's panel, saves the label opacity and renders
the corresponding vector in its place. The label transform and camera
provide layout only. Missing or unverified owners retain native rendering.

The selector reads the current language and resolves existing symbols through
the game's locale table. PC-specific messages and missing translations use
the same language in the [supplemental catalog](../crates/input-bridge/src/ui_locale.rs).

### Ready lights

The same `PerformanceRole::ALL` order drives instrument glyphs, names,
markers, the four native background bands and difficulty panels. From the
audience's perspective, bass is on the left, followed by drums, vocals
and guitar. In BLES00532 the scene
camera identifies the owning `BackgroundDir`. The [lighting adapter](../crates/input-bridge/src/menu/guest_ui/stage/lighting.rs)
resolves four pairs of `match_slotNN.trg` and `match_slotNNR.trg`. Each
trigger must reference its matching `match_curvesN.anim` or
`match_curvesNR.anim` in the same directory.

On return from song selection, the game reconstructs the slot panels.
The first seat triggers can run before either screen pointer exposes
the new slots. Seat zero can light the bass column for a guitarist and
the icon animation can change the size captured at panel binding.
During local Quickplay, the [seat effect filter](../crates/input-bridge/src/menu/guest_ui/stage/seat_effects.rs)
checks these early triggers against their current directory. A background
trigger must belong to the complete set of validated pairs. An icon trigger
must belong to a slot containing the matching instrument label. Once bound,
the role dispatcher takes precedence so its own transitions still run.

The seat script sends `stop_animation` to the opposite curve before
starting a trigger. When a seat is reused, that first message can freeze
another role's fade halfway through. The indirect call table therefore
routes both `RndPropAnim::Handle` and `UITrigger::Trigger` through the ABI
adapter. While the selector owns the validated set, it filters the seat
script's stop messages and triggers. Literal scene initialization messages
and unrelated animation commands still reach the game.

For each readiness change, Rust stops the opposite curve of that role
and permits one synchronous call to its native trigger. Nested seat events
remain suppressed during that call.
An unavailable camera or a rejected animation request is retried on the
next poll. Leaving the selector releases any lights it still owns.

The native seats remain responsible for admission. A player in either
string seat who confirms bass lights the leftmost band. Moving the marker
or waiting for admission leaves it off. Cancelling readiness or losing
the device releases that band's light. Each state change starts one
animation. Polling an unchanged lineup never restarts it. The markers and
lighting share the same reconciled session snapshot.

The selector sends only explicit admission, cancellation, start and No Fail
commands to the guest. It consumes raw instrument buttons and neutralizes
stick and pressure channels. Only join and empty-room Back work before
activation. Other screens retain their native input reports.

The [snapshot reader](../crates/input-bridge/src/menu/guest_ui/lobby.rs)
matches the four seat IDs against seven local users. The user ID begins at
`LocalBandUser + 0x160`. The word at `+0x130` follows the seat index.
To identify the port, mirror the lookup at `0x005553c0`. At `0x00cb6050`,
entry `+0x54 + port * 0x68` must point to `LocalBandUser + 0x174` and
byte `+0x348 + port` must be clear. Ambiguous or partial reads are discarded.

### Virtual instrument changes

Moving a marker only changes the draft role. The port advertises the
drum profile after the player confirms drums. Back cancels a pending
join and returns the port to its default profile. This keeps browsing
from repeatedly refreshing seat availability for the whole band.

The game caches eligible users for each matchmaking slot. A virtual
profile switch keeps the controller connected, so the cached offer can
still point at a string seat when the user joins as a drummer. In that
state the session can report a drum track while the difficulty panel
waits indefinitely for a string part.

The [seat adapter](../crates/input-bridge/src/menu/guest_ui/lobby/seat_profiles.rs)
reads the decoded hardware type at `PAD_TABLE + port * 0x68 + 0x5c`.
The desktop and gamepad profiles resolve to type 12 for strings and
14 for drums. After a change, it validates the active local screen and
its slots, then invokes the native `update_all` handler's implementation
at `0x000e76d0`. Calling it from the peripheral query itself is too early.
The previous family remains active until the refresh succeeds.

An early confirmation waits for the matching family and produces one
join pulse. Back or a device change clears that pulse. Local Quickplay
requires native seat 1 for drums, seat 2 for vocals and either 0 or 3 for
strings. These indices are independent of the desktop presentation order.

The [membership adapter](../crates/input-bridge/src/local_lobby.rs)
preserves PC join order and keeps native load readiness separate
from PC confirmation. The `session_busy` handler at `0x000e7c00` checks
`0x0001ed08`. The reader follows the same state check at offset `0x98`
of the object referenced by `0x00bbe228`. States 1, 2 and 4 through 8
suspend roster updates. Set `$env:BAND_LOBBY_TRACE='1'` to log membership
changes and part assignments on stderr without logging guest IDs.

Connected devices start outside the lineup. Only A or Start on a gamepad
and Enter or F1 on the desktop create a draft. A separate confirmation reserves a role and
requests admission. Start requires matching native seats and families
for every participant. The confirmed lineup follows each user ID and
port through song selection. In `qp_seldiff_screen` (vtable `0x00ab9b78`),
the range at `+0x40` contains four panel directories. Only the matching
user's focused `guitar.btn` or `bass.btn` accepts automatic confirmation.
The adapter sets native focus first and observes it on a subsequent poll.
Once the game reports a track, difficulty and Back stay under player control.

The mouse addresses only the confirmed port-zero seat with an assigned
track and a pending difficulty. Its panel also contains the part buttons,
so only `easy.btn`, `medium.btn`, `hard.btn` and `expert.btn` participate
in pointer selection. The panel camera projects the live button transforms
and localized line metrics. Hover changes native focus. A completed click
sends one confirmation through port zero after the game reports the target
as focused. Controller input on another seat leaves that gesture intact.
An invalid lineup, a transition or a locked selection clears the targets.

The [difficulty layout](../crates/input-bridge/src/menu/guest_ui/stage/difficulty.rs)
matches each seat to the confirmed local user ID and port. The assigned
track takes precedence over the reserved role after a manual part change.
The role determines the column before any layout calculation. Each
`slotN` directory must belong to the expected `seldiff_NN.grp` transform
in the same scene. The camera projects the panel onto the column center
saved when the leader continued. The native `all.grp` raises the title and
players together. A temporary tint on the two back cloud materials keeps
the outside labels legible. The game keeps its panel order, controls,
relative spacing and animations. The adapter restores its translations
and any unchanged tints on exit, even if the background outlives the panels.

At 1920 × 1080 a synthetic XInput controller joined first on port 1 in
seat 3. The keyboard joined second on port 0 in seat 0. When the leader
left, the session went through states 1 and 2 before returning to 3.
The seat table briefly cleared. Ignoring those busy states preserved the
keyboard participant. Leaving with Escape then reached state 0. A fresh
join created a new participant.

### Validation and remaining checks

Two runs with a synthetic XInput controller and the desktop reached
difficulty with bass and guitar, then drums and guitar. Verify that
confirming drums selects class 2 and profile `0xbf` before admission.
Also check scored drum hits, physical controller loss, simultaneous
confirmations and a one-microphone song with a three-singer lineup.
Do not change raw user
fields or force readiness to skip a rejected native transition.

### Live vocal input

The local input bridge handles the sixteen audio input and microphone
imports above. Only explicitly selected devices are visible to the game.
The controller assigned to Vocals uses native hardware type 3. The
selector waits for the primary microphone to start and for the controller
profile to propagate before forwarding the join. Continue still requires
native admission in seat 2. That seat can be the only player in the band.

Changing the primary input preserves the participant identity. Removing
the last input releases readiness. Selected devices stay active through
song selection and gameplay when the vocal seat is confirmed. The
capture worker mixes each endpoint to mono, resamples it to 48 kHz and
provides signed big-endian 16-bit samples to the native reader.
