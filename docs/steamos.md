# Linux and Gamescope

The native Vulkan launcher accepts the European (BLES00532) and US (BLUS30282)
discs. Players do not need an EBOOT.ELF or a compiler.
Keep disc content, generated sources and caches local. Launcher
paths beginning with `Cache/` or `Proton/` are relative to the
[user data directory](user-data.md), normally `~/.local/share/the-beatle-band`.

## First launch

Keep `TheBeatleBand-x86_64.AppImage` in a persistent location such as
`~/Applications`. The same file runs setup and the game. Allow execution in
the file manager or run the following in the directory containing the file:

~~~sh
chmod +x TheBeatleBand-x86_64.AppImage
./TheBeatleBand-x86_64.AppImage
~~~

On SteamOS, use Desktop Mode to choose the image in Zenity or KDialog.
Allow about 5 GB of free space for the disc import. Cancelling leaves setup
available on the next launch. The installer verifies the regional manifest
while copying and publishes the disc only after every asset passes validation.
Add the AppImage itself to Steam without forcing Proton. Keep its path stable
when replacing the application to preserve the shortcut.

The package includes the launcher, native engine, matching hybrid module and
SDL2. It uses the host Vulkan driver, desktop libraries and PulseAudio client
(including PipeWire systems with PulseAudio support). The Debian trixie build
requires glibc 2.39 or newer. If FUSE is unavailable, pass
`--appimage-extract-and-run` as the first argument on each launch. Without a
desktop picker, provide the image path once:

~~~sh
./TheBeatleBand-x86_64.AppImage --iso "/path/to/game.iso"
~~~

The launcher also accepts an extracted disc directory or its
`PS3_GAME/PARAM.SFO` with the same option. On later launches, omit `--iso`.
The launcher checks `Media/local/bles00532/disc` in the user data directory
first. Unpacked builds can also reuse `local/bles00532/disc` beside `dist/`.
The directory name is historical for both regions. The mounted PARAM.SFO
selects the startup tables. An explicit import never replaces installed files.
An AppImage can move between directories without moving the imported disc,
profiles or saves. The temporary AppImage mount is read-only.

## Package a release in GitHub Actions

Dispatch `windows-msi.yml` on the release branch with `package=linux-check`
to compile the first-run installer and test it with synthetic media.
The workflow ID is shared with Windows. Use `linux-appimage` for the
complete Linux package.

Build the native `dist` target below on a trusted machine with the hybrid
module enabled and profiling disabled. Pin the draft to that exact commit.
Stage only the engine and module in the draft. The runner builds the launcher
from source, checks the archive digest, assembles the image with SDL2 and
verifies the final artifact in a separate job.

~~~sh
set -eu
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' crates/desktop-updates/Cargo.toml)
tag="v$version"
branch=$(git branch --show-current)
archive=linux-runtime-x86_64.tar.gz
tar -C dist -czf "$archive" TheBeatleBand libTheBeatleBand.Game.so
digest=$(sha256sum "$archive" | cut -d' ' -f1)
gh release create "$tag" --draft --target "$(git rev-parse HEAD)" --notes-file release-notes.txt
gh release upload "$tag" "$archive"
asset=$(gh release view "$tag" --json assets --jq '.assets[] | select(.name == "linux-runtime-x86_64.tar.gz") | .apiUrl | split("/")[-1]')
gh workflow run windows-msi.yml --ref "$branch" -f package=linux-appimage \
    -f linux_asset="$asset" -f linux_sha256="$digest"
~~~

Set `run_id` to the successful workflow run ID. Download and verify the
artifact. Remove the staging archive before publishing. On cancellation,
remove it from the draft too.

~~~sh
gh run download "$run_id" -n linux-appimage -D out
(cd out && sha256sum -c SHA256SUMS && sha256sum TheBeatleBand.msi >> SHA256SUMS)
gh release delete-asset "$tag" "$archive" --yes
~~~

