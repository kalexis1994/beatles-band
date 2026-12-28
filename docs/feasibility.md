# Feasibility report · BLES00532

**PS3Recomp e85647a translated, compiled and linked the supplied ELF for
Windows x64.** The optimized version plays the intro with video. The SELF
container on the ISO remains the metadata reference. The ELF is a separate input.

## Disc measurements

| Field | Value | Interpretation |
|---|---|---|
| Identifier | BLES00532, APP_VER 01.00 | European PS3 edition |
| Format | SELF with ELF64, big-endian PowerPC | Expected PPU architecture |
| Structure | 8 program headers and 36 sections | 7 sections marked executable |
| File-backed loads | 11,140,064 and 1,105,536 bytes | Both marked request_encryption = 1 |
| Entry | 0xB345B8 | 16 bytes into section 27 |
| Section 27 | 0xB345A8, 432,472 bytes | Candidate function descriptor table (OPD) |
| Symbols | No SYMTAB or DYNSYM tables | Function names unavailable through these tables |
| Thread-local storage (TLS) | 8 initial bytes, 348 in memory | Check initialization at startup |
| PRX parameters | PT_PROC_PRX_PARAM present | 250 imports from 21 libraries |

The [SELF format description](https://www.psdevwiki.com/ps3/SELF#Segment_Extended_Header)
defines the encryption flag. Inspection uses the physical section positions
declared by SELF and checks the entry against the header readers and
[PS3Recomp's find_opd](https://github.com/sp00nznet/ps3recomp/blob/e85647a33ce5f9391788f0e3f52ab395a7fe6a89/tools/ppu_loader.py).
All eight program headers and 36 section headers in the supplied ELF match
the SELF headers byte for byte. This confirms structural agreement only.

## ELF analysis and trial build

The loader resolved descriptor 0xB345B8 to code address 0x10230 with TOC
0xBA5F00. It read 54,059 OPD descriptors with 36,348 distinct targets.
The translator identified 12,554 additional functions heuristically,
added 250 PS3 service bridges and two internal entry points. The total
of 49,154 generated functions includes these helpers.

Translation generated 65 PPU C++ files and registered the 12 static SPU
images found in the ELF. The game may request other jobs at runtime.

A static comparison of import identifiers against the generated HLE table
and registrations in ppu_fs.cpp and ppu_sysprx.cpp found 198 of 250.
The remaining 52 need review. A registration may still be a stub.

| Library | Registrations found | Imports |
|---|---:|---:|
| cellAudio | 6 | 6 |
| cellSpurs | 22 | 22 |
| sys_fs | 18 | 18 |
| cellGcmSys | 17 | 18 |
| cellMic | 8 | 12 |
| cellUsbd | 4 | 10 |

The generated code contains 3,198 .word TODO markers across 168 functions.
Some may represent data between instructions. Check executed paths before
classifying them as translation errors.

### Reproduce the local build

Use an x64 Visual Studio developer shell with Clang, Ninja, CMake and the
project's Python environment. Run PowerShell at the repository root.
The exclusive code limit 0xA142F0 is the end of the last executable section
in this edition. Review it if the image changes.

~~~powershell
$env:Path = "$PWD\local\llvm-22\bin;$PWD\.venv\Scripts;$env:Path"
$sdk = "$PWD/references/ps3recomp"
$work = "$PWD/build/bles00532"
$elf = "$PWD/local/EBOOT.ELF"
$analysis = "$PWD/local/analysis"
python "$sdk/tools/ppu_loader.py" $elf -o $analysis
python -X utf8 "$sdk/tools/ppu_lifter.py" $elf --functions "$analysis/EBOOT.functions.json" --hle-stubs "$analysis/EBOOT.imports.json" --insn-patches "$PWD/native/multistream_queue.json" --code-end 0xa142f0 --jobs 4 --chunks 64 -o "$work/ppu"
$archive = "$PWD/local/bles00532/disc/PS3_GAME/USRDIR/gen/main_ps3_2.ark"
python "$sdk/tools/build_spu_workloads.py" --input $elf --input $archive --lifted "$work/spu-fast" --out "$work/spu-fast/spu_workloads.c" --lifter "$PWD/tools/lift_spu.py"
cmake -S "$sdk/templates/project" -B "$work/optimized" -G Ninja "-DRECOMP_DIR:PATH=$work/ppu" "-DSPU_DIR:PATH=$work/spu-fast" "-DPORT_EXTENSIONS=$PWD/native/boot.cmake" -DCMAKE_C_COMPILER=clang-cl -DCMAKE_CXX_COMPILER=clang-cl -DCMAKE_BUILD_TYPE=Release "-DCMAKE_CXX_FLAGS_RELEASE=/O2 /DNDEBUG /bigobj"
cmake --build "$work/optimized" -j 6
~~~

The first SDK template build produced `build/bles00532/native/MyGameRecomp.exe`
(164,545,024 bytes, AMD64) with C++ optimization disabled. Clang reported
warnings including pointer operations and buffer accesses in generated
and SDK code. The Rust launcher runs the template as a separate process.

The launcher now uses `build/bles00532/optimized/MyGameRecomp.exe`.
Cargo's release profile applies only to the Rust supervisor in this workflow.
CMake's /O2 flag optimizes the SDK-generated PPU code.

If PPU generation predates `native/multistream_queue.json`, rerun the
`ppu_lifter.py` command and reconfigure CMake. The translator checks the
original instruction against the BLES00532 ELF and generates both comparison
variants. The Windows port selects a four-block queue. CMake verifies that
the selector was generated.

The `tools/lift_spu.py` integration fingerprints the mixer, five audio effects
and Bink images. Effects use `--reloc` to run in the mixer's local store.
If an earlier build generated fixed-address effects, rerun the
`build_spu_workloads.py` command and reconfigure CMake. The translator
requests reentry points after calls and registers targets from five decoder
jump tables. It repeats translation until branches across new function
boundaries resolve. SDK coverage validation stays enabled. Check that
`spu-fast/inventory.json` reports complete=true and 13 registered programs.

## Windows validation

The Release build of ps3recomp_runtime.lib v0.20.0 used clang-cl 22.1.8,
Visual Studio Build Tools 2022, Ninja and CMake. LLVM binaries live in
`local/llvm-22` and Python 3.12 packages in `.venv`. The LLVM installer
matched the SHA-256 pinned in the
[PS3Recomp CI configuration](https://github.com/sp00nznet/ps3recomp/blob/e85647a33ce5f9391788f0e3f52ab395a7fe6a89/.github/workflows/windows.yml).
PATH changes apply only to the test session.

~~~powershell
.\tools\check_native.cmd full
.\.venv\Scripts\python.exe tools\inspect_disc.py ..\beatles-rock-band-ps3.iso --check-sdk
~~~

- The first command generates a synthetic two-instruction PPC64 ELF, resolves
  its descriptor and TOC, runs ppu_lifter and compiles the result as C++20
  for the generated extern "C" linkage. The test executable verified four
  inputs including unsigned overflow. The library builds separately. This
  test invokes the translated function directly without starting PS3 services.
- Full mode also compiled six PPU startup units successfully and ran all 15
  unmodified SPU tests and four reader tests. Third-party warnings included
  two ignored results in multiplication helpers.
- The second command updates `local/disc.json`. The ISO SHA-256 matched the
  initial inspection. This check covers neither playback nor game performance.

## Other projects and test ideas

| Reference | Finding | Application |
|---|---|---|
| [Rock Band 3, Wii](https://rb3dx.milohax.org/decomp/) | The decompilation recovers Harmonix classes. The [band3 recompilation](https://github.com/ihatecompvir/band3_recomp) uses ReXGlue. | Identify equivalent responsibilities while keeping addresses and binary structures platform-specific. |
| [inFAMOUS, PS3](https://github.com/bucketcomps/infamous) | Tests reconstructed functions individually for binary or behavioral matches. | Require a test for each replacement that fails with an empty function. |
| [Tornado Outbreak, PS3](https://github.com/sp00nznet/tornado/blob/2cc6c0fb660b62aab235e06ac8e0fa64106ec265/docs/progress.md) | The team documented an indefinite wait caused by unexecuted SPURS audio jobs. | Log job submission, completion and waits before attributing a hang to the audio device. |
| [Tokyo Jungle, PS3](https://github.com/sp00nznet/tokyojungle/blob/5b7cc00ca1169edae75888611ce0752b538bfbe2/docs/TECHNICAL.md) | Groups imports into startup, graphics, audio, input and SPU. | Classify each dependency by the first milestone it blocks. |

### Rhythm reference

In the Wii code, [MasterAudio::GetTime](https://github.com/DarkRTA/rb3/blob/5e34ff1a592632fcf7f0f067c56f8e91b403ae92/src/system/beatmatch/MasterAudio.cpp)
adds an offset to stream time. [BeatMaster::Poll](https://github.com/DarkRTA/rb3/blob/5e34ff1a592632fcf7f0f067c56f8e91b403ae92/src/system/beatmatch/BeatMaster.cpp)
computes song position for a given time and notifies consumers. TrackWatcher
handles instrument input separately. These are working hypotheses for the PS3
edition. Compare the sample clock, musical position and input timestamp
independently after a pause, a seek and a frame rate change.

## Runtime startup

See the [diagnostic log](startup.md) for disc preparation, changes since
the first build and observed limitations.
