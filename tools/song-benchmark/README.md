# Cold Quickplay benchmarks

Use an isolated profiling build on Windows or Linux. Configure the engine with
`-DBAND_FRAME_PROFILE=ON -DBAND_SONG_BENCHMARK=ON` in its own build directory.
The second option links an isolated Rust archive and instruments the module
dispatch table for the BLES00532 TrackWatcher. Both options are off in
release installers. Keep the profiling engine and module fixed for a suite.

## Native Vulkan on Linux and SteamOS

Build the two tools with `cargo build --release -p song-benchmark`. Use the
profiling engine next to its matching game module, with the same Vulkan
driver, resolution and display settings for both passes. Use a dedicated seed
containing Config, Profiles/profile.json, Saves/dev_hdd0/home and Songs.
Copy only the settings and saves needed to reach Quickplay with default
bindings. The disc and flash arguments point to mounted directories.
Never use the installed user directory as an output or seed.

```sh
export BAND_REQUIRED_PROFILE=low-power
export BAND_TOGGLE_NO_FAIL=1
export BAND_PAIRED=1
run_suite() {
    gamescope --backend headless -W 1920 -H 1080 -w 1920 -h 1080 -r 120 -- \
        "$PWD/target/release/song-benchmark" "$PWD/dist/TheBeatleBand" \
        "$PWD/seed" "$DISC" "$FLASH" "$PWD/$1"
}
run_suite cold
target/release/song-report cold
target/release/song-report cold/warm cold
```

The optional profile guard stops the suite on loss of mains power or a
platform profile change. Remove the STOP file after restoring the original
conditions to resume. Only enable the No Fail toggle when the copied profile
starts with No Fail off. Set BAND_FIRST_ROW to prioritize a verified playable
index from the discovery catalog. Indices vary by library. Each run checks
the actual song symbol at the difficulty screen. The menu driver never
sends system input or plays notes.

Each cold process starts with empty SPIR-V, pipeline recipe and Mesa
directories. Warm runs restore only the corresponding successful trial's
GPU directory and verify song identity. BAND_PAIRED runs each warm trial
immediately after its cold counterpart in the warm subdirectory. Both
share the parent STOP file. Unset BAND_PAIRED to run only cold trials.
OS page caches and the surrounding
compositor remain shared. Keep cold and warm outputs separate. Never mix
different engines, seeds or power settings in the same output.

On Linux, separate bounded streams feed the stdout and stderr log writers.
The supervisor drains both streams before publishing each checkpoint.
Direct writes from the render thread in older trials can stall during
filesystem writeback. Keep the capture method fixed for timing comparisons.
Replaying a log updates the metrics but cannot undo delays during capture.

The log pairs Vulkan work and presentation by monotonic timestamp.
Each interval measures accepted presentations, not panel scanout. CPU
timings for translation, pipeline creation, uploads and synchronization
are diagnostic and may overlap. Scene counters describe producer cadence.
The report records the effective draw limit in `renderer.vulkan_batch_limit`.
The descriptor reuse column shows the fraction of batched material requests
that reused an immutable set. The Vulkan trace samples cumulative counters
every 4096 requests. The report stores the difference between gameplay
snapshots in `vulkan_descriptors` and shows a dash for older traces or
songs with fewer than two comparable samples. A counter reset starts a new
interval. The portable summary CSV stays unchanged.

The resident vertex column uses the same calculation for decoded bytes
across samples taken every 4096 eligible mesh fetches. In
`vulkan_mesh_bytes`, `requests` counts bytes requested from the resident
buffer and `reused` counts bytes served by previously decoded ranges.
Transient vertex uploads, indices and uniforms are excluded.

The fence column counts all intervals with at least 1 ms of cumulative
graphics fence waits, even if the frame met its deadline. Total fence time
also includes shorter waits. These measurements exclude swapchain waits.
The nearest preceding note clock sample locates a spike to about one second.
The report also groups every late interval by the work observed in that
interval. For thresholds and trace correlation see the
[SteamOS diagnostics](../../docs/steamos.md).
Hardware CSV rows sample sysfs once per second, including the current frame,
song clock, AC status, platform profile and available AMD sensors. Empty
sensor fields mean unavailable. A successful playback only proves that
the game reached results with telemetry. Check frame percentiles, intervals
over 16.67 ms, invalid samples and clock drift before judging smoothness.
The mixer is active with silent output. This does not evaluate speaker
quality, physical input latency or the visible Steam session.

