# First startup of BLES00532

The optimized executable displays the logos and intro in color. Choosing
Skip Calibration allows navigation through the main menu and into Extras.
Full calibration and gameplay still need verification.

## Disc and storage

The ISO SHA-256 matched local/disc.json. Extraction used the ISO 9660 view
for PS3_GAME and PS3_DISC.SFB, excluding the system updater. Verification
covered the sizes of all 21 files (4,538,881,892 bytes total) and the
EBOOT.BIN digest. The separate ELF was passed as a process argument.

To prepare a fresh tree, run PowerShell from the repository root.

~~~powershell
& 'C:\Program Files\7-Zip\7z.exe' x -tIso -aos '-olocal\bles00532\disc' '..\beatles-rock-band-ps3.iso' PS3_GAME PS3_DISC.SFB
~~~

After [building with the startup extension](feasibility.md), run the Rust
launcher from the root. The default limit is 75 seconds. Accepted limits
range from 1 to 300 seconds. The test verified that the process opens
main_ps3.hdr and all ten ARK parts on the disc.

~~~powershell
cargo run --locked -p boot-check -- 90
~~~

| Process variable | Location under local/bles00532 |
|---|---|
| PS3_VFS_ROOT | disc, the root containing PS3_GAME |
| PS3_HDD0_ROOT | hdd0, data and saves |
| PS3_HDD1_ROOT | hdd1, cache |
| PS3_DEV_FLASH | flash, empty in these tests |

Each run uses a separate directory under runs and retains stdout.log,
stderr.log and status.txt. The supervisor checks elapsed time and log sizes
every 100 ms. If either log exceeds 32 MiB, it stops the process. Optional
captures are outside this limit. Exit code 124 means the deadline expired.
These paths separate game data from the repository and other installations.
The process runs natively with the user's permissions.

## Reproduced blockers and fixes

1. The template used BLES00000. The startup adapter calls
   cellGame_init_from_paramsfo. The game receives BLES00532 and category DG.
2. The template linked SPU images without registering their functions.
   Calling spu_register_all fixed the first dispatch failure, fingerprint
   9CF0F63B3A397CD2. PORT_EXTENSIONS keeps the SDK unchanged.
3. The mixer task jumped to 0x36610 in SPU local store. Its first eight words
   match the third SPU ELF at offset 0x90. SPU_INTERP_UNLIFTED=1 enables
   interpretation of jumps without translated targets. The wait on signal
   0x00D2D180 changed from BLOCKED to WAKE. This temporary fallback can
   affect performance.
4. Two intro tasks requested the same 124,429-byte image, fingerprint
   45043DC041571FC5. It was found in main_ps3_2.ark at 0x1C511BE.
   Adding it to SPU generation registered 13 images and 26 entries counting
   fingerprint variants. Both tasks dispatched.

## Initial /Od baseline

The 90-second run boot-1798245788608 started Bink Audio Thread and Bink IO
Thread. After Bink started, the flip counter rose from 5,090 to 5,260 between
30,735 and 87,688 ms on its own clock. That is roughly three submissions
per second. Visible frame rate was still unknown. Port 1 recorded 51 starts
and 50 stops. There were eight rejected zero-size MFC transfers and eight
unresolved imports covering USB, HTTP and audiovisual settings. flashMP3.pic
was missing. Opening patch_ps3.hdr also failed and the game continued with
disc data.

The additional 60-second run boot-1798245886089 enabled RSX_LIVE_DRAW=1.
Bink produced 100 flips in 31,469 ms and port 1 stopped 26 times. Captures
still lacked usable images. Neither run reported further SPU dispatch
failures. These measurements did not isolate a single cause.

## Frame path

1. Two Bink SPU tasks produce one 1280×720 luma texture and two 640×360
   chroma textures. Binding traces show format 0xA1 and units 0, 2 and 3
   in main memory.
2. The RSX command stream carries vertices through INLINE_ARRAY (0x1818).
   The original path bound the textures but the draw counter stayed at 12.
   Disabling SCREEN_AS_TEX and compiling with /O2 still produced a black screen.
3. On Windows, the template adapter initializes RSX Live Draw on the SDK
   window and disables GDI presentation. The engine receives the RSX stream,
   resolves planes through the I/O table and local surfaces through VRAM
   addresses. Presentation sends the current buffer from
   cellGcmGetCurrentDisplayBufferId to Direct3D 12.
4. Output captures show the logos and successive intro images. To repeat,
   set LD_FRAME_DUMP=. and LD_FRAME_DUMP_EVERY=200 in the launcher environment.
   Each historical 720p PPM capture takes about 2.8 MB in the run directory.

## Frame pacing and audio

The main thread polled for an SPU response in a loop returning to 0x009B7F94.
SPU_INTERP_STATS=2 exposed millions of interpreted decoder instructions.
The tables are at 0x873C, 0xCB14, 0x10954, 0x12054 and 0x12924. The final
three use jumps through r7 that the translator classified as returns.
See the [build instructions](feasibility.md).

The Multistream mixer reuses two local store positions to load plugins.
The processing entries for CE4A, A9C7, 84A3, 877A and 5051 use relocatable
code. The vocal path calls 5051 at slot offset `0xeb8`. Its ELF starts at
`0x80`, so the linked function is at `0xf38` and the relocation delta
is the slot address minus `0x80`. The adapter verifies the caller, position and image
signature on every call. It restores the mixer base on return. Other calls
follow the SDK path, so `SPU_INTERP_UNLIFTED=1` stays enabled.

Each 256-sample block at 48 kHz gives the producer 5.33 ms. Synchronously
printing every SPURS signal can exhaust this budget when stdout is piped.
The adapter sends signals directly to `spu_taskset_signal_task` and keeps
periodic diagnostics off that path. To test, skip the intro with Space,
enter the menu, navigate and repeat with output redirected. Review
five-second `[audio-rate]` windows during continuous playback separately
from silent transitions.

Song previews allocate SPURS event flags at new guest addresses as the user
browses. The host shares 64 locks across all 128-byte flag lines. Each flag
keeps its own bits, clear mode and taskset in guest memory. A wake can also
reach another waiter on the same lock, which rechecks its own predicate.
Reinitializing a guest flag never replaces a host lock. The native test
initializes 1,024 flags and polls them in reverse order, including a pair
that shares a lock. For an in-game check, finish a song, choose New Song and
scroll with pauses for the previews. Count distinct `flagEA` values from
`EventFlagInitialize` in stdout and verify navigation past 64 addresses.

