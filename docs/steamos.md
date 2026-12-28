# Linux and Gamescope

Use the same BLES00532 disc files and ELF that were used to generate the
PPU and SPU sources. A US disc or an RPCS3 profile is not interchangeable
with this build. Keep the game, generated sources, caches and binaries local.

## Native Vulkan build

Use a Linux x86-64 build environment with stable Rust. The following
packages work in a Debian trixie container on SteamOS. Install them in the
container to leave the host OS unchanged.

~~~sh
apt-get update
apt-get install -y build-essential ca-certificates clang lld cmake ninja-build \
    libsdl2-dev libvulkan-dev glslang-dev glslang-tools pkg-config python3
~~~

Run from the checkout root with the SDK and lifted sources in place.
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

Install both executables under `dist/` alongside the existing `local/`
directory at the installation root. Run `dist/beatles-band-launcher`
on the host. It starts `dist/BeatlesBand` at 1920×1080 in fullscreen mode,
enables guest shaders, batched draws and direct presentation, and logs to
`local/bles00532/vulkan/last-run.log`. Use the launcher as a native Steam shortcut
without forcing a compatibility tool. Leave `PS3_LANG` unset to use the OS
language on first launch. See the [local player profile](first-run-profile.md).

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
translated SPIR-V cache under `local/bles00532/vulkan/spirv`. The translator
validates shader source, stage and build metadata before reusing an entry.

## Stage rendering

With draw batching active, Vulkan records each new texture's initial layout
transition alongside its uploads. This ends any open graphics pass and covers
all mip levels and cube faces. At the batch limit the normal flush completes
the transition. With batching disabled each transition completes immediately.

The Vulkan backend keeps consecutive draws in one render pass while the
render pass and framebuffer handles match. The framebuffer identifies the
color attachments, depth view and extent. Pipeline and texture changes keep
their original draw order. Clears, uploads, depth copies, feedback snapshots
and batch submission end the pass before recording other commands. When
updating the SDK, check every operation that can join a pending batch.
The draw batching log counts draws, graphics passes and submissions separately.

On devices supporting at least 4x anisotropy, Vulkan uses the same material
policy as the Direct3D 12 Classic profile for opaque, depth-writing,
mipmapped BC1–BC3 textures. Vulkan retains the original focus pass.
Sprites, point samples and depth lookups keep the guest filter. Sampler keys
preserve the guest's fractional LOD limits and distinguish border colors.
Devices without the required feature keep the standard filter.

### Transfer synchronization

Direct presentation submits graphics without a host wait. The present
command buffer starts with a memory barrier on the same queue. One batch
can be in flight. Its command buffer, descriptors and upload memory remain
owned by that submission until its fence signals. Reuse, readback and
destruction retire it first. Frame dumps keep synchronous submission.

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

The private prefix lives in `local/bles00532/proton`. Runtime diagnostics go
to `local/bles00532/play/proton-launch.log` and the desktop game may write
`last-run.log` in the same directory. The saved profile selects the language.

The desktop renderer stores compiled shader bytecode in
`local/bles00532/play/scratch/rsx_shader_cache_v2`. The same build can
reuse entries from a local Windows run. Preserve existing files. The
renderer checks the stage, version, hash and exact source on load. Keep
Vulkan driver and vkd3d-proton caches local to the target device.
