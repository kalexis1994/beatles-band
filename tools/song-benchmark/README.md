# Cold Quickplay benchmarks

Use an isolated Windows profiling build. Configure the engine with
`-DBAND_FRAME_PROFILE=ON -DBAND_SONG_BENCHMARK=ON` in its own build directory.
The second option links an isolated Rust archive and instruments the module
dispatch table for the BLES00532 TrackWatcher. Both options are off in
release installers. Keep the profiling engine and module fixed for a suite.

## Prepare the seed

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
suite. The reporter reads the baseline directory's `summary.csv` once.
It matches unique completed song symbols across both runs, even when the
catalog order changes. The totals cover only the matched songs. Compare
the same display settings, hardware and cache policy across runs.

Live misses count lookups that missed the draw cache. They include
prewarmed pipelines that still need a live binding. The comparison also
reads each row's JSON to show the measured PSO creation time within the
worst frame. Missing or inconsistent peak details appear as a dash.

Read `active.txt` and the current trial's `progress.txt` for live progress.
Create a file named `STOP` in the output directory to interrupt the suite.
After the supervisor exits, remove that file and run the same command to
retry failed or unfinished rows. The output directory has an exclusive lock.
Do not change the seed or profile between attempts.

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
provider support, the warmup and active modes, HDR, fullscreen, VSync and
driver cache hits. Missing fields in older logs remain unknown. A late
capability probe cannot establish which mode was prepared.

To validate a saved trace without relaunching the game, run
`song-benchmark.exe --replay PATH_TO_TRIAL_STDERR_LOG`. This prints a JSON
report to standard output. A valid trial must have a selected song row, a
stable song symbol, gameplay timing samples and the native Quickplay
`coop_endgame_screen`. A pause, failure, missing song clock or truncated
log cannot be counted as a completed song.
