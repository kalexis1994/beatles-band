# Graphics modernization plan

Preserve each song's lighting cues, camera timing and visual identity. Keep the
note track, prompts and menus legible and independent of cinematic effects.
Keep a reversible Classic path. Measure real frames without frame generation.

## Working agreement

Update this file in each graphics change. Mark a milestone **in progress**
when code exists, **validated** only for tested configurations, and **shipped**
when settings, fallback, localization, documentation and checks are complete.
Record the build, platform, settings, test scene, frame times and limitations.
Never count an enlarged presentation buffer as increased scene detail.

## Milestones in implementation order

| Work | Priority | Status | Acceptance criteria |
| --- | --- | --- | --- |
| 1. Independent scene and output resolution | Very high | In progress | Rasterize at 1440p and 2160p. Verify color, depth, velocity, HDR, viewport, tile copies and final output. Keep guest addresses, original UI layout and pointer targets stable. |
| 2. Multiscale bloom | Very high | Planned | Preserve light color and exposure across multiple blur scales. Compare saturated highlights, dark backgrounds and monochrome shots. Exclude the HUD. |
| 3. Ground-truth ambient occlusion (GTAO) | Very high | Planned | Validate depth projection and normals first. Restrict occlusion to suitable opaque geometry. Check silhouettes, hair and camera cuts for halos and trails. |
| 4. Soft contact shadows | High | Planned | Use validated light directions and depth. Keep feet and instrument stands grounded without double-darkening prelit assets. |
| 5. Volumetric stage lighting | High | Planned | Derive shafts from identified stage lights and visibility. Preserve scripted fades and avoid invented lights. |
| 6. Cinematic depth of field | High | Planned | Keep authored focus timing. Add foreground separation and optional bokeh. Check hair, microphone edges and rack focus. |
| 7. Material response | High | Planned | Identify material families before changing specular response. Compare metal, lacquer, fabric and skin under identical lighting. Keep stylized scenes on their original path. |
| 8. HDR calibration | High | Planned | Add peak brightness and paper white controls with a preview, safe defaults and SDR fallback. Keep menus and video readable. |
| 9. Screen-space reflections | Medium | Planned | Require validated reflective surfaces. Fade smoothly at screen edges and fall back to authored reflections. |
| 10. Adaptive sharpening | Medium | Planned | Tune after temporal scaling and before HUD composition. Check fine strings, text, ringing and shimmer. |
| 11. Per-object motion blur | Optional | Planned | Opt in only. Reject unreliable vectors, disocclusions and camera cuts. Never blur gameplay cues. |

## Resolution rollout

- [x] Establish separate logical, raster, reconstruction and presentation sizes.
  Prove the physical pass sizes on Windows with a diagnostic launch option.
- [ ] Validate native 1440p and 4K, reduced DLSS and FSR inputs, HDR and SDR.
  Check direct copies, saved frames, scaled effects, menus, song exit and pause.
- [x] Add a localized internal resolution selector, independent of output
  resolution, with shared draft handling and a restart reminder.
- [ ] Replace full-frame resources safely without restarting. Keep the previous
  configuration usable on allocation or provider failure.
- [ ] Validate Vulkan separately on SteamOS. Publish the supported combinations.

## Settings and performance

Retain Classic, Balanced, High and Custom. Add Ultra once its extra effects
are measurable. Balanced targets handhelds. Expose controls individually,
use the game's active locale, persist settings and hide unsupported choices.
Classic preserves the original effects. Keep generated artifacts out of Git.

For each change compare the same section, camera sequence and cache state.
Record resolution, provider, HDR, VSync, CPU load, median, P95, P99, worst
frame and percentage above 16.67 ms. Check visual quality in a separate run
so capture overhead does not pollute timings. Track GPU memory and cost per
effect. Validate 60 FPS over complete songs before claiming stable playback.

| Scene | What to check |
| --- | --- |
| Hey Bulldog | Dense geometry, motion, close-ups, pause and resume |
| Revolution and Octopus's Garden | Worst frame times and changes of scene |
| Here Comes the Sun | Grass transition, contrast and gradients |
| A Hard Day's Night | Sullivan entrance, monochrome bloom and highlights |
| Don't Let Me Down | Song exit, saved frames, menu textures and focus |

## Evidence log

- Baseline `a778e3a`, Windows D3D12, Hey Bulldog, 1080p High, DLAA,
  HDR, uncapped, VSync off. In a one-minute sample with light background
  work, 10,706 frames, P99 10.00 ms, worst 14.99 ms, none above 16.67 ms.
  A separate minute under heavy CPU load had 3.7% over budget. These samples
  cover one section of one song.