The BLES00532 Multistream producer writes to an eight-block ring. The Windows
thread can consume both blocks that the original producer keeps ahead while
the producer waits to resume. In a background trace, WASAPI still had 800
samples available when the mixer found the next block empty. The producer
finished writing it one cycle after the read.

Windows and Linux desktop builds prepare up to four blocks. The translation rule in
`native/multistream_queue.json` permits writing while the distance
`(write - read) mod 8` is below four. The cursors, sample rate and
independent Bink port are preserved. Two additional blocks add 10.67 ms
of reserve at 48 kHz. This stays constant when switching windows and
should be considered during calibration. Native tests translate a synthetic
function and check all 64 read/write combinations for each limit.

The desktop writer checks the next slot both before the queue comparison
and after preparing a block. With a four-block reserve in an eight-slot
ring, distances five through seven indicate that the reader has overtaken
the writer. Resume one slot ahead of the reader to avoid a concurrent
read. Refill without the one-millisecond guest sleep while the reserve
is low. Preserve the original poll at capacity and during initialization.
This limits the gap after a late block without changing the read cursor,
the target latency or the playback rate. The modulo check cannot measure
a stall spanning an entire ring.

WASAPI can free space for several blocks at once. The adapter in
`native/windows_audio_clock.h` uses PS3Recomp's `audio_pace.h` scheduler
to space cursor advances. It measures time with the Windows performance
counter and queries the device again after waiting. The mixing thread owns
the timer and releases it on exit. If high-resolution timers are unavailable,
it uses `Sleep`. The SDK handles the no-device path.

Windows can ignore the SDK's existing one-millisecond timer request when
the game window is fully occluded. The frame thread opts this process out
of that behavior on startup. Without it the producer can miss blocks even
when the mixer reports 187.5 blocks per second and no device underruns.
To check this path, fully cover the window during continuous playback and
compare the port holes, silence and note clock with foreground playback.
If the OS declines the request, the existing timer path remains active and
a `[clock]` diagnostic reports the error.

On Windows the Multistream update thread and its dedicated SPU mixer
register with the Multimedia Class Scheduler (MMCSS) under the Audio task.
Only these two guest workers opt in. Their host threads release registration
on exit. Check `[audio-worker]` for registration failures. Set
`BAND_NO_AUDIO_SCHEDULING=1` to compare with the SDK's thread scheduling.
With `AUDIO_RATE=1`, compare `holes` during continuous playback as well as
device underruns. A missing input block can reach the device as silence
even when the output queue stays full.

The current SDK exposes no callback at this point in the Windows loop.
CMake generates a private translation unit in the build directory and
inserts a scheduler call before each block is consumed. Review
`native/windows_audio_clock.cmake` if an SDK update changes the loop.
The build verifies the integration point. The `tools/check_native.cmd full`
tests simulate paired reads and a long system pause.

The launcher enables GCM_FLIPCOUNT and AUDIO_RATE and limits wait traces.
A flip count can include repeated images. To assess dropouts, examine empty
blocks following nonempty blocks (holes), silence and port stops during
playback. Automated tests used PS3_MUTE=1, which silences device output
after mixing. The launcher enables audio by default.

In boot-1798247231138 (64 seconds, PAD_NO_KEYBOARD=1 to avoid skipping
the intro), the counter rose from 5,840 to 7,510 between 19,359 and
63,750 ms. That is 37.6 flips per second over 44.4 seconds of Bink.
The last Live Draw sample recorded 3,374 groups received and 3,374 executed.
Port 1 started once and stayed active. After startup, eight consecutive
measurements recorded 0% silence, zero holes and zero drops. Intro captures
change between samples. Listening checks for sync and measurement of unique
frame cadence across the full sequence remain pending.

## Windows test resolution