Follow the [stable release checklist](updates.md#publish-a-stable-release)
to publish the installers together.

## Native Vulkan build

Use a Linux x86-64 build environment with stable Rust. The following
packages work in a Debian trixie container on SteamOS. Install them in the
container to leave the host OS unchanged.

~~~sh
apt-get update
apt-get install -y build-essential ca-certificates clang lld cmake ninja-build \
    libsdl2-dev libvulkan-dev libpulse-dev glslang-dev glslang-tools pkg-config python3
~~~

Run from the checkout root with the SDK, lifted sources and both private
[startup tables](windows-installer.md) in `build/startup/`. The native module
uses the Clang hybrid profile. On Linux, units 037, 038 and 063 retain
Release speed optimization because their guest memory operations dominate
PPU helper samples in dense scenes on the Ally. The remaining 45 compact
units use size optimization. The module is linked at
startup and must be deployed with its matching executable. Keep these build
inputs and outputs out of Git.
The SDK configuration should report SDL2 and Vulkan guest programs.

~~~sh
export RUSTUP_TOOLCHAIN=stable
CC=clang CXX=clang++ cmake -G Ninja -S references/ps3recomp/templates/project \
    -B build/linux -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_C_FLAGS_RELEASE="-O2 -DNDEBUG" -DCMAKE_CXX_FLAGS_RELEASE="-O2 -DNDEBUG" \
    -DCMAKE_EXE_LINKER_FLAGS=-fuse-ld=lld \
    -DRECOMP_DIR="$PWD/build/bles00532/ppu" -DSPU_DIR="$PWD/build/bles00532/spu-fast" \
    -DPORT_ENABLE_SPU=ON -DPORT_EXTENSIONS="$PWD/native/boot.cmake" \
    -DPS3RECOMP_BUILD_TESTS=OFF -DPS3RECOMP_RSX_VULKAN=ON
cmake --build build/linux --target dist -j 5
~~~

### Single-file package

Install the additional packaging tools in the build environment:

~~~sh
apt-get install -y squashfs-tools desktop-file-utils
cmake --build build/linux --target appimage -j 5
~~~

The target builds `dist` and produces `dist/TheBeatleBand-x86_64.AppImage`.
Only the explicitly listed payload files enter the image. The first packaging
run downloads the pinned [Type 2 runtime](https://github.com/AppImage/type2-runtime/releases/tag/20251108)
and checks its SHA-256. For offline packaging, configure CMake with
`-DBAND_APPIMAGE_RUNTIME=/absolute/path/to/runtime-x86_64` from that release.
Set `BAND_SDL_NOTICE` to the matching distribution notice when building outside
Debian. The image contains private build outputs. Keep it out of Git.

To exercise the packaging recipe without a disc or generated code, use a local
copy of the pinned runtime and the same build dependencies:

~~~sh
export BAND_APPIMAGE_RUNTIME=/absolute/path/to/runtime-x86_64
cargo test --locked -p boot-check --test linux_appimage -- --ignored
~~~

### Unpacked build

Keep `the-beatle-band-launcher`, `TheBeatleBand` and `libTheBeatleBand.Game.so`
together. Run `dist/the-beatle-band-launcher` on the host.
It starts `dist/TheBeatleBand` at 1920×1080 in fullscreen mode,
enables guest shaders, batched draws and direct presentation, and logs to
`Cache/vulkan/last-run.log`. Use the launcher as a native Steam shortcut
without forcing a compatibility tool. Leave `PS3_LANG` unset to use the OS
language on first launch. See the [local player profile](first-run-profile.md).

The native launcher keeps the game on the Steam shortcut's PID. A child
writer drains stdout and stderr over one bounded local socket into
`last-run.log` until both streams close. This isolates short filesystem
stalls from the renderer and the SDK's stdio locks. A sustained backlog
can still fill the socket. If the helper cannot start, the launcher
falls back to direct logging. Running the game binary directly bypasses
the writer, which matters when comparing frame timing under verbose tracing.

The SDL adapter reserves port zero for keyboard input and assigns Steam Input
controllers to subsequent ports. Footer prompts follow the controller type
reported by SDL2 on connection and reconnection. Steam Input may present a
physical PlayStation controller as a virtual Xbox controller. Use
`BAND_PAD_ICON_1=dualsense` to override the family for port 1.

Both builds use the same Rust role selector.
Vulkan composites its premultiplied artwork onto the fresh display target
before the window blit. Each in-flight presentation has a separate upload
buffer. Install DejaVu Sans Bold on the host for the localized UI. The SDK
keyboard fallback uses Z to confirm, X to cancel and Enter for Start.
Windows-specific mouse input, MIDI discovery and D3D12 scene fixes are
separate from the native SDL backend.

The launcher enables one host presentation per guest flip and keeps the
translated SPIR-V cache under `Cache/vulkan/spirv`. The translator
validates shader source, stage and build metadata before reusing an entry.

## Vocal playback

On x86-64 Linux, the AppImage selects the AVX-512 mixer and its five effects
at startup when supported. The standard mixer remains available on older
CPUs. The optimized path uses hardware rounding toward zero for ordinary
samples and delegates extended values and overflow to the SDK. Neither
path changes the sample rate.
Look for `[mixer] Using AVX-512 mixer and effects` in `last-run.log`.

At 48 kHz the mixer must deliver 187.5 blocks of 256 frames per second,
even when the display reports more than 60 FPS. Linux uses the same
[four-block reserve and late writer recovery](startup.md) as Windows.
The extra two blocks add 10.67 ms of buffering compared with earlier Linux
builds. Check calibration after upgrading if notes feel offset.

To compare all six operations against the reference helpers on an
AVX-512F machine, run this standalone test from the repository root.
It uses synthetic inputs only.

~~~sh
clang -O2 -mavx512f -ffp-contract=off -Inative/game_module \
    -Ireferences/ps3recomp/runtime/spu -Ireferences/ps3recomp/include \
    tests/mixer_samples.c -lm -o build/mixer-samples
./build/mixer-samples
~~~

## Stage rendering

Use the left stick or D-pad to navigate menus, including the pause menu.
Hold the stick to repeat a direction. In **Options** open **Graphics and Display**.
Switch tabs with the bumpers or select a tab directly.
**Graphics** controls anisotropic filtering for
opaque mipmapped materials, from Native to the device limit (4x, 8x or
16x). The default is 4x. Devices without 4x support open Display directly.
**Display** includes **FPS Limit** and **Show Performance**. Choose
30, 60, 120 or Unlimited and save the changes. The default is Unlimited.
The limit applies to gameplay only. Gamescope and the FIFO swapchain still
control the presentation cadence. A 120 FPS limit does not change the
display mode. The panel uses a separate upload range in each presentation
slot and counts successful direct window presentations.

During gameplay the PPU render adapter requests a combined scene pass for
the original two-frame film cycle. The shared animation clocks preserve
the shot cadence for camera motion, strands, flares and sustain effects.
Set `BAND_VK_SPLIT_SCENE=1` to compare the original split cycle.

With draw batching active, Vulkan records new image transitions and attachment
clears alongside their first uses. The producer closes any open render pass
before the transfer. A packed 2D BC1, BC2 or BC3 texture uses one coherent
staging allocation and a single copy command with a region per mip level.
Guest bytes are copied before returning to the engine. Cubes, volumes,
incompatible spans and staging pressure retain the per-level path. CPU
readbacks and resource destruction still wait for outstanding GPU work.

The Vulkan backend keeps consecutive draws in one render pass while the
render pass and framebuffer handles match. The framebuffer identifies the
color attachments, depth view and extent. Pipeline and texture changes keep
their original draw order. Clears, uploads, depth copies, feedback snapshots
and batch submission end the pass before recording other commands. When
updating the SDK, check every operation that can join a pending batch.
The draw batching log counts draws, graphics passes and submissions separately.

The Linux FIFO walker maps each contiguous channel-zero packet once when
the draw engine is the sole consumer. Rust decodes incrementing vertex
program and constant uploads in bulk. It validates the entire upload before
updating the register file, write counters and transform state. Other methods
retain scalar dispatch in guest order. Packets crossing IO pages, per-word
diagnostics and legacy backends retain the original SDK walker.

The Vulkan adapter shares the Rust index cache with Direct3D. It validates
the entire source range and the big-endian bytes before reusing a remap.
Only contiguous 16-bit runs with enough SDK storage qualify. Restart cuts,
mixed batches and unsupported layouts retain the original decoding path.
A remapped triangle list can feed the synchronous upload directly. Strips,
fans and quads still use the SDK topology builder.

On devices supporting at least 4x anisotropy, Vulkan uses the same material
policy as the Direct3D 12 Classic profile for opaque, depth-writing,
mipmapped BC1–BC3 textures. Vulkan retains the original focus pass.
Sprites, point samples and depth lookups keep the guest filter. Sampler keys
preserve the guest's fractional LOD limits and distinguish border colors.
Devices without the required feature keep the standard filter.

### Vulkan draw preparation

The native backend shares the Rust index compactor and interleaved stage
vertex decoder with Live Draw. When a mesh sets a new high-water mark,
the adapter grows the output index map before trying the Rust compactor.
Only unsupported inputs need the SDK hash table. Unsupported streams use
the SDK decoder. Each new render pass establishes the pipeline and all
enabled dynamic state. Subsequent draws issue only the changes. Draw
order and geometry bindings remain specific to each draw.

With draw batching enabled, eligible interleaved meshes decode directly
into an optional 32 MiB host-coherent vertex buffer. Rust checks the full
source records and ordered references, including the base index and layout,
before returning an immutable range. A changed mesh takes a fresh range.
Only the Vulkan draw adapter converts that mapped pointer to a buffer offset.

If the buffer fills, new draws use the transient path until both command
slots retire or the graphics queue drains. The next allocation then resets
all resident offsets together. This adds no fence waits. Small, sparse or
unsupported meshes and devices without suitable memory keep the rotating
upload buffers. With `BAND_VK_BATCH_TRACE=1`, the renderer reports reused
and total decoded vertex bytes every 4096 resident fetches. These counters
exclude transient draws, indices and uniforms.

The engine caches texture usage for up to 64 fragment programs. A hit
requires identical bytes, including inline constants. Programs above
4 KiB or with a partial instruction use the original scanner directly.
The structural hash also depends on the current pipeline seed. Each
draw resolves shadow, gamma and expansion from the live texture state
in one pass over the sampled units.

Within a graphics recording, draws can share immutable descriptor sets.
The Rust cache compares resolved image views and samplers, the cube map
layout, texture mask, uniform buffer and both binding sizes. The host binds
fresh aligned vertex and pixel offsets with every draw. A collision only
evicts the lookup entry. The pool still owns the set until retirement.
Both batch rotation and synchronous submission advance the recording
counter, so no cached set can survive a pool reset. The unbatched path
uses its dedicated set with zero dynamic offsets.

With `BAND_VK_BATCH_TRACE=1`, the renderer logs cumulative material hits
and requests every 4096 lookups. Compare differences between samples to
exclude startup and menus. Depth conversion uses separate storage sets.

### Vulkan pipeline preparation

Before opening the first frame, the native renderer uses
`crates/input-bridge/src/rsx/vulkan_pipelines/material_plan.json` to select
materials from the mounted game's S3SP packages. The plan contains only
render-state descriptors and tuples of family, hexadecimal variation,
cube sampler mask, state index and topology. It contains no shader source,
SPIR-V binaries or driver data. The translator uses the same disc program
reader as the Windows renderer. It skips missing or conflicting entries.
A live draw must match both generated sources and its full parameters.
Multiple topologies can share one prepared handle.

The first run scans the ARK files. The local `vulkan-materials-v1.index`
avoids rescanning on subsequent launches. A change to archive metadata,
the engine build or the plan invalidates the index. A damaged index is
rebuilt. Check `[vk-materials]` for resolved draws, additions and reuse.
Set `BAND_NO_DISC_SHADERS=1` for a diagnostic run without disc prediction.

The launcher also keeps a local source catalog under
`Cache/vulkan/spirv/vulkan-pipelines-v1`. The first successful
draw of a new variant queues its shader sources, render state, vertex
layout, target formats and topology for background storage. At the next
renderer initialization, Vulkan creates the known variants before drawing
the first frame. The log reports `[vk-recipes] Prepared N pipelines`.
This can extend startup, especially after a driver or translator change.
Unseen effects and failed preparations still compile on demand.

Keep this directory private alongside the game. To measure first use,
run the native executable with `PS3RECOMP_SPIRV_CACHE` and
`MESA_SHADER_CACHE_DIR` pointing at separate empty test directories.
For a second run use fresh directories again and copy only the
`vulkan-pipelines-v1` subdirectory into the new SPIR-V directory.
This isolates pipeline preparation from both binary caches.

To extend the plan, use an isolated profiling build with
`BAND_SONG_BENCHMARK=ON`. Collect the observed recipe JSON files from
private benchmark runs in one private `vulkan-pipelines-v1` directory
inside the selected SPIR-V cache. Set `BAND_VK_PLAN_OUTPUT` to a new
local file and launch with the same mounted disc. The profiling build
compares both stages against disc programs and exports the combined plan.
Review the additional descriptors and test with empty caches before
updating the checked-in plan. Keep the original recipes and all generated
cache files private. Unset the export variable for performance measurements.

### Transfer synchronization

Direct presentation alternates two graphics command buffers independently
of the presentation ring. Each graphics slot has a fence, a descriptor pool
and half of each host-visible buffer. The CPU submits the current batch
before checking the older slot for reuse. It can then record into the retired
slot while the GPU runs the latest submission. A memory barrier orders the
next recording after presentation on the same queue.

The default batch limit matches the 1024 descriptor sets already allocated
per slot. Set `VK_DRAW_BATCH_MAX=512` to measure the previous limit. The
limit also counts auxiliary commands, so the draw count alone cannot predict
the exact submission boundary. When a draw fills the batch or exhausts
the upload range, the two-slot path submits and rotates. It waits only if
the older slot is still in use. The single-slot path still drains before
reusing descriptors or host-visible memory.

When the game replaces a color target during or between batches, the old image,
views and framebuffers stay alive until the slot fence signals. The game
can reuse the handle immediately. Each slot holds up to 32 retired image
records and 64 framebuffers. Overflow, single-buffer operation and the
asynchronous presenter use synchronous release. Explicit guest waits,
readbacks and frame dumps still drain pending work.

Set `BAND_VK_SINGLE_BATCH=1` to compare the original single graphics buffer.
The renderer also uses that path if the extra allocation fails. Set
`BAND_VK_BATCH_TRACE=1` to report cumulative CPU waits every 240 direct
graphics submissions. The counter includes synchronous graphics operations
and excludes swapchain acquisition, presentation fences and display refresh.
The same flag logs `[vk-present]` for every accepted direct window present.
Its fields are the host timestamp in seconds, cumulative graphics fence
wait in seconds and the active song symbol, followed by cumulative Rnd
command counts for masks 7, 1, 2 and all other masks. The last three
fields report seconds spent waiting for the present slot, acquiring the
swapchain image and calling queue present on this frame. The PPU and
presenter run asynchronously. Compare counter deltas over an interval
without attributing a specific mask to a swapchain image.
The label is `outside` when
gameplay is inactive and `unavailable` when the input lock is busy. Compare
the same song interval in each mode. Keep consecutive timestamps across
lock contention and split the sample at menu or song transitions. These
intervals measure host presentation requests, not physical display timing.

With the default producer-driven presentation, match `[vk-work]` records
to `[vk-present]` by timestamp. The remaining fields are cumulative
translation count, SPIR-V disk hits, shader module preparation seconds,
successful graphics pipeline creations, pipeline creation seconds,
uploaded texture bytes, upload recording seconds, draw count, emitted
state commands, candidate state commands before filtering, packed BC copy
commands and the number of mip levels included in those commands.
Subtract adjacent samples to isolate work within an interval.
These are CPU timings and exclude GPU execution time.

The song benchmark groups late Vulkan intervals before retaining the worst
twenty. Each interval over 16.67 ms counts once, first for shader or pipeline
work, then for any single upload, fence, slot, acquisition or presentation
measurement of at least 1 ms. The remaining intervals have their own top
twenty in `metrics.vulkan_pacing.other_peaks`. These groups indicate what
coincided with a late frame. Use `host_seconds` and `interval_ms` to inspect
the interval ending at that timestamp in a Linux CPU trace recorded with
`perf record --clockid mono`. Reprocess older logs with
`song-benchmark --replay PATH/TO/stderr.log` without changing checkpoints.

Gamescope WSI can request swapchain maintenance when it creates the device.
The Linux adapter enables surface maintenance and its surface capability
and physical device properties dependencies when all three are advertised.
If instance creation rejects the additions, it retries SDL's original list.

The Vulkan backend records large split RGBA8 readbacks in the producer's
command buffer. It waits once before the CPU consumes the first rectangle.
The remaining rectangles can reuse the mapped image while its surface and
write serial match. Guest uploads invalidate it. The read planner caps this
staging allocation at 32 MiB and retains direct reads for small requests.

The stage samples Z24S8 as a linear A8R8G8B8 texture. A compute dispatch
packs the depth bytes before the original texture remap. It runs between
graphics passes on the same queue, including when the depth attachment
will be used again. The original CPU conversion remains available for
unsupported formats, mismatched layouts and devices without sampled depth.
Set `PS3RECOMP_ENG_DEPTH_VIA_GUEST=1` to compare against that path.

## Steam shortcut with Proton

Use the Linux launcher as the non-Steam shortcut target, with
`--proton` in the launch options. Leave Steam's forced compatibility tool
disabled for the launcher. It runs Steam Linux Runtime 4 and Proton 11
(or Proton Experimental) from the Steam client library. The launcher
executes the runtime in place so Steam Input and Gamescope can track it.

Place the optimized Windows build and the Windows SDK x64 redistributable
`d3dcompiler_47.dll` in `dist/` next to the launcher. The launcher selects
this compiler only for the game. Wine's built-in compiler can reject
`RWTexture2D.GetDimensions` during depth initialization.

The private prefix lives in `Proton/`. Runtime diagnostics go
to `Cache/play/proton-launch.log` and the desktop game may write
`last-run.log` in the same directory. The saved profile selects the language.

The desktop renderer stores compiled shader bytecode in
`Cache/play/scratch/rsx_shader_cache_v2`. The same build can
reuse entries from a local Windows run. Preserve existing files. The
renderer checks the stage, version, hash and exact source on load. Keep
Vulkan driver and vkd3d-proton caches local to the target device.