- First Windows D3D12 implementation on top of `a778e3a`. The
  [startup override](startup.md#experimental-scene-resolution) selects a
  physical canvas for the lifetime of the renderer. All checks below use
  High, VSync on and a logical guest size of 1920×1080. Frame dumps include
  synchronous readbacks. These runs used `BAND_NO_DISC_SHADERS=1` and
  isolated settings. Do not use them to assess normal startup cache coverage
  or to compare frame rates.

| Test | Scene raster | Canvas | Output | Observed |
| --- | --- | --- | --- | --- |
| Hey Bulldog, DLAA | 2560×1440 | 2560×1440 | 2560×1440 HDR | Menu, role indicator, note track, pause and resume aligned. Motion history resumed after pause. |
| Good Morning Good Morning, DLSS Quality | 2560×1440 | 3840×2160 | 1920×1080 SDR | Reduced draws active. 4K frame dumps showed the stage and note track. One live shader compilation was reported. |
| I'm Looking Through You, FSR Native AA | 3840×2160 | 3840×2160 | 3840×2160 SDR | Full-size raster, visible stage and note track, motion history after pause. The log reported 15 live shader compilations. |
| Default startup, DLSS Quality | 1280×720 configured | 1920×1080 | 1920×1080 HDR | No override. Guest, canvas and presentation retained their default sizes through song selection. |

The Windows distribution build was also tested from the Spanish Graphics
tab with an isolated settings file. Selecting 2560×1440 and saving displayed
the restart reminder. The next launch used a 2560×1440 canvas, a 1707×960
DLSS Quality input and the original 1920×1080 SDR output.

The captures precede display conversion. Check physical HDR output, pointer
interaction, movie boundaries, song exit and sustained frame times separately.
### Stage entry with disc preparation enabled

Windows D3D12 profiling build of `5e1112d`, I'm Looking Through You, 4K
FSR Native AA, High, SDR, VSync on, uncapped gameplay, no frame dumps.
Compare the first 500 presentation records from the first motion frame.
Both runs used a populated shared shader cache. The first lacked only the
song-specific recipes and textures. The second had learned 14 pipelines
and prepared 139 textures, including 53 shared hits. Neither sample
recorded a live shader compile.

| Song cache | Median | P95 | P99 | Worst | Above 16.67 ms | Pipeline creation total | Sampled system CPU |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| First entry | 16.58 ms | 17.09 ms | 35.47 ms | 111.89 ms | 31.2% | 124.45 ms | 27% |
| Repeat | 16.56 ms | 17.07 ms | 22.87 ms | 88.28 ms | 32.8% | 0 ms | 23% |

The CPU averages cover the wider gameplay probe, excluding its initial
sample. Other system work and VSync can affect these measurements.
The first entry spent 53.86 ms creating pipelines in its worst frame.
The worst repeat frame spent 81.73 ms waiting on a GPU fence. The second
run reduced the longest stalls but did not achieve stable 60 FPS.

### First temporal dispatch and queue retirement

The D3D12 adapter now primes the selected temporal provider with neutral
inputs during loading. The first real frame resets its history. During
gameplay a busy queue can wait for the previous submission and continue
recording into unused ranges. Reclaiming those ranges still requires the
latest fence. The native regression test covers ordered waits, resource
retention, allocation limits and a failed wait.

On an RTX 3080, repeat the same 4K FSR Native AA test above with the song
cache populated. Count from the first motion frame and require advancing
note time throughout. Both 500-frame samples had zero live shader compilation
and zero pipeline creation time. The new build spent 29.32 ms on FSR at
startup.

| Build | Frames | Median | P99 | Worst | Longest fence wait | Total fence wait | Above 16.67 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 9236d33 | 500 | 9.96 ms | 17.88 ms | 147.93 ms | 134.67 ms | 517.51 ms | 10 |
| Priming and bounded queue | 500 | 9.76 ms | 18.55 ms | 38.87 ms | 27.61 ms | 486.31 ms | 8 |
| 9236d33 | 2000 | 10.15 ms | 16.32 ms | 147.93 ms | 134.67 ms | 1304.41 ms | 17 |
| Priming and bounded queue | 2000 | 8.23 ms | 14.99 ms | 38.87 ms | 27.61 ms | 1358.10 ms | 9 |

The longer samples include the first 500 frames. The baseline incurred
19.39 ms of shader compilation and 32.61 ms of pipeline creation later in
the song. Average system CPU utilization during the wider runs differed
substantially (65% baseline, 32% with changes). A baseline repeat under
CPU saturation reached a 62.04 ms peak wait in the first 500 frames.
These observations establish neither a sustained reduction in total wait
time nor a stable 60 FPS. Four successive entry frames still exceeded
30 ms. The distribution build also completed startup with DLSS Quality
at 1920×1080 and a 1280×720 input. This was a startup check only.

Next, use GPU timestamps around the scene, temporal pass and final
composite. Isolate provider priming and queue retirement in separate
runs under comparable load. Compare warm 1080p and 4K with and without
FSR, keeping the shot and cache state fixed. Track new shader pairs
separately on previously unseen songs.

### Native Vulkan texture preparation on SteamOS

On the ROG Ally Z1 Extreme (RADV Phoenix), the Linux build of `656d5aa`
launched through Steam in Gamescope with a 1920×1080 swapchain. The
follow-up Vulkan change records texture layout transitions in the current
graphics batch. Previously every new texture forced a separate submission
and CPU wait before the first upload.

The updated binary passed an isolated 1920×1080 offscreen startup run with
guest shaders, draw batching and Khronos synchronization validation enabled.
No validation errors were reported before the timed stop. This checks startup
only. Measure batch counts, CPU fence waits and frame times during the same
song and camera changes on both builds before reporting an FPS improvement.

### Two Vulkan graphics slots

In progress on top of `ed4552b`. The native renderer now reserves separate
command buffers, fences, descriptor pools and upload ranges for two graphics
submissions. The previous frame can finish while the CPU records the next
one. The display queue and the original guest simulation clock are unchanged.

The first A/B probe used one release binary on a battery-powered ROG Ally
Z1 Extreme with RADV, a private headless Gamescope session, 1920×1080, 60 Hz,
muted audio and isolated copies of the same profile and shader cache. An
existing Steam session was left open. At 1,440 direct submissions during
startup, one slot recorded 1,431 blocking graphics waits totaling 1,774.07 ms.
Two slots recorded 20 totaling 8.66 ms. These are cumulative host waits,
including synchronous operations. They exclude presentation and scanout.

The first 900 host presentation intervals of Here Comes the Sun averaged
60.04 FPS with two slots. P95 was 25.58 ms and the maximum was 29.58 ms.
Adjacent intervals were strongly anticorrelated. Their two-frame sum had
a P95 of 35.53 ms. The random song selection picked Come Together in the
other run, so these song results cannot establish a comparative speedup.
The presentation trace now writes each record in one operation to avoid
interleaving with SDK messages.

A follow-up comparison used the first 900 successful host presentation
intervals from the start of Getting Better under the same conditions.
Each mode ran once, with two slots first. These intervals measure the
cadence of host queue presentations, not physical display refreshes.

| Graphics slots | Mean FPS | CPU fence wait, total | P50 | P95 | P99 | Maximum | Over 20 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| One | 59.95 | 405.10 ms | 16.76 ms | 23.37 ms | 25.95 ms | 56.96 ms | 154 |
| Two | 59.90 | 1.55 ms | 16.69 ms | 23.57 ms | 25.31 ms | 59.97 ms | 138 |

Two slots reduced cumulative CPU time blocked on graphics fences by
99.6%. Each run had one interval over 33.33 ms near stage entry. Neither
spike included a recorded graphics fence wait. The samples still show
uneven pacing and do not establish a sustained FPS improvement.

After the comparison, the Vulkan instance setup gained the missing
surface capabilities dependency for Gamescope. The installed release
passed a 1920×1080 Gamescope startup check with Khronos validation enabled.
The scheduling code was unchanged. The song comparison predates that
last instance setup change.

### Scene cadence and frame limits on Vulkan

Work following `13dbb31`. The native port records the actual command mask
returned by Rnd and the host costs of recycling a presentation slot,
acquiring an image and requesting presentation. The combined pass uses
the same BLES00532 render counter and time-based effects as Windows.

Getting Better on a battery-powered ROG Ally Z1 Extreme, RADV, private
headless Gamescope at 1920×1080 and 60 Hz, muted audio, isolated saves
and warm shader caches. Each row covers the first 900 host presentation
intervals from gameplay entry. Each mode ran once. The first pair
isolates scene cadence. The remaining runs use the compact panel.

| Configuration | Full commands | Mean FPS | P95 ms | Worst ms | Over 20 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original split cycle, guest wait | 0 | 60.03 | 21.26 | 35.71 | 108 |
| Combined cycle, guest wait | 900 | 58.59 | 21.25 | 32.20 | 109 |
| Combined, panel enabled, guest wait | 900 | 59.36 | 21.07 | 38.40 | 89 |
| Combined, 30 FPS limit | 900 | 30.00 | 34.37 | 37.76 | 900 |
| Combined, 60 FPS limit | 900 | 58.98 | 19.97 | 40.18 | 44 |
| Combined, 120 FPS limit | 900 | 59.06 | 19.91 | 28.53 | 44 |
| Combined, unlimited | 900 | 59.73 | 17.24 | 36.07 | 24 |

The split run produced 450 commands of each partial type. Adjacent
interval correlation changed from −0.67 to −0.09 with combined draws.
Neither the command rate nor the host queue timestamps prove scanout.
The 30 FPS target is 33.33 ms, so the 20 ms column is expected to include
every interval at that setting.

With Unlimited, the median image acquisition cost was 6.56 ms. It dropped
to 0.07 ms at the longest interval. With the 60 FPS limit, the worst
interval included 0.01 ms in slot retirement, 0.04 ms in acquisition and
0.36 ms in queue present. Next, profile scene preparation and GPU execution
before the blit. Verify physical presentation and input latency on the
handheld before claiming sustained 60 FPS.

At 120 Hz, Gamescope reported an 8.33 ms refresh cycle. Two additional
runs with the same song and panel each recorded 900 full commands over
900 intervals. The 120 FPS cap averaged 79.68 FPS with P95 17.75 ms
and a 41.02 ms maximum. The 60 FPS cap averaged 58.68 FPS with P95
20.25 ms and a 37.87 ms maximum. The latter averaged 59.75 FPS after
the first 150 intervals. The output permits more than 60 presentations
per second but the workload cannot sustain 120 in this section.
An independent 1080p Gamescope startup run with the compact panel
enabled logged 637 direct presentations and no Khronos validation errors.

### Vulkan scene changes in Octopus's Garden

On the ROG Ally, run the native release in an isolated headless Gamescope
session at 1920×1080, 120 Hz, with the 60 FPS limit and compact panel.
Use the validated `octopusgarden` symbol. Compare the first 90 seconds
after the first gameplay present, excluding the entry interval. Both
measurements started with empty Mesa and SPIR-V binary caches. A separate
learning run supplied only local source recipes to the prepared run.

| Mode | Mean FPS | P95 ms | P99 ms | Worst ms | Over 100 ms | Translations | New variants |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| On demand | 57.82 | 19.17 | 22.93 | 497.92 | 6 | 94 | 125 |
| Prepared | 59.49 | 18.62 | 21.88 | 50.06 | 0 | 0 | 0 |

Cold preparation took 5.235 seconds for 225 pipelines. The entry interval
dropped from 587.71 to 27.12 ms. The 497.92 ms interval included 295.72 ms
in shader preparation, 167.80 ms in pipeline creation and 1.82 ms in texture
upload recording. An unseen variant still incurs its first compilation.

Across the longer 175.72-second prepared sample, 10,449 host intervals
averaged 59.45 FPS. The worst interval was 85.15 ms at 174.65 seconds,
with two new translations and three new variants. A subsequent startup
with the same test binary caches loaded 228 pipelines in 41 ms and
reported 172 SPIR-V disk hits. This last check covered startup only.

The remaining 178 intervals with at least 300 draws averaged 19.70 ms in
the prepared sample. Several longer intervals occurred about five seconds
apart without translations, pipeline creation or texture uploads. Measure
producer scheduling and GPU timestamps separately before attributing these
to a particular pass. Host presentation intervals do not establish scanout
cadence or the exact visual cut into the water.

### Vulkan draw state and periodic stalls

The native ROG Ally profile showed vertex remapping and attribute decoding
among the busiest CPU routines. The Vulkan path now shares the Rust index
compactor and 36-byte stage vertex decoder with Live Draw. The render pass
tracks the current pipeline and six dynamic states. Geometry, descriptors
and draw order remain unchanged.

In two 55-second CPU profiles of Octopus's Garden with the Ally charging,
the 60 FPS limit, 1080p and the compact panel, the following measurements
exclude the first gameplay present. The optimized run emitted 781,073 of
3,884,811 candidate state commands. This saves 79.9% of state commands,
with the same draw semantics. Both runs used warm binary caches.

| Draw preparation | Mean FPS | P99 ms | Over 20 ms | Mean ms at 300+ draws |
| --- | ---: | ---: | ---: | ---: |
| SDK vertex path and all state commands | 59.63 | 21.82 | 83 | 18.56 |
| Shared decoders and state filtering | 59.99 | 19.29 | 12 | 17.12 |

Linux scheduler samples showed long sleeps on both the main and graphics
threads. During a second experiment with verbose tracing, the graphics
thread entered `do_get_write_access` while another writer waited in
`fdget_pos`. Both standard streams shared the same ext4 file. These waits
recurred about five seconds apart. The native launcher now sends both
streams to a separate writer through a local socket. This change leaves
the system's writeback policy and the game's clocks untouched.

The same instrumented graphics build ran twice with per-present logs
enabled. Compare the first 120 seconds after entry with warm caches on
the same device. The second run used the installed launcher layout in an
isolated directory. Linux wait-channel samples found filesystem journal
waits on the relay process only in this run.

| Diagnostic output | Mean FPS | P95 ms | P99 ms | Worst ms | Over 33.33 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Direct file | 59.89 | 17.76 | 19.14 | 48.73 | 11 |
| Socket to writer | 59.99 | 17.72 | 19.35 | 35.72 | 1 |

The repeating spikes disappeared in the second sample. The remaining
35.72 ms interval coincided with 8.56 MiB of uploads and 5.59 ms of
graphics fence waits. No pipelines were created in either sample.
The P99 did not improve. Profile texture decoding, staging and fence
dependencies during transitions next. These headless tests measure host
presentation cadence with tracing enabled. Check normal gameplay and
physical display timing separately.

### Vulkan texture bursts and attachment clears

The large sampled mip levels in Octopus's Garden used BC blocks. The SDK
copied each level to scratch memory and then copied it again into the
upload ring. A diagnostic run also found a 5.78 ms fence wait at the
512-command limit. Creating two color targets around the 15-second scene
change drained pending draws for 3.57 and 3.04 ms.

Vulkan now stages a packed 2D BC chain once and issues a single copy with
one region per level. It records new attachment clears in the current
graphics batch. The full mutation check shares the desktop fingerprint.
At the 8.56 MiB transition, 360 mip levels used 72 copy commands.

Compare one warm-cache run per build on the charging Ally at 1080p with
the compact panel, 60 FPS limit and isolated 120 Hz headless Gamescope.
The window covers 120 seconds after the first gameplay present.

| Upload path | Mean FPS | P99 ms | Worst ms | Over 20 ms | Cumulative graphics fence wait ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Per-level staging | 59.99 | 19.35 | 35.72 | 26 | 13.69 |
| Packed chains and batched clears | 60.01 | 19.02 | 29.52 | 20 | 1.83 |

The new run still took 37.74 ms to enter gameplay. No shader translations
or graphics pipeline creations occurred in the measured window. Profile
image allocation and CPU work before the first draw of each new material,
including the initial transition. Repeat with cold caches and measure
scanout on the physical panel before claiming a stable 60 FPS.

### Stage entry and color target lifetime

In an instrumented Octopus's Garden run the first 64,344-index mesh took
4.46 ms to fetch and the next fetch took 0.45 ms. The first growth of the
output map bypassed the Rust compactor and allocated a hash table. Reserve
the map first and retain the SDK fallback for unsupported index streams.
The 480×270 target replacement also flushed the graphics queue. Retire
ordinary color targets against a graphics slot fence, including replacements
between batches, and keep presentation reads ordered before that fence.

Measure the longest interval ending within 100 ms of the first stage
present separately from the following 60 seconds of gameplay. Use the
same warm pipeline catalog, compact panel and 60 FPS cap in headless
Gamescope at 1920×1080 on the charging Ally. Compare the 8.56 MiB upload
by its byte count since neighboring draws can land in different frames.

The first present tagged with the song took 16.48 ms in the final run.
The preceding one took 34.07 ms. Using the tag alone would hide the hitch.
The entry and 15-second transition recorded no graphics fence waits, shader
translations or pipeline creations in this run. The upload took 1.32 ms of
CPU recording time within a 29.69 ms interval. Measure guest frame preparation
and GPU execution separately before attributing the rest to texture transfer.

| One warm run per build | Entry peak ms | FPS | P99 ms | Over 20 ms | 8.56 MiB transition ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Packed chains and batched clears | 37.74 | 59.99 | 19.22 | 16 | 29.52 |
| Deferred target release and index map growth | 34.07 | 60.00 | 19.32 | 15 | 29.69 |

The first minute showed similar frame pacing. Repeat both runs before
inferring an improvement from the single entry sample.

### Live shader interpretation on Windows

**In progress.** Compare the hybrid release build with frame profiling on
Direct3D 12 at 1920×1080, High, SDR, windowed, unlimited, VSync and
upscaling off. Use the 10–35 second note-clock interval of If I Needed
Someone. Disable disc shader discovery only in an isolated test profile
and withhold three vertex variants and a pixel program from the cache.
Camera choices change the subset requested during each run.

| Run | Mean FPS | P99 ms | Peak ms | Render-thread compilation ms |
| --- | ---: | ---: | ---: | ---: |
| Vertex interpreter, missing pixel shader | 141.74 | 11.76 | 61.04 | 23.68 |
| Both interpreters and cached vertex bounds, four misses handled | 142.65 | 10.99 | 36.59 | 0.00 |
| Resident lookup before disk probes and batched diagnostics, three misses handled | 143.25 | 11.70 | 23.21 | 0.00 |

The final run still exceeded 16.67 ms once in 3,580 frames. At 25.18 s,
CPU draw work took 16.73 ms, including 3.34 ms of vertex preparation and
1.01 ms of texture decoding. No individual draw exceeded 1 ms in that
transition. Profile the accumulated work across the newly visible meshes
before attributing the remaining peak to a single draw. Camera variation
prevents isolating a speedup for the bounds cache from these runs.

The interpreter handles a limited
set of single-target materials. Validate other material types separately.
The GPU arithmetic check used synthetic constants, two sets of coordinates
and a fixed sample value. It does not establish full scene equivalence.

### Mesh and texture bursts at camera changes

**In progress.** Repeat the Windows test above with the same partial shader
cache. Start each process with either zero or 187 prepared song textures.
Track the number of frames uploading more than 5 MiB of vertices separately
from frames exceeding the 60 FPS budget. These are individual runs with
different camera cuts and material counts.

| Vertex and texture staging | Prepared textures | Vertex MiB | Frames above 5 MiB | P99 ms | Peak ms | Frames above 16.67 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Shared cursor, forced retirement | 0 | 1007.52 | 7 | 11.09 | 20.83 | 2 / 3621 |
| Separate cursors, footprint check | 0 | 958.34 | 0 | 11.01 | 21.76 | 1 / 3695 |
| Shared cursor, forced retirement | 187 | 998.86 | 7 | 11.02 | 23.95 | 1 / 3582 |
| Separate cursors, footprint check | 187 | 944.44 | 0 | 11.26 | 22.13 | 1 / 3636 |

The 25.18 s transition still exceeded budget in both updated runs. With
prepared textures, flush time fell from 7.34 to 0.07 ms and the frame
reused 23 textures. Without prepared textures, 33 live decodes took
1.08 ms. The cold peak increased despite fewer large vertex uploads.
Inspect `[scene-work]` alongside the pipeline miss count and total CPU
draw time to isolate the remaining work. The 256 MiB vertex buffer and
64 MiB staging buffer keep their original sizes.

One additional run kept the shaders and pipelines learned in the
187-texture run, with extra timers for layout lookup and command batches.
The same cut took 14.49 ms, including 2.86 ms for geometry, 1.10 ms for
materials, 0.09 ms for layout and 0.36 ms for batches. No frame exceeded
16.67 ms in 3,462 samples (P99 11.80 ms, peak 14.92 ms). The partial
cache run queued four interpreted variants at this cut. The repeat queued
none. Measure first-use interpreter GPU cost and worker contention before
assigning the difference to either of them.

### Interpreter first use on Direct3D 12

**In progress.** Reproduce the partial-cache Windows test above. Start a
new process per run. Withhold the same shader variants and pipeline recipes
in every run, including those that preload song textures. Disc discovery
is disabled for this experiment. The table isolates the camera change at
25.18 s. Batch time measures CPU work closing, submitting and resetting
command lists. It overlaps the CPU draw interval.

| Startup | Prepared textures | Interpreted variants | Batch ms | Frame ms | P99 ms over 10–35 s |
| --- | ---: | ---: | ---: | ---: | ---: |
| Create only | 0 | 2 | 5.13 | 22.87 | 11.80 |
| Create only, experimental worker delay | 0 | 3 | 5.06 | 21.86 | 13.69 |
| Bind at startup | 0 | 2 | 0.72 | 16.50 | 11.03 |
| Bind at startup | 0 | 4 | 0.47 | 19.14 | 14.63 |
| Bind at startup | 187 | 2 | 0.60 | 23.56 | 15.20 |
| Bind at startup, variant timing enabled | 0 | 4 | 0.37 | 16.79 | 10.86 |

Delaying the worker by 30 ms per request in a test build left the batch
spike intact. The production path keeps immediate asynchronous compilation.
It binds all ready interpreter PSOs on the startup list, without executing
guest draws, then retires that list with the preload fence. Verify this
on other drivers before assuming the same first-use behavior.

The first primed run used only the vertex interpreter. The subsequent
runs used both interpreters. Camera variation and changes in CPU draw
time limit direct comparisons of total frame time. In the final run, the
startup list bound 96 vertex and 32 pixel interpreter pipelines. The cut
was the only frame above budget in 3,636 samples. Of the 14 new live slots,
four used interpreters. Setup consumed 2.31 ms including 0.91 ms of
translation. The render thread recorded zero shader compilation time.

Track the earlier stage entry near 5 s separately. In that run it took
30.23 ms with 125 live texture decodes (4.96 ms), 6.16 ms of geometry
work and 41 new live slots (3.98 ms including 3.63 ms of translation).
None used an interpreter. Investigate preparing the first set of stage
textures and translated programs before their first visible draw.

### Windows first-play coverage in Octopus's Garden

In progress on the Windows D3D12 profiling host based on b6cf02c. The
installed build's trace contained seven live shader compiles between two
ten-frame markers 640 ms apart. The interval is not a single frame time.
An isolated replay withheld all 26 new pixel files from that session and
loaded no song recipes. The initial disc pass recovered all 21 pixel sources
and model keys from the gameplay interval on the matching build. A separate
clean profiling build matched those sources after normalizing HLSL line
endings. Cache keys still use exact source bytes.

The material pass now applies the same output-specific gradient correction
as the live composite. It schedules coverage for unlit overlays and light
sprites, buffered cutouts and built-in prompt artwork. These predictions do
not supply PSO state. Custom SVGs and remapped legends can still compile live.

With the prepared bytecode and no learned PSOs, a 1920×1080 HDR High
Quickplay probe recorded a 913.87 ms present interval near 16 s. The
pipeline path took 884.66 ms for 49 misses, including 613.35 ms in PSO
creation, 30.23 ms in shader compilation and 5.47 ms in translation. No
interpreter handled those draws. Texture decoding and uploads accounted
for 3.23 ms. These timings overlap. The first-play frame budget remains
open. Prioritize exact fixed-state prediction and driver prewarming before
adding more permutations to the shader compiler.

The [serial benchmark](../tools/song-benchmark/README.md) uses a separate
profile for each Quickplay row. Its empty application cache produced 15,626
material stages in 209.43 s, 978 initial pipeline candidates and 144 primed
interpreter pipelines with three imports. The menu exposed 46 playable
rows. Report completion and missing songs separately from discovery. Driver
and OS caches remain outside the test's control.

The first full Revolution run reached the native results screen after
208.51 seconds on the note clock. The profiler captured 32,312 frames,
180 pipeline misses, zero live shader compiles, a 12.17 ms P99 and five
intervals over 100 ms. The worst took 857.44 ms with 47 pipeline misses
and 590.89 ms of PSO creation. Include tail counts as well as percentiles
when comparing future runs.

### D3D12 cold venue pipelines

In progress on Windows against the d9b75c7 serial benchmark baseline,
1920×1080 HDR, with three imports. On the first full Octopus's Garden
run the P99 was 12.17 ms but three frames exceeded 100 ms. Frame 6214
lasted 832.07 ms with 50 PSO misses, 547.43 ms in PSO creation and
28.86 ms in shader compilation. The baseline executable and its seed
remain fixed for the full run. Host build activity can affect timings.

The new startup plan recognizes solid and two-sided meshes, translucent
props, particles, cutouts, blur and full lighting grades before the first
song. An offline replay translated the disc packages without learned
recipes, with HDR enabled and motion output disabled. It produced 899
disc states, 509 additional import states and 299 lighting composites.
The comparison checks both complete shader sources, vertex attributes and
all state words against previously saved per-song recipes.

| Baseline song | Matching recipes | Saved recipes |
| --- | ---: | ---: |
| Revolution | 107 | 160 |
| Get Back | 77 | 124 |
| Birthday | 67 | 124 |
| Octopus's Garden | 103 | 158 |
| Dear Prudence | 38 | 89 |
| I Me Mine | 74 | 121 |

All 49 recipes saved in the two-second window around the Octopus's
Garden stall matched. The asynchronous writer does not establish a
one-to-one correspondence with the 50 misses in frame 6214. These counts
measure source and state coverage only. Recheck startup duration, driver
creation failures, maximum frame times and intervals over 100 ms on a
separate clean build before drawing conclusions about frame pacing.

### Windows layer and intermediate pass coverage

In progress on top of 2928bea. The profiling host remains on d9b75c7
throughout the serial Quickplay suite at 1920×1080 HDR with three imports.
Its largest intervals in Revolution, Octopus's Garden and Get Back were
857.43, 832.07 and 743.83 ms respectively. Host activity was uncontrolled.

The new plan pairs translucent, additive and alpha-tested materials with
their color masks, depth writes and culling states. It separates companion
lighting shaders from color-only draws, handles front-culled depth volumes
and keeps intermediate single-target grades available during HDR output.
It prepares shared textureless and fur cutouts regardless of scan order.
The startup limits remain unchanged.

An offline comparison used the same disc translations, an empty learned
cache, HDR enabled and motion output disabled. The candidate set grew from
1,707 to 2,000. A match requires both full sources, the attribute mask and
all 32 state words. Count each saved recipe once per song. Counts across
songs include repeated materials and exclude draws already prepared by
the profiling host.

| Song | Saved recipes | 2928bea matches | New matches |
| --- | ---: | ---: | ---: |
| Revolution | 160 | 107 | 156 |
| Octopus's Garden | 158 | 103 | 152 |
| Get Back | 124 | 77 | 121 |
| Hey Bulldog | 88 | 42 | 86 |
| First 42 songs | 4,983 | 2,732 | 4,696 |
| Four held-out songs | 512 | 283 | 459 |
| All 46 songs | 5,495 | 3,015 | 5,155 |

All 46 baseline songs reached results. The original host recorded 5,867
live pipeline misses and 23 shader compilations. These event counts differ
from the saved recipe counts. The last four songs were excluded from rule
selection. They covered Lucy in the Sky with Diamonds, Getting Better,
Hello Goodbye and It's Only Love. Their offline coverage reached 89.65%.
No previously matched recipe was lost across the suite.

The remaining 340 records include 288 standard color passes, 28 HDR
postprocess passes, 17 particle passes and seven other records. Hello
Goodbye had the largest gap at 23. The disc prewarm reached the 1,024
slot limit on this empty-cache configuration. Check the cost of replacing
low-use predictions before adding more. These results estimate coverage
only. Measure the updated executable with a new isolated seed before
comparing frame times or startup cost.

### Disc pipeline priority under a fixed budget

Rank disc passes before allocating slots and source bytes. Prefer shared
layers and light volumes, then scene changes, ordinary venue geometry and
specialized permutations. Preserve the earliest tier across aliases of
each exact pass. Include additional alpha-tested color masks, overlays,
two-sided surfaces and geometry passes in these groups.

The offline replay used all 46 baseline songs to tune the groups. It has
no held-out songs. Both selections used 2,000 candidates including 1,024
disc passes, 509 import-only passes and 467 composites.

| Song | Saved recipes | 6fba011 matches | Ranked matches |
| --- | ---: | ---: | ---: |
| Revolution | 160 | 156 | 160 |
| Get Back | 124 | 121 | 124 |
| Octopus's Garden | 158 | 152 | 158 |
| Hello Goodbye | 134 | 111 | 117 |
| All 46 songs | 5,495 | 5,155 | 5,378 |

No previously matched record was displaced. The 117 gaps include 80
standard passes, 28 HDR postprocess passes, six particle passes, two fur
passes and one unclassified record. Check the live traces for additional
misses, including those absent from saved recipes.

The live baseline predates both rounds of changes. The Windows D3D12
test uses 1920×1080 High, HDR, VSync, unlimited gameplay and no upscaler.
Each build starts with empty application caches. Each song receives an
isolated copy of the initial prewarm without learned song history. System
and driver caches remain intact. These are single startup samples.

| Startup phase | d9b75c7 | Ranked build |
| --- | ---: | ---: |
| Shader stages | 15,626 in 209.43 s | 15,961 in 240.07 s |
| Material pipelines | 978 in 22.10 s | 2,000 in 40.18 s |
| Driver library including 144 interpreters | 10,034,552 bytes | 19,553,976 bytes |

The discovery process restored all 2,144 entries with zero live creations
at startup. Compare only completed pairs using the benchmark reporter.
Track intervals above 100 ms and the worst interval alongside pipeline
misses. A prepared pipeline cannot prevent a stall in an unrelated stage.

The first completed pair was Revolution. Both runs counted 180 live cache
misses. Measured synchronous PSO creation across gameplay fell from
1,663.37 ms to zero. The worst frame fell from 857.43 to 69.79 ms and
intervals over 100 ms fell from five to zero. The new peak near the end
of the song included 36.49 ms of texture work and 204 decodes. Mean FPS
fell from 153.33 to 131.24 and P99 increased from 12.17 to 14.06 ms.
Development checks overlapped part of the new trial. Repeat this pair on
an idle system before attributing the throughput change to the renderer.

### Direct D3D12 texture staging

The ranked build recorded 204 texture decodes and 12,764,672 uploaded
bytes in Revolution's 69.79 ms frame. In contrast, Birthday's 112.23 ms
interval had zero texture work and 94.70 ms in pipeline creation. Track
these causes separately.

For supported uncompressed 2D images, validate the complete guest span
and upload footprint before writing. Decode to the free append range
with 256-byte row pitches and 512-byte subresource alignment. Stepping
the two Morton coordinate masks separately avoids a per-pixel bit loop.
Preserve the SDK path for cube maps, unsupported formats, diagnostic
dumps and chains requiring a fence and rewind. Copy other tightly
packed 2D mips in one operation per level.

An isolated optimized CPU probe compared the SDK decoder plus row copies
with direct staging. All 630 synthetic cases matched byte for byte.
The table shows median milliseconds over 11 iterations of one 1024×1024
level in host memory while the serial suite was running.

| Format and source layout | SDK | Direct |
| --- | ---: | ---: |
| A8R8G8B8 swizzled | 40.93 | 3.19 |
| A8R8G8B8 linear | 10.80 | 0.70 |
| B8 swizzled | 33.51 | 3.65 |
| A4R4G4B4 swizzled | 39.34 | 7.63 |

A separate D3D12 test started at a nonaligned upload cursor and copied
six nine-level chains through GPU resources into a readback heap.
All 1,048,584 active bytes matched the reference across B8, A4R4G4B4,
R5G6B5, A8R8G8B8, G8B8 and DEPTH24_D8. Repeating the round trip through
the conventional packed and padded copies also matched, for 108 levels
and 2,097,168 bytes checked in total. Verify frame times in a separate
Quickplay run. The ongoing pipeline comparison uses the previous binary.

### Reduced postprocess passes and remaining live creations

The Windows HDR trace for Birthday recorded five gameplay frames with
synchronous D3D12 pipeline creation. The worst interval was 112.23 ms,
including 94.70 ms in PSO creation, zero shader compilation time and no
texture decodes. The five creations took 293.23 ms in total. The first
four used packed depth. The last sampled the surface directly and also
required a new shader variant. Both bindings use the same quad layout
and lighting target. The full color grade requires samplers 5 and 12,
which the reduced passes omit.

Classify the reduced passes by postprocess flags and actual sampled units.
Prepare the packed and native-sample variants where both can be bound.
Reserve shared intermediate passes before extended effects, and preserve
learned state. Include the lit detail mesh and depth-writing translucent
pass seen in I'm Looking Through You and Dear Prudence.

Offline replay uses the exact shader pair, attribute mask and normalized
fixed state. This is the same 46-song sample used for classification.

| Measure | Previous | Extended |
| --- | ---: | ---: |
| Predicted PSOs with imports | 2,000 | 2,043 |
| Matches across 5,495 saved records | 5,378 | 5,412 |
| Birthday matches across 124 records | 118 | 124 |
| Unmatched postprocess records | 29 | 0 |

All previous matches were retained within the 2,048-slot cold prediction
limit. The remaining 83 records consist of 75 standard passes, six particle
passes and two fur passes. The predicted set also covers the HDR recipe
associated with 83.49 ms of pipeline creation in Helter Skelter. The
225.05 ms interval in Help! and the 131.16 ms interval in Helter Skelter
recorded zero pipeline creation time. Investigate those separately.
Remeasure gameplay with an isolated seed to verify actual timing changes.

A second comparison used 46 newly saved song recipes across the first
19 completed trials of the ongoing suite. These include loading and exit
work. The extended set matched 22, including all seven Birthday recipes
and the four Helter Skelter postprocess passes. Those four PSO creation
intervals account for 202.28 ms in the running build. The old trace does
not print recipe IDs, so use the new diagnostic identifiers to check
per-frame attribution on the next run. Recipe matches do not measure
the time saved.

### Stage material state coverage

The 83 remaining records corresponded to 76 distinct keys. The disc
classifier now schedules the missing standard, particle and fur states
even with an empty import library. It separates stencil increments from
masked reads, preserves color write masks and distinguishes reverse
subtraction from additive blending. Alpha-tested detail passes share the
same material predicate during translation and fixed-state selection.

Secondary lighting permutations run after shared layers and common
performer layouts. Without this ordering, two alpha layers used in
I Am the Walrus fell outside the 1,024 disc slots. The rules use material
features, input attributes and sampler usage independently of song names.

| Cold HDR replay with imports | Before | After |
| --- | ---: | ---: |
| Candidates | 2,043 | 2,041 |
| Exact matches in 46 historical trials | 5,412 / 5,495 | 5,495 / 5,495 |
| Standard, particle and fur misses | 75 / 6 / 2 | 0 / 0 / 0 |
| Matches in the same 46 newer records | 22 | 46 |

The new set includes 1,024 disc candidates, 505 import-only candidates
and 512 composites. Replaying the tuning sample checks state selection
and retention. It cannot verify driver creation success, predict unseen
permutations or establish a frame-time improvement. Validate the new
executable on a separate cold run and compare live PSO events and frame
intervals, including stalls with no PSO creation.