The reference output is 1920×1080. Before startup, `native/live_display.cpp`
configures `cellVideoOut` for 1080p and creates a matching window and
presentation surface. Verify that both `SetDisplayBuffer` calls report
1920×1080. By default, `LD_FRAME_DUMP` also reports 1920×1080. With a
[scene resolution override](#experimental-scene-resolution), the frame dump
reports the physical color surface. Bink retains its original resolution.

## Gameplay rendering on Windows

The live renderer builds a private include from the SDK at configure time.
The build checks both NV3089 lookup sites before routing them to the port.
Keep the SDK checkout unchanged when updating the adapter.

- Tiled color copies read the latest compatible surface that covers the
  entire tile. The destination prefers the closest compatible base.
  A display save to a matching local color tile uses the registered
  display dimensions and keeps the guest pitch for row addressing.
  At 1080p the four rectangles share one 1920×1080 history texture.
  Treating the padded pitch and first rectangle height as a 2048×1024
  image misaligns the previous frame during compositing.
- DXT textures always read compressed blocks from texture memory. An
  unloaded stage can leave a crowd render target at the same address as
  a menu font or ornament. Both cached surfaces and current-target
  feedback must skip these formats, even when the dimensions match.
- The focus pass reads a Z24S8 surface through an ARGB8 view. The bridge
  checks the texture remap, depth snapshot and byte weights before using a
  separate shader variant. Its sampler restores the three depth bytes on
  the GPU. The game's own focus curves and blur passes still run.
- Draws with a common base and 16-bit indices reuse a per-thread lookup
  table. Wider indices and mixed bases use the SDK remapper.
- Compact vertex uploads use the SDK batch decoder. The full native check
  compares it with scalar decoding, including divided and unmapped inputs.
- Opaque depth-tested draws that write depth use anisotropic sampling
  for mipmapped 2D DXT materials with linear minification and magnification.
  Point sampling, transparency, depth reads and single-level textures keep
  the original sampler. The descriptor cache keys include the anisotropy level.
- The vertex program hash is reused for diagnostics. Profiling computes
  fragment statistics without changing the active shader or depth binding.
- The fragment program's texture instructions determine which texture units
  participate in the pipeline key, texel coordinate conversion and binding.
  Inactive registers left over from other draws cannot select a controller
  font or a packed depth view.
- The Direct3D queue receives up to eight early submissions of 48 completed
  draws each between full flushes. The renderer resets the command list
  while keeping the allocator, upload ranges and descriptors until the
  normal fence completes. See the [Direct3D command list reset contract](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12graphicscommandlist-reset).
  Set `BAND_SINGLE_DRAW_LIST=1` to disable early submissions for comparison.
- During gameplay, Direct3D can leave a single presentation fence pending
  while the CPU records new commands into unused buffer and descriptor
  ranges. If two submissions are outstanding, it waits for the older fence
  and keeps the newest work running. This wait never releases textures or
  resets the command allocator. Low ring space or seven retained frames
  still force a full recycle. Movie playback, explicit guest fences,
  readbacks, song preparation and output changes require completed work.
  Set `BAND_SYNC_PRESENT=1` to force immediate retirement for comparison.
  In profiling builds, `[frame-fence]` counts deferred presentations.
- The clock can report the same request twice. A completed swap can be
  reused only while the request, display buffer, surface write serial and
  frame counter all match. FIFO flips and movie playback are independent.

For a 1080p smoke test, enter a song and check the stage, changing camera
focus and note track. Check that `depthSRV` increases and look for pipeline
or surface drops. For timing, disable frame dumps because GPU readback
blocks rendering. Count intervals between scene draws separately from
presentation calls, which can also carry only the note track or menus.

### Direct3D pipeline preparation

On Windows a cold start scans the mounted disc, translates material programs,
compiles missing bytecode and then restores the shared and per-song pipeline
recipes. The bar tracks these steps. A fully restored launch goes straight
to "Starting game".
The screen uses the player's language or the Windows UI language on first run.
It reads the original 1920×1080 presentation background from
`PS3_GAME/PIC1.PNG` on the mounted disc, falling back to a plain dark
background when the image is missing or invalid.
It adds no minimum display time.

The disc pass scans regular ARK files under `PS3_GAME/USRDIR/gen` for
S3SP v1 packages. The reader validates family names, variant IDs, paired
CGB headers, stage order and code lengths. The two BLES00532 packages
contain 8,038 pairs with 7,972 distinct family and variation IDs. Identical
programs share translation work across packages. Compilation uses the
same source and shader model keys as live drawing, with up to eight workers.
Extra candidates cover environment cube sampling, simple alpha cutouts,
packed depth and the SDR and HDR scene filters. They never change the active bindings.

`materials-v1.index` records the executable fingerprint and file names,
sizes and modification times for the archives and required bytecode files.
An unchanged launch checks this inventory without reading archive contents.
Changed inputs or a missing file trigger discovery again. Source-matched
bytecode remains reusable. The index is published only after successful
translation, compilation and an inventory check. An interrupted pass can
reuse completed files. Set `BAND_NO_DISC_SHADERS=1` to skip this pass.
Check `[materials]` for the disc results separately from `[pipelines]`.

Disc programs do not describe the draw's complete render state. Windows
learns successful pipeline combinations on first use. The default
buffered fragment and compact vertex paths record the translated vertex and
pixel shader sources, vertex attribute mask and fixed render state in
`local/bles00532/play/scratch/band-pipelines-v1/`. A bounded worker writes
these local files outside the draw callback. Keep them out of Git.

Startup collects shared recipes before song recipes and reserves space for
each distinct pipeline within the existing limits. Before creating device
objects, Rust schedules missing shader stages on the same bounded worker
pool used by the disc pass. Each unique vertex program selects the compiler
for its pair. Pixel programs use the active scene filter and target format.
Identical sources share a job only within the same stage and shader model.

The optional `[pipeline-stages]` line reports missing stages, successful
compiles, failures and time spent on this pass. A fully cached plan starts
no compiler workers. File presence is only a scheduling hint. After workers
join, the render thread creates or restores each exact pipeline and keeps
the normal source validation and fallback paths. The `shader_compiles`
counter in `[pipelines]` measures remaining work during device creation.
Unseen draw combinations can still compile during play.

### Live pipeline compilation on Windows

On Direct3D 12 devices with Shader Model 6.0 and DXC, startup prepares up
to 96 fallback pipelines from the most common combinations in the pipeline
plan. Each pairs a generic vertex interpreter with an exact pixel shader
and graphics state. This work appears in the startup progress bar. The
`[vertex-interpreter]` log reports the number of shaders, ready pipelines
and elapsed startup time.

During gameplay, a missing FXC vertex shader can draw immediately with a
prepared pipeline. Rust validates the complete RSX program and packs up to
511 operations into the draw's constant buffer. The GPU interprets them
while the worker compiles the specialized pipeline. This path supports a
subset of straight-line programs with two to six packed input attributes,
depth testing and writing, and one RGBA8 color target.

Startup also pairs up to 48 known vertex and state combinations with a
generic pixel shader. The `[pixel-interpreter]` log reports how many are
ready. When only the pixel shader is missing, the renderer can keep the
exact vertex shader, including indexed skinning, and upload the fragment
operations alongside the current material constants. The worker uses the
same shader model as the cached vertex stage. On a pipeline miss the
renderer checks both resident interpreters before querying the filesystem.
The worker handles disk reads for a matching interpreter and builds the
specialized pipeline even when the individual shaders are already cached.

This path accepts up to 96 straight-line operations, 64 constants and
eight full-precision registers. It handles arithmetic, lighting and a
direct texture sample from unit zero. Alpha tests, special outputs and
unrecognized expressions use the regular compiler. Unsupported combinations
can still incur first-draw compilation. A cold legacy vertex stage can
also use a temporary DXC pipeline built from both requested stages.
Temporary DXC bytecode stays out of the persistent caches.

During startup the renderer binds each ready vertex and pixel interpreter
pipeline on the direct command list and submits it with the texture preload.
The startup fence completes before gameplay can use these objects. This
step issues no draws and leaves the live slot table empty. The
`[pipelines] primed_interpreters` count covers only the prepared fallbacks.
An empty set requires no additional submission. The driver may still defer
work until a real draw.

One Rust worker per device builds the regular shader pair and pipeline.
At most 16 distinct recipes can be outstanding. Repeated requests share
the first pipeline until the presentation fence retires all users. Only
the renderer replaces live handles. The disk writer records successful
recipes under the song that requested them, even after changing songs.
Shutdown joins the worker before releasing the device.

Cold indexed vertex programs, a full queue or a rejected temporary build
use the synchronous path. If the regular build
fails, the current draw slot keeps its working pipeline. The
`[pipeline-live]` messages mark interpreter hits with `interpreted=true`
and identify pixel interpretation with `pixel=true`. They distinguish
first-draw preparation in microseconds from background work in milliseconds.
Disable the individual paths with `BAND_NO_VERTEX_INTERPRETER=1` or
`BAND_NO_PIXEL_INTERPRETER=1`. Use `BAND_NO_ASYNC_PIPELINES=1` for synchronous builds.
Use the same initial cache contents for each run.

Buffered draws and stored recipes use the same state normalization. Values
ignored by disabled tests or blending do not create new pipeline variants.
Set `BAND_PIPELINE_TRACE=1` to log song changes and live misses, including
whether the shader pair is already known. Disable tracing when measuring
frame times to avoid extra lookups and logging on a miss.

The material index also retains disc-paired vertex and pixel sources for
scene composites with the packed depth decoder. After loading the learned
pipelines, the renderer checks for a single consistent layout and fixed
state across exact matches with the same vertex source. It checks the
single-output and companion light variants separately, prioritizing the
configured SDR or HDR output before spending the remaining budget on
the other mode. Conflicting observations suppress prediction. Without a
match, only a position/UV quad with a known lighting sampler layout can
use the cold composite state for the configured output. A smaller set of
intermediate passes also uses the material feature flags. HDR sessions
prepare the single-target intermediate grade as well as the final lighting
output. These passes use the space left after learned and full-grade work.
New candidates can use up to half
of the remaining pipeline slots and source memory. They never replace
learned entries. A live hit still requires the complete pipeline key.

The same index keeps shared material programs for every venue. Even an
empty song library prepares disc geometry, translucent surfaces, particles,
cutouts, lights and blur passes. When Quickplay publishes at least one
imported song, startup adds import-specific passes. Classification uses
the disc family, variation group, vertex inputs and sampled textures.
The index keeps color-only and companion lighting shaders separate.
Only an HDR startup schedules companion overlays. The renderer checks
alpha testing, blending, depth writes, culling and the destination color
mask independently. Depth volumes use the same packed depth decoder as live
draws. Shared programs collect cutout requirements before translation, so
the order of material declarations cannot suppress a required variant.
Each shader pair can have several fixed states, including different depth
writes, face culling, color operations and stencil tests. For example, a
particle can increment the stencil on a depth pass or render without a
stencil attachment test. Reverse subtraction also needs its own pipeline,
even when both blend factors match an additive light. Cutouts read their
alpha threshold from each draw.
Windows builds default to native rendering. The Graphics page omits
upscaling controls when disabled. A stored provider preference is retained
when saving other settings. Experimental builds can opt into installed
providers with `-DBAND_ENABLE_UPSCALERS=ON`. DXGI probes HDR and provider
support before warmup. The planner and the swap chain use the same resolved
settings. Material workers only queue motion stages with provider support.
Disc passes use
up to a quarter of the remaining slots and source memory. Import-only passes
use up to a sixth. Both count towards the shared half-budget. A shared pass
is counted once under `disc_candidates`. Check `imported_candidates` for
additional passes and `scene_candidates` for the total including composites.
Unrecognized states use the live path and can be learned on first play.

Disc candidates enter the budget in four groups. Shared layers and light
volumes come first, followed by performer geometry used in scene changes,
ordinary venue passes and specialized permutations. Each exact pass keeps
the highest priority requested across all materials, independent of scan
order. The renderer skips learned recipes and breaks ties by program and
fixed state. Display mode filtering runs before slot allocation.

When the game starts without imports and the pipeline catalog fits, the
renderer keeps the compact venue index. After Song Manager completes the
first live import, the renderer queues missing passes within half the
remaining pipeline slots and source bytes. It checks the cache again before
each creation and processes at most 16 entries per presentation, yielding
after 2 ms between driver calls. This work pauses during gameplay and runs
only once per renderer session. Check the `[pipelines] Live import` messages
for the candidate count and completion.

The first launch after a build or material change can take longer to
populate the driver library. Check `[pipelines] scene_candidates` for
additional combinations, then `driver_hits`, `created` and `shader_compiles`
on the next launch. To test a new song, use an isolated copy of the cache
without that song's recipes. Keep the other songs and the shader bytecode.
For Hey Bulldog, check the scene transition around 29 seconds on the note
clock and compare live creation time with steady-state drawing.

Before the first frame the renderer prepares the union of the shared and
per-song recipes. Identical combinations are prepared once. A newly added
recipe only needs the shader stages and driver state that are missing.
Matching requires both complete sources, the layout and fixed render state.
Live translations, dynamic alpha references, depth views and glyphs still
use the current draw. A successful live build stays available across song
changes and queues its recipe for the next launch. The game reveals some
combinations only when it draws a venue, so the first visit to an unseen
scene can still stall.

On Windows the startup screen uses the saved output resolution and window
mode from the first frame. Borderless fullscreen fills the monitor. Windowed
mode fits within the desktop work area. The flower follows preparation
progress. A warm start skips the percentage and shows the startup message.

The Windows SDK build embeds eight fixed shaders for panel blending,
downsampling, depth snapshots and SDR/HDR display. Without the SDK's
x64 FXC executable these passes keep their runtime compiler path.

The D3D12 pipeline library in `driver-library.bin` is local to the current
executable contents and compatible GPU driver. A new port build, a corrupt
snapshot or a driver rejection starts a new library. The SDK can still
reuse source-matched shader bytecode. Each process restores device handles
from compatible entries. Only new driver entries trigger a snapshot at
startup or orderly renderer shutdown. A forced exit can leave new recipes
without driver entries until the next startup. Unsupported drivers retain
the bytecode cache and create device pipelines on each launch.

Startup scans up to 16,384 files across the shared folder and 1,024 song
folders. The resident cache holds up to 4,096 pipelines or 128 MiB of
source, and the driver snapshot is limited to 128 MiB. Look for
`[pipelines]` records. `driver_hits` counts restored handles, `created`
counts driver creation attempts and `shader_compiles` counts stage compiler
requests during startup. `live_shader_compiles` indicates a first-use miss
while rendering. A renderer lookup miss alone does not imply compilation.
Set `BAND_NO_PIPELINE_CACHE=1` to disable just this layer.
`RSX_NO_SHADER_DISK_CACHE=1` disables both shader-related disk caches.
`RSX_SHADER_CACHE_DIR` redirects the bytecode cache and places
`band-pipelines-v1` inside that directory.

### Quickplay scene preparation

On Windows, reaching local Quickplay difficulty selection identifies the
current song. The renderer stages that song's material textures then.
When the startup catalog exceeds its limits, a song-specific reader also
queues additional recipes for the forward transition. The port reads the song symbol
at the current completed-song index in the BLES00532 Quickplay performer.
It never uses the localized title, the highlighted list row or a frame timer.

The first visit learns successful new pipeline combinations and eligible
compressed material textures, including small changes later in a performance.
These stay in private `songs/song-<symbol>/` subdirectories of the two caches.
Existing startup entries remain shared. A song uses the same pipeline limits
as startup and one material batch of up to 512 images or 24 MiB of payload.
Clearing the song directories while the game is closed resets this history.

After each presentation the renderer consumes up to 16 items per
active queue and checks a
2 ms budget between items. Texture preparation also yields after 2 MiB of
padded uploads. One driver or compiler call can exceed these budgets.
Only the renderer creates GPU objects. Changing songs disconnects the old
queues. Entering gameplay stops speculative preparation and keeps completed
objects available for exact lookup. Missing, invalid or unfinished entries
take the normal live path and can still stall on their first draw.

Use `[textures] song=` for material preparation counts. The diagnostic
`[pipelines] song=` appears only on overflow. Shared texture hits already
have a startup allocation.
The shader and texture cache switches also disable their song-specific work.

### Direct3D translation and command recording

The renderer caches up to 512 individual vertex and fragment translations
within 16 MiB per session. Reuse requires equal microcode, shader stage and
translation options, including vertex branch inputs. Each draw receives a
private copy before depth, glyph, alpha and coordinate edits. Disable this
layer with `BAND_NO_STAGE_CACHE=1` to compare translation times.

On a pixel bytecode miss, Rust replaces the SDK's two temporary register
arrays with zero-initialized HLSL locals for the registers actually used.
This avoids unrolling 96 assignments in the Direct3D compiler. The original
source still identifies every pipeline and bytecode entry. Indirect register
access, unrecognized initialization code and compiler failures use the
original shader.

On Windows, pipelines with indexed vertex constants can use DXC on Shader
Model 6 hardware. The renderer checks for the compiler in the Windows SDK
used to build the executable. Existing FXC vertices keep their compiler.
Both shader stages use the same compiler and
DXIL has separate cache keys. Missing SDK components and failed pipeline
builds fall back to FXC. A first visit can still stall on unseen shaders.

Single contiguous vertex arrays skip deduplication. Indexed meshes use a
generation per draw to reuse the 16-bit remap table and copy compact triangle
lists directly. The 36-byte interleaved stage stream uses a single pass
when the format, offsets, reference bounds and contiguous mapping agree.
All other layouts use the SDK batch decoder. The native test compares each
specialization byte for byte with that decoder on synthetic inputs.
Strip, fan and quad expansion retain the SDK's ordering.

On Windows, consecutive batches that form a single 16-bit stream can reuse
the ordered index remap. Each lookup checks the original bytes, base and
restart rule. The remap also caches the first and last resolved elements
after 20-bit address wrapping. Ordinary attributes use these bounds to
validate the mapping without scanning the whole draw again. Divided and
modulo attributes still inspect all references.
An actual restart cut, a gap or insufficient SDK capacity
returns the draw to the standard path. Dense interleaved meshes can reuse
decoded attributes only when the layout, full source span and ordered
references still match. The renderer thread keeps up to 8 MiB of remap
payloads and 32 MiB of vertex payloads, with no borrowed guest pointers.

Direct3D keeps validated indexed meshes in the existing vertex buffer.
The device retains up to 16 MiB of source records and ordered references.
A match reuses the uploaded range and motion fingerprint. Index order,
transforms, material bindings and branch register values remain live.
Transient vertices grow from the start of the buffer and resident meshes
grow from its end. A completed presentation reclaims the transient region
and retains the meshes until they occupy at least half the buffer. A
collision forces a blocking flush before either region can be overwritten.
CPU geometry traces, the debug layer and
`BAND_STREAM_VERTICES=1` use the ordinary upload path. The shader session
also caches input analysis for up to 256 distinct vertex programs, checked
against the entire instruction stream.

Direct3D scene draws share the root signature, topology, descriptor heaps
and index ring view until an auxiliary pass or command list reset. Indexed
draws select their range in 32-bit elements. The sampler table, viewport,
scissor and stencil reference are rebound on change or scene re-entry.
Draw order and per-draw shader resources are preserved.

### Direct3D texture preparation

On Windows the renderer reserves a 64 MiB D3D12 heap for compressed
textures. It places each resource at a separate, driver-aligned offset
and activates it before copying the mip levels. The arena never recycles
an offset during a device session. If it fills up or allocation fails,
Live Draw uses its ordinary committed resources. This also helps the first
visit to a stage. Set `BAND_NO_TEXTURE_HEAP=1` to disable placement.

Direct3D checks the complete texture footprint before recording any copy.
Every mip and cubemap face uses a 256-byte row pitch alignment and a
512-byte start alignment. Uploads append past pending submissions while
there is space. Only a chain that fits an empty staging buffer but exceeds
the remaining space needs to wait for a rewind. Oversized chains fail
before resource creation. Movie frames still require offset zero.

When a presentation uploads at least 32 distinct eligible images, a worker
saves their compressed blocks under
`local/bles00532/play/scratch/band-textures-v1/`. Keep this private game
cache out of Git. Three rotating batches hold up to 24 MiB of payload each.
The queue accepts one pending batch and drops excess work without waiting.
Set `BAND_NO_TEXTURE_PRELOAD=1` to disable learning and preloading, or
remove this directory while the game is closed to reset the cache.

The next launch prepares recent batches before the first frame, with a limit
of 512 textures and 56 MiB of padded uploads. The renderer keeps the source
blocks for exact comparisons. Only 2D power-of-two DXT images in local RSX
memory are eligible. Every hit must match the format, dimensions, mip count
and complete live bytes. The renderer still builds each view from the live
registers and handles changes through the usual refresh path. Missing or
invalid batches and failed uploads fall back to live texture creation.
The draw loop checks the full texture span with XXH3. Disk reads and writes
retain the original BTX1 checksum so existing material batches stay usable.

Check `[textures]` in stderr for the number prepared, startup CPU time
before the upload fence, new bursts and per-frame reuse. Several live
bindings may share one prepared texture. Compare the same stage with both
options disabled, with placement alone and with a populated cache. Keep
the shader caches and resolution unchanged across runs.

### Direct3D frame timing

The Windows renderer wakes on guest PPU FIFO submissions by default.
Set `PS3RECOMP_GCM_PPU_PUT_KICK=0` before launch to compare pacing without
those notifications. An interruptible high-resolution timer waits until
the next guest tick or the two-millisecond polling limit, whichever comes
first. The SDK wait remains available when the timer or FIFO event is
unavailable. The [performance panel](controls.md#performance-panel)
also works in distribution builds with frame profiling disabled.

Configure the Windows build with `-DBAND_FRAME_PROFILE=ON` to enable the
SDK renderer counters and one `[band-frame]` record per presentation on
stderr. Restore `-DBAND_FRAME_PROFILE=OFF` for the distribution build.
Use `-DBAND_TRACK_SHADER_VARIANTS=ON` only for a separate fragment variant
census. Once the SDK's diagnostic hash sets fill up, probing them can
distort the CPU timings. The regular frame probe skips that census.
Set `BAND_COMPARE_PRESENT=1` in a profiling build to compare synchronous
and deferred retirement during the same song. The four 16-frame blocks in
each cycle use immediate, deferred, deferred and immediate retirement.
Use `[frame-mode]` to locate each block and exclude the first two frames
of each block so that a wait from the previous block cannot affect the
comparison. Leave `BAND_SYNC_PRESENT` unset for this test.
Use `BAND_COMPARE_GEOMETRY=1` on its own to alternate streamed and resident
vertices with the same block schedule. The `[mesh-mode]` record identifies
the first presentation in each block and whether reuse is enabled.

The `[band-frame]` fields in order are the presentation number, elapsed milliseconds,
executed draw groups, cumulative depth SRV bindings, pipeline cache misses,
shader compilation time, pipeline creation time, fence wait, CPU draw time,
vertex preparation time, flush time, DXGI Present time, shader translation
time and vertex bytes uploaded. All times use milliseconds. Scene presentation is queued after
the completion signal and before the CPU waits to reuse the allocator.
For frames above the 60 FPS time budget, `[band-slow-frame]` also reports
texture decode time, upload bytes, decode count and pixel constant upload
time. These frames and frames with at least four pipeline misses or 2 MiB
of vertex uploads emit a `[scene-work]` summary. It reports stage times for
completed draws and vertex bytes reused, newly cached or streamed.
Slow frames with texture conversions also emit `[texture-stage]`.
`direct` counts 2D images decoded into the mapped upload buffer and
`direct_ms` measures that CPU work. `copy_ms` covers the CPU copies of
other 2D mip levels and `bulk_bytes` counts their tightly packed transfers.
These counters are part of the texture path. They exclude GPU execution
and should not be added to the inclusive `texture_ms` timer. For a
controlled comparison set `BAND_NO_DIRECT_TEXTURE_UPLOAD=1` to keep the
intermediate CPU image. The SDK plane and RGBA dump switches also use
that path.

`[variant-work]` reports frames with at least four live pipeline misses or
a newly installed interpreter. Its build time includes translation and
render-thread lookup or creation, excluding the background compiler.
Batch time measures CPU command submission separately. Neither time
measures GPU execution.
Individual draws taking at least one millisecond produce a
`[band-slow-draw]` line with geometry and upload, pipeline and constants,
render target setup, material binding and submission times. The draw
uses the current frame index before the presentation counter advances.
Flush time excludes Present and includes the remaining fence wait. Movie
presentation and explicit guest synchronization retain their own waits.
The Windows frame clock schedules guest vertical blanks at
60 Hz against elapsed monotonic time, including fractional milliseconds.
Early FIFO wakes keep draining commands without advancing the guest clock.
Compilation and vertex work overlap the CPU draw counter. Flush time
includes the fence wait. Do not sum these fields.

Compare the same song and difficulty with a warm cache. Measure first use
separately. During shots with depth effects, a change in the depth counter
helps distinguish the stage pass from a HUD update. Shots without a depth
pass also exist, so this counter cannot measure unique scene frames alone.

The first lookup uses the live RSX key. A miss can still reuse an existing
pipeline after translation. Check the creation and compilation counters
and `[pipeline-trace] miss` before attributing a stall to compilation.
With `BAND_PIPELINE_TRACE=1`, the miss line includes the sampled texture
mask, the packed-depth flag and the expected recipe filename. Match this
name against the saved JSON in the song cache. A failed creation or a
full writer queue can leave the file absent. The trace computes this
identifier only when enabled and never uses it for pipeline lookup.
Disable frame dumps for timing runs. Reading back and writing a frame
can introduce periodic stalls into the measurement.

For a repeatable transition test, run Revolution on guitar with No Fail,
1920×1080 HDR, High, uncapped gameplay, VSync off and warm pipelines.
Compare the first stage draw, continuous play and the transition around
205 seconds on the note clock. In a Windows profile the first draw took
54 ms with 46 live key misses and new render surfaces. The later transition
took 65 ms with 68 live key misses and a 39-texture burst. Neither draw
compiled a shader or created a pipeline. Check CPU draw, vertex preparation
and translation separately from the device waits when repeating the test.

### Graphics and display settings on Windows

Open Options > Graphics & Display. Select Graphics or Display by clicking
the tab, using the controller bumpers, or moving up to the tabs and pressing
Left or Right. Down enters the active tab. Both tabs share one draft.
Display contains the window mode, output resolution, HDR, vertical sync and
the gameplay frame limit. Left and right change the selected value.
Click an arrow to step directly, or press Confirm to focus a value. Confirm
again to keep it or press Back to revert that value. Click a check or its
caption to toggle it. Save Changes applies both tabs together. Internal
resolution takes effect on the next launch. Back outside the value editor
discards the draft.

Changing window mode, output resolution, HDR or vertical sync opens a
15-second preview once the renderer accepts the new mode. Select Keep
to save the entire draft, or select Revert, press Esc or wait for the
countdown to expire to restore the previous settings. Use the mouse or
directional controls and Confirm. The renderer tracks elapsed time even
when the menu receives no input. Closing the game during the preview
leaves the last saved profile intact. If the previous mode becomes
unavailable, the renderer tries 1280×720 windowed SDR without overwriting
the profile. Changes to other settings alone skip the preview.

The port stores `display.json`
next to `controls.json`. Set `BAND_DISPLAY_FILE` to an independent path for
tests. Removing that file while the game is closed restores borderless fullscreen
1920×1080 SDR with vertical sync and High scene quality.

Under **Graphics and Display** open **Display** and use the triangular
arrows beside **FPS Limit** to choose 30, 60, 120 or Unlimited. Choose
**Save Changes** to apply. Unlimited is the default for new settings.
The `frame_limit` values are `fps30`, `fps60`, `fps120` and `unlimited`.
Existing files with `uncapped_gameplay` retain their previous choice.
False maps to 60 and true to Unlimited. Vertical Sync can still limit
presentation to the screen refresh rate. **Show Performance** controls the
[performance panel](controls.md#performance-panel) independently.

The BLES00532 renderer reads its interval in both branches of 0x004E99E8.
For an ordinary one-blank wait in gameplay, the port uses the engine's
zero-interval path and schedules capped frames on the host render thread.
If an input or microphone callback holds the input lock, the PPU render
thread keeps the last validated playback state and frame limit. A busy
lock must not restart the animation clocks or restore a one-blank wait.
Missed deadlines do not accumulate. Menus, pause screens, video playback
and special waits keep their original timing. The port preserves the
counter updated by 0x004E5BE8, the guest interrupt rate, the command
fences and the audio mixer. It never synthesizes frames. The panel counts
successful presentations, including those that reuse a venue image.

During gameplay, both capped and uncapped rendering use the combined
world and character pass for film shots. In BLES00532, Rnd::BeginDrawing
at 0x0047D0E8 calls the process counter at 0x00464628. After the shot rate
is refreshed, the renderer uses the full-pass branch for a 30 Hz shot
with a two-frame interval. Only the local interval changes. The guest
keeps its original shot rate, counter storage and special locked passes.
This does not change the refresh rate or guarantee a frame time below
16.67 ms.

Hair physics, camera shake and lens flare fades advance on the game's
timeline. Each object keeps its own fractional step. A film shot uses
30 steps per game second even when drawn at 60 FPS. A full-rate scene
uses 60. Extra draws reuse the
current pose or visibility. A slow frame can run up to four steps, and
a gap greater than 250 ms starts a fresh interval. Leaving active play
discards the accumulated time.

Sustained notes follow the full-rate highway clock even during film shots.
The visibility ramp in 0x0071AD18 advances by 0.1 per 1/60 game second in
either direction, about 167 ms end to end. Tail::Poll (0x00725000) scales
the width and alpha smoothing weights by elapsed time. It preserves the
separate fixed-frequency pulse samples, note endpoints and scoring path.
Other frame-counted effects may still change speed. Leaving gameplay
restores the native update paths.

With `BAND_FRAME_PROFILE=ON`, the Windows build logs `[rhythm]` records
during play. The probe pairs the song time passed to TrackWatcherImpl::Poll
(0x002D6568, f1) with the mixed sample count converted to milliseconds.
Compare elapsed times over uninterrupted sections of the same song. Start a
fresh comparison after a pause, restart or seek because the mixer continues
during silence. This checks relative clock speed. The device queue and the
player's calibration offset require separate latency measurements.

Graphics Quality combines the Direct3D 12 material filter and scene effects.
Saved settings without `scene_quality` default to High. Existing Classic,
Balanced and High choices keep their original behavior. Use the individual
controls to override any preset. A combination that differs from all presets
appears as Custom. Selecting a preset replaces every filter in the draft.
The controls share shader bytecode and take effect on save.

| Profile | Material anisotropy | Scene filters |
| --- | --- | --- |
| Classic (`classic`) | 4× | Original focus blend |
| Balanced (`balanced`) | 8× | Spatial antialiasing on high-contrast staircase edges |
| High (`high`) | 16× | Directional edge search and depth-aware upsampling of the blur buffer |

Anti-Aliasing offers Off, Standard and High. Anisotropic Filtering offers
Original, 4×, 8× and 16× for eligible opaque mipmapped materials. Depth of
Field selects the original blur sampling or enhanced upsampling. Smooth
Gradients can be toggled independently.

Standard Windows builds hide the upscaling mode and profile. Only development
builds compiled with `-DBAND_ENABLE_UPSCALERS=ON` and a supported provider
offer these controls. In those builds, select NVIDIA DLSS or AMD FSR 3.1 to
reveal the scaling profile, then apply both settings.
Off remains the default. Quality, Balanced and Performance use the input
size recommended by the selected provider. The renderer logs the actual
raster dimensions when applying the profile.

On recognized gameplay passes, the scene, depth and motion vectors use that
smaller pixel grid. The provider returns a canvas-sized image before focus,
grading and the HUD. The window size controls final presentation. These
profiles reduce pixel shading work but retain geometry processing and add
temporal processing. Frame rates can decrease when the CPU is the bottleneck.
There is no frame generation. The spatial Anti-Aliasing choice still applies
to shots without a validated temporal input.

On startup and after a provider or profile change, Direct3D exercises the
selected provider once with neutral color, far depth and zero velocity at the
selected input size. The preload fence owns the temporary textures. A 4K
native input needs roughly 95 MiB of temporary storage. If the allocation
fails, the renderer skips this step. The first gameplay dispatch still resets
temporal history. The `[motion] warmup` time includes CPU work and the
preload wait. In profiling builds, set `BAND_SKIP_TEMPORAL_WARMUP=1` to
measure first use without this dispatch.

The renderer replays the translated position calculation with the previous
transform constants, including indexed skinning matrices. A separate RG16F
attachment stores current-to-previous displacements in pixels. Both projection
divides use unjittered positions. Newly visible meshes, changed vertex streams
and ambiguous repeated instances lack reliable history. Blended and vertex
texture draws are excluded. Rapid cuts and transparency can still show
temporal artifacts. Set `BAND_MOTION_TRACE=1` for diagnostic GPU readbacks
of motion magnitude and invalid values. Leave it unset for normal play.

The optional Windows SDKs are local build inputs. With the NVIDIA DLSS SDK,
place `include`, `lib/Windows_x86_64/x64/nvsdk_ngx_d.lib` and
`lib/Windows_x86_64/rel/nvngx_dlss.dll` under `local/reconstruction/dlss`.
For AMD FSR SDK 2.4 use `api/include`, `upscalers/include` and `signedbin`
under `local/reconstruction/fsr`. The adapter requests FSR 3.1.6. Reconfigure
CMake after installing either SDK and keep its runtime directory available
at the build path. Missing SDKs leave the base renderer available. The build
does not distribute these libraries.

The renderer applies edge filtering in recognized gameplay composites
with or without depth of field. High searches up to four texels along
the edge in each direction. Only focus passes use the blur buffer.
It keeps the game's focus timing and lens offsets. The filters do not run
over the final HUD or menus. If the shader does not match or compilation
fails, the original composite remains available. Try Balanced to reduce
texture reads on slower GPUs.

Smooth Gradients is enabled by default in Balanced and High.
For the HDR light plane, the shader stores the signed difference between
the graded RGB and its nearest 8-bit value in the existing FP16 attachment.
The output shader adds it back before linearization. A plain RGBA8 composite
uses a static dither of less than half a code value shared across RGB.
This leaves alpha, native float targets, Classic and subsequent HUD draws
alone. It cannot recover color steps already present in a texture or an
earlier render target.

Fullscreen uses the current monitor without changing the desktop mode.
The resolution sets the 16:9 output buffer, from 1280×720 to 3840×2160.
By default the scene renders at 1920×1080. A higher output setting alone
scales the composed image on the GPU without adding detail.
Windowed mode fits the window inside the desktop work area.

HDR requires HDR enabled on the current Windows display. The scRGB output
maps diffuse white to 203 nits. During gameplay the renderer captures light
above white before the recognized depth and bloom composite clamps its final
color matrix. A second FP16 render target follows the guest's scene copies
and HUD coverage. The original RGBA8 image remains available to game shaders.

The output shader reconstructs the highlight, linearizes the result and
rolls off highlights toward the peak reported by DXGI, capped at 1,000 nits.
If no usable peak is reported it assumes 600 nits. Menus and videos retain
the original white level. Highlights lost in earlier material passes or in
unrecognized effects cannot be recovered. A failed output change attempts
to restore the previous buffers. The game never changes the system HDR setting.

### Experimental scene resolution

On Windows D3D12, choose **Graphics → Internal Resolution** to set the
scene canvas to 1920×1080, 2560×1440 or 3840×2160. The default is 1080p,
including for existing files without `scene_resolution`. Save the draft
and restart the game to allocate the new canvas. A saved change displays
a restart reminder until the next launch or until you save the active
size again. **Display → Output Resolution** remains independent.

For diagnostics, set `BAND_SCENE_RESOLUTION` to `1920x1080`, `2560x1440`
or `3840x2160` before starting the game. This temporary override hides
the selector and preserves the saved preference. Remove the variable
to use the saved value. Unsupported overrides, other guest modes and
the optional `RSX_MOVIE_COMPOSITE_UI` CPU readback path retain the guest size.

The physical canvas controls full-frame color, depth, temporal output and
HDR light storage. Guest texture addresses, UI layout, input coordinates,
video uploads and smaller effect buffers keep their original dimensions.
With Native selected, the scene uses the entire canvas. Reduced profiles use
the provider's recommended input dimensions relative to that canvas. Check
`[display] logical=... canvas=...`, `[motion] ... raster=...` and
`[display] output=...` independently. Frame dumps capture the composed
surface before display conversion. They cannot validate monitor brightness.

Higher settings increase GPU memory usage. There is no automatic retry
at a lower resolution on allocation failure. To recover without resetting
other settings, close the game and set `scene_resolution` to `"1920x1080"`
in `display.json`.
See the [graphics plan](graphics-roadmap.md) for the validation matrix.

## Main menu after calibration

This transition exposed two independent issues in BLES00532.

- Loading `/dev_flash/sys/external/flashMP3.pic` fails with an empty firmware
  directory. SPU mixer 491935361 jumped to an empty entry at 0x19F00 and
  stopped. The PPU waited for event 0x00D2D180. The adapter recognizes calls
  returning to 0x6E44 or 0x6EC4 and checks local store layout. When the entry
  is empty, `spu-services` decodes one MP3 frame with Symphonia, preserves
  state per DMA destination and returns planar big-endian 16-bit PCM.
  The original load warning may still appear before the `[mixer]` line.
- With the mixer running, the PPU repeated the loop at 0x0053C228 and
  received 0x8041090A when polling event 0x0002. The default
  `cellSpursQueuePushBody` returned success without publishing the message.
  The experimental `SPURS_QUEUE_PUSH` option isolated the issue. When the
  reverse queue filled, the producer remained asleep after a read. The adapter
  implements nonblocking operations for two queues of 100 messages of 4,224
  bytes each with one SPU task. It copies the message and updates the header
  under the GETLLAR/PUTLLC lock. After releasing the lock, it wakes the task
  waiting for data or space. A peek preserves both index and wait state.

The `native/boot.cmake` extension integrates both adapters. Leave
`SPURS_QUEUE_PUSH` unset. Synthetic Rust tests and `tools\check_native.cmd full`
cover the queues, codec and ABI.

Run `boot-1798250887159` used the regular optimized build, `PS3_MUTE=1`
and scripted controller inputs. After skipping calibration, Quick Play
appeared at frame 6110. Four Down presses selected Extras. The test opened
the submenu at frame 8970 and returned to the main menu at frame 9880.
It ended at the 101-second deadline.

### Repeated menu audio

Output could sustain 187.5 blocks per second while repeating audio fragments.
Comparing 32-byte windows of PCM read by the mixer distinguished repetition
from throughput issues. The dominant offset was 2,048 bytes per channel,
equivalent to 1,024 16-bit samples or 23.2 ms at 44.1 kHz.

The BLES00532 code checks `CELL_SPURS_TASK_ERROR_AGAIN` (0x80410901) after
attempting to publish a message (0x0053CDE4) or query the response
(0x0053CE38 and 0x0053CEE8). Returning `BUSY` on an empty queue causes
the PPU to process the previous destination again. The event query at
0x0053CFC8 expects `BUSY` and retains its original behavior.

Between peeking and removing a response, the SPU can reserve the next DMA
write. A one's-complement index preserves the previous position for
occupancy calculations. The reservation only blocks advancement at that
end. A published response can be removed without reading pending data or
changing the SPU reservation. The reverse case permits writing without
overwriting a message the SPU is still reading.

Of the first 1,500 reads analyzed, 523 had repeated windows before the
change, 217 after fixing the read result and none after also fixing
reservations and the write result. The `spu-services` tests reproduce
reservation between peek and removal, ring wraparound and the capacity
limit during an active read.

## Graphics portability

The desktop build uses Direct3D 12. The Linux target uses SDL2, Vulkan,
and glslang for guest shaders. See [Linux and Gamescope](steamos.md) for
the native build and the Proton launcher. The two renderers have separate
shader caches and different input support.
