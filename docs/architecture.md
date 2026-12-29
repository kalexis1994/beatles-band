# Architecture decision · Static recompilation with selective replacements

The target is a Windows x64 executable that uses local PS3 data and runs
independently of RPCS3. Game logic is compiled ahead of time. The runtime still
needs services equivalent to PS3 memory, threading, graphics, audio and input.

## Windows distribution boundary

The [development installer](windows-installer.md#first-local-build) can build
one edition on the user's PC. It requires a readable, matching ELF on the
first run. Selecting just an ISO in the UI is possible when setup discovers
a separate ELF or an existing module. A clean account with only the retail
image cannot run this build.

| Component | Responsibility | Required input |
| --- | --- | --- |
| Windows CI | Compile the host, update helper and setup actions | Public source, SDK and synthetic ABI fixture |
| Local builder | Translate PPU functions, generate SPU workloads and link the module | Verified ELF, disc archive and native compiler tools |
| Host startup | Load the v1 API, bind guest memory and register the dispatch table | Compatible local DLL |
| Disc boot | Initialize globals, relative switch tables and the entry descriptor | Edition-specific resource in the DLL |
| Main menu | Navigate the original screen and attach Rust controls | Running guest UI and its component directory |

The current translation produces 49,154 functions including helpers. The
SPU pipeline registers 13 images from the executable and disc archive.
These are build counts. They do not measure how many functions execute
before the first menu or how much work an independent implementation needs.

### Dependency inventory for one playable song

| Area | Already available in the host | Dependency to isolate or replace |
| --- | --- | --- |
| Disc and song list | `game-setup` verifies regional archives. `song-library` catalogs imported packs. | Read the supported disc's song catalog without the original content scan. A visible song title alone does not verify audio or chart availability. |
| Controls and roles | `band-lobby` tracks participants, devices and roles. `input-bridge` handles bindings. | Feed timestamped fret and strum events into an independent session instead of a guest pad read. |
| Menus | Rust handles preferences, localization and pointer interactions. | The current adapters still call guest UI methods. Start the test session directly, without requiring those screens. |
| Audio and timing | Host device selection, microphone capture, mixer services and frame pacing are implemented. | Verify a readable audio source and track the output sample position independently of the guest mixer and display clock. |
| Notes and score | Rust controls the timing of some visual effects, including sustain fades. | Establish a chart timeline, note judgment, sustain scoring and completion rules. Test them against deterministic input and clock fixtures. |
| Rendering | The host translates RSX commands, compiles shaders and presents frames. | Render a minimal track without guest draw submission. Venue rendering can be evaluated separately. |

The first decision is asset availability. Inventory one track's metadata,
timing, chart and audio on the supplied media. Record each as readable,
unavailable or unverified. Avoid extrapolating from the archive manifest
or from a successful run with the generated module.

### Decision point for an ISO-only public release

Keep the current build as a development reference. Treat the generated DLL,
the startup tables and the ELF as private inputs. Distribution of a game
module would require a separate rights review.

An independent implementation needs a playable feasibility test before a
larger rewrite. Start with one local track and a single instrument. Verify
that the program can locate the required readable assets, list the track,
play synchronized audio, process input and compute a score without loading
the guest module. Use synthetic fixtures for automated tests. Record any
unavailable inputs before expanding the scope to menus, venues and effects.
The test environment must have no ELF, generated game code, module receipt
or development cache. This test remains a proposal.

## Alternatives

| Approach | Result | Cost and selection criteria |
|---|---|---|
| Full decompilation | Readable source and detailed engine control | Requires reconstructing types, classes and behavior as well as porting the platform. Useful for maintaining the entire engine. |
| Static recompilation | x64 machine code generated from console instructions | Enables early startup testing. Preserves PS3 memory conventions and requires indirect calls, SPU tasks and system services. |
| Recompilation with selective replacements | A native executable with editable PC modules | Preferred. Replace subsystems where tests identify compatibility, latency or maintenance problems. |
| RPCS3 | A runtime reference if this edition works on the host | Useful for comparing timing and captures. The standalone executable must run without it. |

Decompilation recovers readable code. Native execution depends on how that
code is compiled and run. A native build can precede full decompilation.
The [Rock Band 3 project](https://rb3dx.milohax.org/decomp/) discusses the
time investment and the choice of Wii due to optimizations in other editions.
The optimizations applied to this edition remain to be determined.

## Evidence from this disc

The EBOOT.BIN SELF container is 12,261,632 bytes. Its big-endian ELF64 header
reports PPC64, eight program headers and two file-backed PT_LOAD segments.
The `e_entry` value (0xb345b8) falls inside the data segment. The supplied
ELF resolves that descriptor to 0x10230 with TOC 0xba5f00.

Both ReXGlue manifests target the Xbox 360 default.xex. Their latency tests,
peripheral mappings, calibration and frame pacing are useful references.
Treat addresses, patches, shaders and binaries as platform-specific.
The [TBRBRecomp audio measurements](https://github.com/ElGuslml/TBRBRecomp/blob/53e7c03909c46fb897370009d30076ee714dae28/docs/audio-latency.md)
apply to Rock Band 2.

## Staged feasibility tests

1. **Code input.** The [ps3recomp PPU workflow](https://github.com/sp00nznet/ps3recomp/blob/e85647a33ce5f9391788f0e3f52ab395a7fe6a89/docs/PPU_RECOMP.md)
   produced an initial x64 build from the supplied ELF. Review the
   [results and limitations](feasibility.md) before evaluating execution.
2. **Minimal startup.** Build with clang-cl and run on Windows through the
   first read of main_ps3.hdr. Record the first missing dependency. Prioritize
   blocking SPU tasks. Track which functions run through ahead-of-time
   translation, interpretation or replacements.
3. **Menu.** Test RSX to D3D12 translation and keyboard input. Verify the
   menu responds and accepts selections. Evaluate another backend if a
   reproducible issue warrants it.
4. **One song on guitar.** Use a monotonic clock to record sample progress,
   input and frame presentation. Measure initial offset, jitter and end-of-song
   drift at 60 FPS and another frame cap. Repeat after pausing and resuming.
   Calibrate fixed offsets and correct clock drift at the source. Verify
   notes, scoring and song completion.
5. **PC integration.** Test real instruments and WASAPI output latency.
   Vocal capture needs both audio input discovery and raw microphone services. The
   [referenced implementation](https://github.com/sp00nznet/ps3recomp/blob/e85647a33ce5f9391788f0e3f52ab395a7fe6a89/libs/audio/cellMic.c)
   always reports a missing microphone. The [lobby study](local-quickplay-lobby.md#microphone-service-boundary)
   identifies the missing services.

When failures cluster in one library, reconstruct its interface in Rust and
test against observed behavior. If missing indirect functions or essential SPU
jobs affect the entire engine, reassess costs before expanding decompilation.
Keep replacements outside generated code so translation is repeatable.

## Desktop instruments

Rust keeps the player's instrument separate from the device that last
supplied input. Port zero retains the SDK's connection state. For a standard
connected pad, the peripheral adapter supplies the configured class and
profile. On BLES00532 the lookup at `0x00563300` uses the table at
`0x00a1c814` to identify class 1 and profile `0x7fff` as type 12
(`ps3_rb2_guitar`). The game handles joining, instrument selection and scoring.
See the [local Quickplay lobby study](local-quickplay-lobby.md) for the
difference between a seat, a controller family and a musical role.

The active BandUI screen determines which bindings are live. Only
`game_screen` enables the guitar actions. Each desktop binding resolves to a
logical action before the instrument translates it to a pad button. Changing
contexts cancels pending clicks and releases desktop buttons so a held fret
cannot select an option in the pause menu.

## Desktop UI

The game owns scene drawing, assets, transitions, scripts and action semantics.
Rust reads the active panel into an owned layout, resolves pointer events and
requests focus, scrolling or activation. Only the guest adapter knows the
memory layout and PPU entry points for this edition. The native callback runs
each request on the polling PPU thread after releasing the input lock.
See [controls](controls.md) for supported components and cancellation rules.

## Local results

See the [European edition and Clang report](feasibility.md). Earlier MSVC
checks passed 1,533 PPU instruction cases and seven function replacement
tests. Clang passes all 15 original SPU tests. Keep check_spu.py for MSYS2 GCC.