## Prepare the Windows seed

Use an empty desktop test profile with the normal module and mounted disc,
a **copy** of the desired autosave, the installed song archives, and a fixed
display configuration. Use default keyboard bindings and a local Quickplay
profile that can finish songs without manual play. Run the profiling engine
once with that profile and empty scratch storage. Wait for the materials
index and interpreter priming before closing at the introduction. Save the
startup log. Check that materials and pipeline failures are zero and the
song count at startup is zero. Never point the seed at a personal profile.

The runner copies only the initial shader bytecode, material index and
device library from scratch storage. Each song gets a separate guest save,
desktop configuration, game content snapshot and working directory. No
song recipes, textures or live driver library changes cross trials.
OS file caches and the GPU driver's own caches can still be warm.
Driver, build, graphics settings, disc, library or profile changes require
a new seed and output directory.

## Run on Windows

PowerShell 7 and Robocopy must be available. The five arguments identify the
profiling engine, seed, mounted game root, guest flash and new output folder.

```powershell
cargo build --release -p song-benchmark
Start-Process -WindowStyle Hidden -FilePath .\target\release\song-benchmark.exe -ArgumentList 'local/bench/engine.exe local/bench/seed local/bles00532/disc local/bles00532/flash local/bench/run' -RedirectStandardOutput local/bench/run.log -RedirectStandardError local/bench/errors.log
```

The supervisor first walks the actual Quickplay list. It excludes native
section and action tokens, then runs one hidden, muted process at a time.
Only the diagnostic build accepts the test menu commands. The mixer still
runs. The song symbol is verified at difficulty selection. There is no note
autoplay. Navigation errors, crashes, duplicate symbols and stalled song
clocks are failures. A result screen is required for success.

Once the runner has created `catalog.json`, start the optional reporter.

```powershell
Start-Process -WindowStyle Hidden -FilePath .\target\release\song-report.exe -ArgumentList 'local/bench/run'
```

The reporter reads the local checkpoints every ten seconds. Open
`report.html` after discovery to see the current song and the slowest
frames. It stops refreshing after the supervisor releases its lock. Run
the reporter again after resuming the benchmark. No web server is required.

Use `song-report OUTPUT BASELINE` to compare a new run with a completed
suite or a live paired run. The reporter refreshes both CSV files together.
It matches unique completed song symbols across both runs, even when the
catalog order changes. The totals cover only the matched songs. Compare
the same display settings, hardware and cache policy across runs.

On Vulkan, live misses count newly created pipeline variants during play.
On DirectX, live misses count lookups that missed the draw cache. They include
prewarmed pipelines that still need a live binding. The comparison also
reads each row's JSON to show the measured PSO creation time within the
worst frame. Missing or inconsistent peak details appear as a dash.

Read `active.txt` and the current trial's `progress.txt` for live progress.
Create a file named `STOP` in the output directory to interrupt the suite.
After the supervisor exits, remove that file and run the same command to
retry failed or unfinished rows. The output directory has an exclusive lock.
Do not change the seed or profile between attempts.

### Optional Windows guitar trial

Use a separate output folder and the profiling engine above. Pass both
variables to the supervisor through PowerShell's `Start-Process -Environment`
so they only affect the test process and its children.

```powershell
$trial = @{ BAND_VIRTUAL_GUITARS = 'live'; BAND_GUITAR_TRIAL = '1' }
```

