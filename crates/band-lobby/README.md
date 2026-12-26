# Local band lobby

This crate owns the rules of one local lobby. The caller provides ordered
input samples, device connection events and the current session status.
It runs without a window, an audio device, guest memory or a save file.
The Windows input bridge uses this model for local Quickplay selection,
reservations and readiness. The game still owns session admission,
song availability and difficulty.

## Two players want guitar

The first confirmation reserves guitar. The other participant stays on
guitar until they choose another part. This example is also a Rust doc test.

```rust
use band_lobby::{
    BandLobby, ControlDevice, DeviceId, DeviceKind, Direction,
    LobbyError, PerformanceRole, SessionStatus,
};
use PerformanceRole::{Guitar, Bass};

let mut lobby = BandLobby::default();
let desktop = DeviceId(10);
let pad = DeviceId(2);
lobby.connect_controller(ControlDevice::new(desktop, DeviceKind::KeyboardMouse, [Guitar, Bass]));
lobby.connect_controller(ControlDevice::new(pad, DeviceKind::Gamepad, [Guitar, Bass]));

let host = lobby.join(desktop)?;
let guest = lobby.join(pad)?;
lobby.confirm(guest)?;
assert_eq!(lobby.confirm(host), Err(LobbyError::RoleFull(Guitar)));
for _ in 0..3 {
    lobby.move_selection(host, Direction::Left)?;
}
lobby.confirm(host)?;

let lineup = lobby.request_start(host, SessionStatus::Idle)?;
assert_eq!(lineup.guitar.map(|player| player.controls), Some(pad));
assert_eq!(lineup.bass.map(|player| player.controls), Some(desktop));
# Ok::<(), LobbyError>(())
```

## Input contract

- Assign a stable ID to each independently controlled source. Group the
  keyboard and mouse under one ID. Assign distinct IDs to identical gamepads.
  A device's kind suggests guitar or drums. Its supplied bindings determine
  which roles it can confirm. Only joined participants affect readiness.
- Call `update_buttons` once per sample, including releases. The first
  Confirm joins. A new press reserves the selected role. Back releases
  readiness, then leaves on a separate press. Left and right stop at the
  outer columns. Use `adjacent` for the available directions and `select`
  for direct pointer selection.
  Route each gesture through one path only.
- Submit simultaneous events in a stable order. The first successful
  confirmation wins. A rejected press must be released before retrying.
  The UI can query `can_confirm` and `reservations` to explain conflicts.
- A lost controller or mic clears readiness and releases the role. The
  participant keeps their identity, selection and source assignment.
  Reconnecting needs a fresh confirmation. An explicit reassignment can
  replace a missing device. A participant who leaves frees their sources.
- The earliest joined participant with controls hosts the lobby. Request
  Start only after processing the current input batch. A busy native
  session or any unresolved participant blocks the request. The returned
  lineup is valid for that attempt only. The adapter must check actual
  native assignments before continuing to difficulty.

## Vocals

Use `assign_microphone` for a participant who selected vocals, and
`join_singer` for an additional singer sharing the vocal menu. Each singer
needs an exclusive endpoint and channel pair. Use their participant ID
to confirm or cancel individually. Up to three singers share a single
vocal section. Its earliest joined vocalist with controls owns the vocal
menu. Without a vocal controller the lineup cannot start. Solo, harmonies
and difficulty remain song-specific choices.

Run `cargo test -p band-lobby` from the workspace root. The integration
tests exercise input edges, contention, reconnects and the six-person
lineup. They use synthetic bindings and microphone channels.