Choose one of `rock-band`, `les-paul`, `world-tour`, `gh5` (alias
`guitar-hero`), `live`, `mustang` or `squier`. The scripted sweep uses
the main fret bank. For the secondary controls, see the
[virtual guitar bindings](../../docs/controls.md#testing-with-virtual-guitars-on-windows).
The supervisor sets `BAND_BENCHMARK=1` and an isolated `BAND_USER_ROOT`.
The first virtual port joins with its green fret. During gameplay it cycles
through the five colors every 180 ms, alternating directions or picking
successive Pro strings. The sweep uses elapsed time alone. Live tests cycle
through the three lower positions and the first two upper positions.
Use single songs. A setlist can change songs without
leaving the gameplay screen. Use Easy or a test profile with No Fail enabled.

#### Licensed guitar accessory check

Use a Windows diagnostic build with `BAND_BENCHMARK=1`,
`BAND_GUITAR_TRIAL=1` and an absolute, disposable `BAND_USER_ROOT`.
Create an empty `guitar-effects.fixture` file in that root. Run each case
separately on guitar in Quickplay with the same song and difficulty.

To test a return to the song list before starting the song, send
`guitar-back` in `benchmark.keys` at difficulty selection. If the game
returns to part selection, send it again. At `setlist_warning_screen`
select Yes with `up guitar-confirm` to discard the test setlist. Wait
for `song_select_screen` before using `guitar-confirm` to reselect the
song. These commands use the first receiver's red and green frets,
including the Live layout. Require a second `qp_seldiff_screen` entry
before accepting a result.

| BAND_VIRTUAL_GUITARS | BAND_GUITAR_EFFECTS | Expected gesture |
| --- | --- | --- |
| rock-band | control | Two pickup sweeps, no activation input |
| rock-band | tilt | Two pickup sweeps and R1 |
| gh5 | tilt | Accelerometer converted to R1 |
| gh5 | pedal | Pedal converted to Select |

The test supplies 65% energy at 9 seconds if the validated local player
is below half and inactive. At 11.5 seconds it holds the requested gesture
for 1.4 seconds. It never writes activation, FX, note or scoring state.
This run cannot establish a score or verify earning energy from phrases.
Remove the marker after testing. Do not use personal saves.

Compare `guitar-pad` with `guitar-fx` in the benchmark log. A successful
activation needs a transition to active after the input, falling energy
and a return to inactive. The control must remain inactive. Compare
the five pickup positions at 4–8 and 13–17 seconds with the game's
selector and processor. Check `guitar-mode` for the mode's own setting.
A missing processor or a changing pad value alone cannot establish an
audible effect. The accessory check does not request an audio recording.
Check `has_directory` throughout activation. A null resource directory
prevents the native player from resolving its first effect send.

Run the Rock Band tilt trial twice on the same profile, first with
**Game Settings → Guitar Effects** off and then on. Preserve the other
keys if editing `Config/game.json` between runs. With `guitar_effects`
enabled, expect `disable_guitar_fx=false`, switch values 0 through 4 and
presets 3 through -1. Allow the native player poll to consume a switch
change before comparing its preset. The gain and reverb flags should
follow activation in this trial. With the option off, the original
Quickplay mode should report a missing processor.

#### Paired guitar mix measurements

Use the Windows diagnostic build and the disposable accessory fixture
above. Enable Guitar Effects and No Fail. Choose the same Rock Band
receiver, role, song and difficulty in every run. Keep audio levels fixed.
The normal benchmark never requests a recording. Only use the following
additional settings in a local test profile with audio you can analyze.

1. In the test process set `PS3_MUTE=1` (silent WASAPI output),
   `BAND_PIPELINE_TRACE=1` and `AUDIO_WAV` to the absolute path of
   `mix.f32` in an empty ignored run directory. Redirect the game's
   standard error to `stderr.log` there. The SDK writes raw interleaved
   48 kHz stereo floats before device mute. Never share these files.
2. Set `BAND_VIRTUAL_GUITARS=rock-band`. Run `BAND_GUITAR_EFFECTS=mix-bypass`
   and `mix-sweep` twice each in separate directories, one at a time.
   Stop after 22 seconds of song time. These modes omit automatic strums
   and use the native mixer to keep the test player's track audible
   through misses. The fixture restores the previous track flag at 20 s.
   The game handles tilt and Beatlemania. Only the sweep moves the pickup.
3. Check `fx-catalog` for the PS3 bank names and `fx-bank` for the
   selected player's configuration, pending loader and directory at
   entry. The catalog check requires the known mixer and in-game banks.
   An unavailable catalog leaves bank availability unknown. A preset
   mask of 15 means all four trigger names were found, while `None`
   means the directory could not be inspected. Neither proves routing.
4. Compare the two bypass runs, the two sweeps, and each bypass against
   each sweep. Run the command below with the desired pair of directories.
   Remove the marker, unset the process overrides and delete temporary
   audio captures after measuring.

~~~powershell
cargo run --release -p song-benchmark --bin compare-guitar-mix -- `
    local/mix/bypass-a local/mix/sweep-a
~~~

The tool verifies the song, track override, selector, processor and
activation. It also reports the observed directory state for each run.
Missing banks are useful negative controls. Treat any changes in those
runs as baseline variation. Each row gives medians of 100 ms stereo windows starting
300 ms after a gesture and ending 200 ms before the next. The note
clock gives an initial offset. Correlation refines alignment within
100 ms in either direction. `rms` is reference dBFS, `residual` is
difference energy in dB relative to that reference, and `delta` is
the change in level in dB. `tone` reports the standard deviation of
gain changes across seven octave bands from 125 Hz to 8 kHz. `corr`
is normalized waveform correlation. `lag_span` is the range of best
offsets in stereo frames. A large span or low correlation can indicate
different crowd samples or timing. A change must exceed repeat-run
variation to support attributing it to a preset. These are full-mix
measurements and cannot by themselves establish perceived sound quality.

Check `metrics.guitar` for the receiver model and sent and decoded strums.
The runner waits for both results and matching nonzero counters. To inspect
a saved run, use `song-benchmark --replay PATH_TO_STDERR_LOG`. A replay
requires final counters once it sees a guitar sweep. Existing logs without
a sweep remain readable. Inspect the game's results screen separately for
points, accuracy and streak. The runner normally closes the game on reaching
results. For visual review keep the profiling host open until the results
animation finishes and capture the rendered frame. A sweep can miss notes
even with perfect input delivery. Keep it out of performance baselines.

### Windows guitar setup review

Run the profiling host with `BAND_BENCHMARK=1` and an isolated user root.
Leave `BAND_VIRTUAL_GUITARS` unset for this trial. The raw SDL fixture has
no preassigned player port or five-fret layout. Only the profiling host
accepts these commands. They never send input to other programs.

In Control Settings, open Guitar and send one connection command through
`benchmark.keys` in the play directory. Each model has a distinct SDL GUID.
Use `usb-disconnect` before switching. The following indices describe the
synthetic hardware. The game must learn them from scratch.

| Command | Fret buttons (green to orange) | Strum up / down | Whammy (rest to full) |
| --- | --- | --- | --- |
| `usb-connect` | 4, 0, 2, 1, 3 | Hat 0 | Axis 0, 0 to 32767 |
| `usb-connect-buttons` | 0, 1, 2, 3, 4 | Buttons 7 / 5 | Axis 1, 32767 to -32768 |
| `usb-connect-axis` | 6, 4, 2, 0, 7 | Axis 0, -32768 / 32767 | Axis 2, -32768 to 32767 |
| `usb-connect-reverse` | 9, 3, 11, 5, 2 | Axis 3, 24000 / -18000 | Axis 0, 12000 to -12000 |

Select the connected guitar and choose **Map Controls**. Send the following
batches separately, waiting for each sequence to finish before sending the next.

~~~text
usb-green usb-red usb-yellow usb-blue usb-orange
usb-up usb-down usb-start usb-select usb-whammy
~~~

Check the summary against the selected row before confirming. Save, detach
with `usb-disconnect` and reconnect to check persistence. Repeat a fret
during capture to test duplicate handling. Use `back` to cancel an edit.

### Full song with the saved generic profile

Restart the profiling host with the same isolated user root, `BAND_BENCHMARK=1`
and `BAND_GUITAR_TRIAL=1`. Keep `BAND_VIRTUAL_GUITARS` unset. Use the manual
`benchmark.keys` channel and wait for each screen to finish loading.

1. Repeat the same connection command at the main menu. Check for a `[guitar]` record with
   a five-fret profile. An unmapped device has no guitar port.
2. Use `usb-green` to enter local Quickplay, join and confirm guitar.
   Use `usb-select` to enable No Fail if needed and `usb-start` to continue.
3. Use `usb-down` or `usb-up` to select a song. Confirm the song and Easy
   difficulty with `usb-green`. The game clock drives the same timed sweep
   as the receiver trial through the selected SDL controls.
4. Wait for results and the `guitar-end` record. Capture the score after
   its animation. Check the log with `song-benchmark --replay PATH_TO_STDERR_LOG`.

A passing GenericUSB replay requires a saved profile for the same SDL instance,
equal nonzero strum counts and no button, direction or whammy mismatches on
fresh reads. New trials check five whammy levels (0, 64, 128, 192 and 255)
with one unit of rounding tolerance. The summary records the layout and
coverage in `metrics.guitar.usb`. Older logs lack this field.
The sweep never consults the song chart. Its hit percentage is not a measure of
input delivery. Leave frame dumping off when comparing counts. Capturing a frame
can stall polling longer than the 60 ms strum window. A skipped window reduces
the number of strums sent, whereas a lost input reduces the number received.

### Short MIDI drum check on Windows

Use a diagnostic build with the `song-benchmark` feature and a disposable
`BAND_USER_ROOT`. Create an empty `drums.fixture` in that directory. Set
`BAND_BENCHMARK=1` and `BAND_DRUM_TRIAL=1` only for this launch. Join
Local Quickplay as drums on desktop port zero and select a marked disc
song such as Yellow Submarine. Leave the pads idle.

The probe simulates an incorrect surface on the first eligible single
note and the correct one on the next. Check `drum-probe` for a rejected
then forwarded hit and `drum-result` for a native miss then hit. A missing
result is inconclusive. Repeat with `BAND_DRUM_TOMS_ONLY=1` to wait for
two single tom notes and check the opposite direction. Enable No Fail
when waiting for a later passage. Remove the fixture after testing.

### Visual Beatlemania check on Windows

With the same disposable fixture, set `BAND_DRUM_BEATLEMANIA=1` to replace
the two-strike check with emulated drum input. Use a single local player
on port zero. The trial follows the validated note window and attempts
the optional green crash at the end of a fill when the meter is ready.
The game controls judgments, energy and deployment. Short visual checks
cannot establish a final score. Frame capture affects performance.

Capture Yellow Submarine on Easy with the default deployment timing.
Repeat with `BAND_DRUM_DEPLOY_AFTER_MS=55000` to save energy for the
tom section. Match captures to `drum-fx` records by the song clock.
`active=true` identifies actual deployment. `phrase` and `surfaces` are
bit masks for phrase heads and all visible tracked heads respectively
(1 cymbal, 2 tom, 4 red pad). A white head alone does not imply deployment.
Treat missing telemetry as inconclusive. Remove the fixture after testing.
This short diagnostic is separate from full-song performance runs.

### Paired Quickplay drum scoring check

Use the same fixture, song, difficulty, settings and diagnostic host for both
runs. In the drum list, select the individual Yellow Submarine row on Easy.
Selecting the section header starts a setlist with an intermediate score.

1. Set `BAND_DRUM_DEPLOY_AFTER_MS=300000` to postpone the optional crash
   beyond this song. Verify zero deployments in the recorded meter.
2. Repeat with `BAND_DRUM_DEPLOY_AFTER_MS=55000` to include the tom passage.
3. In each run, wait for `coop_endgame_screen` and the end of the points
   animation. Record points, percentage and best streak from the game.
   Save the log and run `song-benchmark.exe --replay PATH_TO_STDERR_LOG`.

Compare `metrics.drums` only for completed runs with the same song symbol,
no invalid drum samples and coverage of both toms and cymbals. Check the
best streak even when both runs show 100%. The game can offer different
numbers of scoring notes around optional fills. Report any difference in
streak separately from the multiplier bonus. The strike counts describe
input before judgment. An optional crash can add a cymbal strike without
adding a chart note.
`meter.deployments` counts transitions into the native active state.
`meter.strikes_while_active` counts subsequent strikes until deactivation.
An absent meter is inconclusive. The replay never derives points from
input counts. Remove the fixture after testing.

### Rock Band drum receiver trials

Use the same disposable Windows profile, sentinel and automated player as
for the paired MIDI run. Select one receiver per launch with
`BAND_VIRTUAL_DRUMS=rb1`, `rb2` or `pro`. Leave the variable unset for
the MIDI control. Choose a marked disc song and use the same difficulty
and deployment delay for all runs.

Check the receiver name at startup and the verified track in the log.
Classic profiles should report three false pairing flags, zero cymbals
and zero switches. Pro should report three true flags and keep the
surface-specific notes. The two-note wrong-surface probe requires Pro.
Use the full automated player for classic kits.

Each USB `drum-strike` reports the decoded contact instead of a MIDI
channel. The normalized pressure range is 0–255. The first kit and
pedals have no measured pressure and use 255 as a diagnostic default.
Compare contact counts, delivery mismatches, misses, streak and accuracy.
Points can vary at the boundaries of Beatlemania even on a full streak.

### Guitar Hero receiver trials

Use the same isolated profile and drum trial flags. Set
`BAND_VIRTUAL_DRUMS=world-tour` or `warriors-of-rock` for PS3 packets,
or `gh-xbox360` for the extended Xbox 360 gamepad report. The profiles
use the same [five-surface mapping](../../docs/controls.md#virtual-guitar-hero-drums-on-windows)
as manual input.

Select Come Together on Expert for frequent orange and green switches.
Check `paired=[false, false, true]` on the verified drum track. A
`contact=OrangeCymbal` event must reach `surface=GreenCymbal`. A
`contact=GreenTom` event must reach `surface=GreenTom`. Yellow always
uses the yellow cymbal and blue always uses the blue tom. Physical
velocities are seven-bit values. The switch counts cover only the
paired green lane and exclude optional activation crashes.

### Expert drum coverage

Use the same Windows fixture and select Expert. Use Good Morning Good
Morning for rapid hand patterns and triple hits, and I Feel Fine for
same-color tom and cymbal switches. Confirm the song symbol and read
the difficulty from the final results. List order depends on the
instrument, sorting and installed songs.

By default the trial keeps one MIDI kit on channel 10. It decodes each contact and
polls once for all contacts at the same chart tick. Adjacent ticks stay
separate. The game still evaluates the timing of the resulting buttons.
The trial never changes the score, energy or native judgment flags.

For scoring runs, leave frame dumping disabled during playable notes.
Continuous 1080p capture introduced long frames in the Windows trials.
Record the results screen separately or defer captures until the last
note has passed. Use separate runs to inspect track visuals.

The emulated kit aims for the nearest poll at 60 Hz (up to 8 ms early)
and accepts an unresolved entry up to 85 ms late after a stall. These
limits apply only to the test player. Each `drum-miss` reports the time
the judgment was observed. When `submitted=true`, `offset_ms` gives the
scheduled input time relative to the note. Negative values mean early.
Submission does not guarantee delivery or a successful judgment.

When the host announces `drum-coverage-start`, the replay requires both
the results screen and the final `drum-coverage` record. Older logs can
lack `metrics.drums.coverage`. An absent record is not zero coverage.

| Field | Meaning |
| --- | --- |
| `groups` | Distinct chart groups scheduled before optional crashes |
| `chords`, `triples` | Groups with at least two or at least three contacts, including kick |
| `fast_runs`, `longest` | Runs of at least four hand groups with adjacent gaps at most 125 ms, and longest hand sequence in groups. Kick alone does not extend a run. |
| `switches`, `close_switches` | Tom to cymbal or the reverse within one lane, and the subset separated by at most 250 ms |
| `mismatched_polls` | Reports whose decoded buttons differed from the submitted contacts, including delayed reports |
| `observed_hits`, `observed_misses` | Native gem entries observed with a terminal flag, counted once per index |

The gap thresholds are test definitions. A fast run can cross pads and
does not imply an authored roll marker. Native entries can leave the
visible window between polls. Use the final game results for accuracy
and streak, even if every observed judgment is a hit.

## Interpret results

`summary.csv` contains one row per attempted song. The corresponding JSON
records the worst twenty intervals and their CPU-side shader, pipeline,
texture, presentation and fence timings. The song timestamp is the latest
sample of the note clock, with about one second of uncertainty. Keep
`stderr.log` for per-frame diagnostics and startup timings. The benchmark
uses host frame intervals including entry and exit. These do not measure
monitor scanout or audible latency. Recheck spikes on an idle system before
attributing them to a specific scene.

Completion only verifies the route to the results screen. The report flags
completed songs with intervals above 50 or 100 ms separately. Compare
`metrics.renderer` in the JSON before interpreting a replay. It records
Vulkan startup recipe counts or DirectX provider support, the warmup and
active modes, HDR, fullscreen, VSync and
driver cache hits. Missing fields in older logs remain unknown. A late
capability probe cannot establish which mode was prepared.

To validate a saved trace without relaunching the game, run
`song-benchmark.exe --replay PATH_TO_TRIAL_STDERR_LOG`. This prints a JSON
report to standard output. A valid trial must have a selected song row, a
stable song symbol, gameplay timing samples and the native Quickplay
`coop_endgame_screen`. A pause, failure, missing song clock or truncated
log cannot be counted as a completed song.
