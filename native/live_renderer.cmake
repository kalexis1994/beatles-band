# Specialize the private Live Draw translation unit without changing the SDK.
set(live_source "${PS3RECOMP_DIR}/libs/video/rsx_live_draw.c")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${live_source}")
file(READ "${live_source}" live_code)

function(band_replace_live_site description before after)
    string(FIND "${live_code}" "${before}" first)
    string(FIND "${live_code}" "${before}" last REVERSE)
    if(first EQUAL -1 OR NOT first EQUAL last)
        message(FATAL_ERROR "Review Live Draw's ${description} for this SDK")
    endif()
    string(REPLACE "${before}" "${after}" adapted_code "${live_code}")
    set(live_code "${adapted_code}" PARENT_SCOPE)
endfunction()

# Only NV3089 copies use ordered view selection.
foreach(side IN ITEMS src dst)
    set(lookup "surface_containing(${side}_loc, ${side}_abs, ${side}_pitch, w, h, &")
    set(view "band_blit_view(${side}_loc, ${side}_abs, ${side}_pitch, w, h, ${side}_view, &")
    if(side STREQUAL "dst")
        band_replace_live_site("destination diagnostics" "const int di = ${lookup}" "const int di = ${view}")
    endif()
    band_replace_live_site("${side} blit lookup" "${lookup}" "${view}")
endforeach()

band_replace_live_site("display copy allocation" [=[
        const u32 slot = surface_get(dst_loc, dst_abs, dst_pitch / 4u, h,
                                     g.surfaces[si].fmt);]=] [=[
        const u32 slot = band_allocate_copy_target(si, src_abs, dst_loc, dst_abs, dst_pitch, w, h);]=])

# The SDK batch decoder reuses each attribute's prepared mapping. It retains
# the per-element resolver for noncontiguous and unsupported attributes.
band_replace_live_site("compact vertex fetch" [=[
        for (u32 i = 0; i < dc.n_refs; i++) {
            u8* destination = layout->stride
                ? dc.compact_verts + (u64)i * layout->stride : NULL;
            if (!rsx_vertex_fetch_one(
                    &dc.fetch_plan, &dc.refs[i], destination)) {
                dc.fetch_ok = 0;
                return;
            }
        }
]=] [=[
        if (!band_fetch_mesh() &&
            !rsx_vertex_fetch_many(&dc.fetch_plan, dc.refs, dc.n_refs, dc.compact_verts)) {
            dc.fetch_ok = 0;
            return;
        }
]=])

# Reuse the program hash for diagnostics. The profiling pass must never
# select a shader variant or mutate the current draw's texture bindings.
band_replace_live_site("vertex program key" [=[
    u64 key = fnv1a(
        vp_uc, vp_instrs * 16, 1469598103934665603ull);
]=] [=[
    const u64 vertex_program_key = program.key;
    u64 key = vertex_program_key;
]=])
band_replace_live_site("vertex program diagnostics" [=[
    g_ld_current_pso.vp_hash = fnv1a(
        vp_uc, vp_instrs * 16, 1469598103934665603ull);
]=] "    g_ld_current_pso.vp_hash = vertex_program_key;\n")
band_replace_live_site("fragment program key"
    "key = rsx_fp_structural_hash(fp_uc, fp_size, key);"
    "key = band_fragment_key(&g.rsx, fp_uc, fp_size, key, sampled_units);")

# Texture registers persist across draws. Only units sampled by the guest
# program can affect the pipeline variant or require an SRV transition.
band_replace_live_site("fragment binding metadata" "u32 cube_mask, vtex_mask, txl_mask;"
    "u32 cube_mask, vtex_mask, txl_mask, sampled_units;")
band_replace_live_site("fragment sampler analysis" [=[
    u32 cube_mask = 0;
    for (u32 unit = 0; unit < RSX_DSP_NUM_TEXTURES; unit++) {]=] [=[
    const u32 sampled_units = rsx_fp_texture_units(fp_uc, fp_size);
    g_ld_current_pso.sampled_units = sampled_units;
    u32 cube_mask = 0;
    for (u32 unit = 0; unit < RSX_DSP_NUM_TEXTURES; unit++) {
        if (!(sampled_units & (1u << unit))) continue;]=])
band_replace_live_site("texel coordinate units"
    "        rsx_dsp_texture ut; rsx_dsp_get_texture(&g.rsx, uu, &ut);"
    "        if (!(sampled_units & (1u << uu))) continue;\n        rsx_dsp_texture ut; rsx_dsp_get_texture(&g.rsx, uu, &ut);")
band_replace_live_site("fragment descriptor units" [=[
        rsx_dsp_texture t; rsx_dsp_get_texture(&g.rsx, u, &t);
        /* LD_PS1_BUF0=1]=] [=[
        if (!(g_ld_current_pso.sampled_units & (1u << u))) continue;
        rsx_dsp_texture t; rsx_dsp_get_texture(&g.rsx, u, &t);
        /* LD_PS1_BUF0=1]=])

# Extend the descriptor key and create the corresponding material sampler.
band_replace_live_site("material sampler helpers"
    "static u32 sampler_slot(const rsx_dsp_texture* t, u64 key)"
    "#include \"${CMAKE_CURRENT_LIST_DIR}/material_sampler.h\"\nstatic u32 sampler_slot(const rsx_dsp_texture* t, u64 key)")
band_replace_live_site("sampler cache lookup"
    "sampler_slot(&t, sampler_key(&t))" "sampler_slot(&t, band_sampler_key(&t))")
# Keep memory-only formats on the regular texture path even if the current
# attachment or an earlier render target has the same guest address.
band_replace_live_site("texture source eligibility"
    "        const int current_feedback = !zeta_pref &&"
    "        const int allow_color_view = !zeta_pref && !band_requires_texture_memory(t.format);\n        const int current_feedback = allow_color_view &&")
band_replace_live_site("cached color view"
    "if (!zeta_pref && !current_feedback)" "if (allow_color_view && !current_feedback)")
band_replace_live_site("current color view"
    "if (sampled < 0 && !zeta_pref && g.surfaces[target].location == t.location &&"
    "if (sampled < 0 && allow_color_view && g.surfaces[target].location == t.location &&")
band_replace_live_site("material sampler descriptor"
    "D3D12_SAMPLER_DESC sd = decode_sampler(t);"
    "D3D12_SAMPLER_DESC sd = band_sampler_descriptor(t, key);")
# Split only between completed draws, after restoring resource states.
band_replace_live_site("batch progress" "u64                        fence_value;"
    "u64                        fence_value;\n    u32 draws_since_flush;")
band_replace_live_site("batch retirement" "    g.upload_used = 0;"
    "    g.upload_used = 0;\n    g.draws_since_flush = 0;")
band_replace_live_site("batch adapter" "static void sink_end_impl("
    "#include \"${CMAKE_CURRENT_LIST_DIR}/draw_batch.h\"\nstatic void sink_end_impl(")
band_replace_live_site("completed draw" "    g.ib_used += (u32)draw_ib_bytes;"
    "    g.ib_used += (u32)draw_ib_bytes;\n    band_finish_draw();")

# Specialize only on a bytecode miss. Keep the SDK's exact cache keys and
# retry the original source with diagnostics if the compiler rejects locals.
band_replace_live_site("pixel compiler adapter" "static ID3D12PipelineState* build_pso(" [=[
static void *band_compile_pixel_source(const char *source, size_t length) {
    ID3DBlob *blob = NULL;
    HRESULT result = D3DCompile(source, length, "xps", NULL, NULL, "main",
                                "ps_5_0", 0, 0, &blob, NULL);
    if (SUCCEEDED(result)) return blob;
    if (blob) blob->lpVtbl->Release(blob);
    return NULL;
}

static ID3D12PipelineState* build_pso(]=])
band_replace_live_site("cold pixel compile" [=[
            ps_hr = D3DCompile(
                ps_hlsl, ps_length, "xps", NULL, NULL, "main",
                "ps_5_0", 0, 0, &ps, &err);]=] [=[
            ps = band_compile_pixel_locals(ps_hlsl, ps_length, band_compile_pixel_source);
            if (!ps) {
                ps_hr = D3DCompile(
                    ps_hlsl, ps_length, "xps", NULL, NULL, "main",
                    "ps_5_0", 0, 0, &ps, &err);
            }]=])

# Keep translation and its per-draw side effects ahead of the warm lookup.
band_replace_live_site("renderer cache lifetime" "ID3D12Device*              dev;" [=[
    ID3D12Device*              dev;
    void *pipeline_cache;
    const u32 *vertex_programs[MAX_PSOS];
    const u32 *pixel_programs[MAX_PSOS];
    void *worker_compiler;
    u32 vertex_program_slot;
    void *driver_archive;
    ID3D12PipelineLibrary *driver_library;
    u32 library_hits, library_creations, library_additions, library_errors, stage_compiles;
    void *translations;
    void *vertex_compiler;
    ID3D12PipelineState *bound_scene_pipeline;
    D3D12_VIEWPORT scene_viewport;
    D3D12_RECT scene_scissor;
    u32 scene_stencil;
    u64 scene_sampler_table;
    int scene_raster_bound, scene_index_bound;
    void *texture_cache;
    ID3D12Heap *texture_heap;
    u64 texture_heap_used;]=])
include("${CMAKE_CURRENT_LIST_DIR}/vertex_compiler.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/driver_library.cmake")
band_replace_live_site("pipeline cache adapter" "static int ld_current_vertex_layout("
    "#include \"${CMAKE_CURRENT_LIST_DIR}/pipeline_cache.h\"\nstatic int ld_current_vertex_layout(")
band_replace_live_site("translated pipeline" "        pso = build_pso("
    "        pso = band_build_pipeline(")
band_replace_live_site("normalize inactive state before the first lookup"
    "        key = ld_hash_structural_render_state(&rs, key);" [=[
    {
        band_normalize_pipeline(&rs);
        key = ld_hash_structural_render_state(&rs, key);
    }]=])
band_replace_live_site("pipeline preparation" "    g.ready = 1;" [=[
    const BandStartupOutput startup_output = band_probe_output();
    g.translations = band_open_translations();
    g.vertex_compiler = band_open_vertex_compiler(g.dev);
    fprintf(stderr, "[pipelines] indexed vertices=%s\n", g.vertex_compiler ? "DXC" : "FXC");
    const _Bool prepare = ld_fp_constants_buffered() && ld_vertex_mask_signature() && ld_vertex_compact_payload();
    if (prepare) g.driver_archive = band_open_driver_archive(band_restore_library);
    g.pipeline_cache = band_prepare_pipelines(
        band_rebuild_pipeline, band_release_pipeline, band_present_startup, GetUserDefaultUILanguage(),
        prepare, band_preparing_new_pipelines, SHADER_DISK_CACHE_VERSION,
        band_translate_material, band_compile_material, band_probe_stage,
        g.vertex_compiler ? band_live_build : NULL, band_promote_pipeline);
    fprintf(stderr, "[pipelines] driver_hits=%u created=%u shader_compiles=%u\n",
            g.library_hits, g.library_creations, g.stage_compiles);
    band_save_library();
    g.ready = 1;]=])
band_replace_live_site("pipeline cleanup" "    ld_flush(LD_FLUSH_SHUTDOWN);" [=[
    ld_flush(LD_FLUSH_SHUTDOWN);
    band_close_translations(g.translations);
    band_close_pipelines(g.pipeline_cache);
    band_close_vertex_compiler(g.worker_compiler);
    g.worker_compiler = NULL;
    band_release_library();
    band_close_vertex_compiler(g.vertex_compiler);
    g.vertex_compiler = NULL;
    g.pipeline_cache = NULL;]=])

# The upload buffers hold dense 32-bit indices. Contiguous triangle lists
# already have the exact D3D index order. Skip the per-index SDK accessor.
band_replace_live_site("triangle index copy" [=[
    if (indexed)
        write_topology_indices(
            prim, (u32*)((u8*)g.ib_mapped + g.ib_used));]=] [=[
    if (indexed) {
        u32 *destination = (u32*)((u8*)g.ib_mapped + g.ib_used);
        if (prim == PRIM_TRIANGLES && dc.refs_remapped &&
            n_tri <= dc.ref_remap.occurrence_capacity)
            memcpy(destination, dc.ref_remap.occurrence_to_unique, (size_t)draw_ib_bytes);
        else
            write_topology_indices(prim, destination);
    }]=])
band_replace_live_site("index stream adapter" "static void fetch_batches_hoisted("
    "#include \"${CMAKE_CURRENT_LIST_DIR}/mesh_stream.h\"\nstatic void fetch_batches_hoisted(")
band_replace_live_site("index stream bounds" [=[
    for (u32 batch = 0; batch < dc.n_arr && dc.fetch_ok; batch++)
        for (u32 i = 0; i < dc.arr[batch].count && dc.fetch_ok; i++)
            push_compact_ref(dc.arr[batch].first + i, 0);]=] [=[
    rsx_vertex_ref fetch_bounds[2];
    int prepared = 0;
    for (u32 batch = 0; batch < dc.n_arr && dc.fetch_ok; batch++)
        for (u32 i = 0; i < dc.arr[batch].count && dc.fetch_ok; i++)
            push_compact_ref(dc.arr[batch].first + i, 0);]=])
band_replace_live_site("prepared fetch range"
    "    rsx_vertex_fetch_plan_prepare(&dc.fetch_plan, dc.refs, dc.n_refs);" [=[
    if (prepared && band_plain_fetch(&dc.fetch_plan))
        rsx_vertex_fetch_plan_prepare(&dc.fetch_plan, fetch_bounds, 2);
    else
        rsx_vertex_fetch_plan_prepare(&dc.fetch_plan, dc.refs, dc.n_refs);]=])
band_replace_live_site("index batches" [=[
        for (u32 batch = 0; batch < dc.n_idx && dc.fetch_ok; batch++) {]=] [=[
        prepared = packed_payload && band_read_index_stream(
            guest_ptr, &index_array, base_index, restart_enabled ? restart_value : UINT32_MAX, fetch_bounds);
        for (u32 batch = 0; !prepared && batch < dc.n_idx && dc.fetch_ok; batch++) {]=])
band_replace_live_site("contiguous vertex arrays" [=[
    dc.n_source_refs = dc.n_refs;
    if (packed_payload && dc.n_refs > 1) {]=] [=[
    const int prepared_indices = dc.n_source_refs != 0;
    if (!prepared_indices) dc.n_source_refs = dc.n_refs;
    if (!prepared_indices && packed_payload && dc.n_refs > 1 && (dc.n_idx || dc.n_arr != 1)) {]=])

# Hoist invariant state only while the same graphics list is recording.
# Every auxiliary pass and reset must invalidate the scene bindings.
band_replace_live_site("scene descriptor heaps" [=[
    ID3D12DescriptorHeap* heaps[] = {g.srv_heap, g.smp_heap};
    g.list->lpVtbl->SetDescriptorHeaps(g.list, 2, heaps);
    const D3D12_GPU_DESCRIPTOR_HANDLE table = srv_table(slots);]=] [=[
    band_bind_scene_pipeline(pso);
    const D3D12_GPU_DESCRIPTOR_HANDLE table = srv_table(slots);]=])
band_replace_live_site("scene pipeline state" [=[
    g.list->lpVtbl->SetPipelineState(g.list, pso);
    g.list->lpVtbl->SetGraphicsRootSignature(g.list, g.rootsig_x);]=] "")
band_replace_live_site("scene topology" [=[
        g.list->lpVtbl->IASetVertexBuffers(g.list, 0, 1, &vbv);
    g.list->lpVtbl->IASetPrimitiveTopology(g.list, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);]=]
    "        g.list->lpVtbl->IASetVertexBuffers(g.list, 0, 1, &vbv);")
foreach(site IN ITEMS "Reset(g.list, g.alloc, NULL)" "SetPipelineState(g.list, g.depth_snapshot_pso)"
                      "SetGraphicsRootSignature(g.list, g.downsample_rootsig)"
                      "SetGraphicsRootSignature(g.list, g_sblit_rs)")
    set(call "    g.list->lpVtbl->${site};")
    band_replace_live_site("scene invalidation for ${site}" "${call}"
        "    g.bound_scene_pipeline = NULL;\n${call}")
endforeach()

include("${CMAKE_CURRENT_LIST_DIR}/scene_bindings.cmake")

# Both stages can be shared across fixed-state variants. The draw's
# constants and UI/depth edits still run after the translated source lookup.
band_replace_live_site("vertex translation" [=[
    const int vi = masked_layout
        ? rsx_vp_decompile_compact_ex(
            vp_uc, vp_instrs * 16, vtex_mask, masked_layout->mask,
            vs_hlsl, sizeof(vs_hlsl))]=] [=[
    const BandShaderOptions vertex_options = {
        0, masked_layout ? masked_layout->mask : 0, vtex_mask, start, vp_branch_bits
    };
    u32 unused_constants = 0;
    const int vi = masked_layout
        ? band_translate_stage(g.translations, &vertex_options, vp_uc, vp_instrs * 16,
                               vs_hlsl, sizeof(vs_hlsl), &unused_constants, band_translate_vertex)]=])
band_replace_live_site("fragment translation" "        fi = rsx_fp_decompile_buffered_ex("
    "        fi = band_translate_fragment(g.translations,")

# BC texture uploads share a heap. Only the cold material lookup can use
# preloaded bytes. Live mutations always run through the SDK refresh path.
band_replace_live_site("texture heap adapter" "static ID3D12Resource* create_texture_mipped("
    "#include \"${CMAKE_CURRENT_LIST_DIR}/texture_heap.h\"\nstatic ID3D12Resource* create_texture_mipped(")
band_replace_live_site("placed texture creation" [=[
    ID3D12Resource* tex = NULL;
    if (FAILED(g.dev->lpVtbl->CreateCommittedResource(g.dev, &hp, D3D12_HEAP_FLAG_NONE, &rd,]=] [=[
    ID3D12Resource* tex = band_place_texture(&rd);
    if (!tex && FAILED(g.dev->lpVtbl->CreateCommittedResource(g.dev, &hp, D3D12_HEAP_FLAG_NONE, &rd,]=])
band_replace_live_site("optional BC source"
    "decode_guest_texture(const rsx_dsp_texture* t, u32 remap)"
    "decode_guest_texture(const rsx_dsp_texture* t, u32 remap, const u8 *preloaded)")
band_replace_live_site("BC payload" "const u8* src = guest_ptr(t->location, t->offset, total);"
    "const u8* src = preloaded ? preloaded : guest_ptr(t->location, t->offset, total);")
band_replace_live_site("live texture source" "decode_guest_texture(texture, remap);"
    "decode_guest_texture(texture, remap, NULL);")
band_replace_live_site("texture adapter" "static u32 texture_srv_slot("
    "#include \"${CMAKE_CURRENT_LIST_DIR}/texture_preload.h\"\nstatic u32 texture_srv_slot(")
# Keep the SDK mapping checks and refresh cadence. The preload reader
# converts BTX1 checksums to the same live key outside the draw loop.
band_replace_live_site("live texture fingerprint" [=[
    /* One hash per cached texture per presented frame.  Word-at-a-time FNV is
     * deliberately cheap; this is a mutation detector, not a content ID. */
    u64 hash = 1469598103934665603ull;
    u32 i = 0;
    for (; i + 8 <= span; i += 8) {
        u64 word;
        memcpy(&word, src + i, sizeof(word));
        hash ^= word;
        hash *= 1099511628211ull;
    }
    for (; i < span; i++) {
        hash ^= src[i];
        hash *= 1099511628211ull;
    }
    *readable = 1;
    return hash;]=] [=[
    *readable = 1;
    return band_texture_fingerprint(src, span);]=])
band_replace_live_site("cold texture upload" "    replacement.tex = decode_guest_texture_profiled(t, remap);"
    "    replacement.tex = band_load_texture(t, remap, replacement.content_hash);")
band_replace_live_site("startup upload fence" "    LD_FLUSH_SHUTDOWN,"
    "    LD_FLUSH_PRELOAD,\n    LD_FLUSH_SHUTDOWN,")
band_replace_live_site("texture preparation" "    g.enabled = 1;" [=[
    band_open_texture_heap();
    // Submit interpreter state changes before gameplay. This records no
    // geometry and shares the existing texture upload retirement fence.
    const size_t primed = band_prime_interpreters(g.pipeline_cache, band_bind_interpreter);
    const u32 initial_upload_bytes = g.upload_used;
    g.texture_cache = band_prepare_textures(band_upload_texture, band_release_texture);
    if (primed || initial_upload_bytes != g.upload_used) ld_flush(LD_FLUSH_PRELOAD);
    if (!g.ready) return -1;
    if (primed) fprintf(stderr, "[pipelines] primed_interpreters=%zu\n", primed);
    g.enabled = 1;]=])
band_replace_live_site("texture presentation" "    g_ld_frames++;\n#if defined(YZ_PERF_PROFILE)" [=[
    if (g.texture_cache) band_finish_texture_frame(g.texture_cache, g_ld_frames + 1);
    if (g.ready) band_prepare_song_frame(g.pipeline_cache, g.texture_cache);
    g_ld_frames++;
#if defined(YZ_PERF_PROFILE)]=])
band_replace_live_site("texture cleanup" "    if (g.dev) g.dev->lpVtbl->Release(g.dev);" [=[
    band_close_textures(g.texture_cache);
    if (g.texture_heap) g.texture_heap->lpVtbl->Release(g.texture_heap);
    if (g.dev) g.dev->lpVtbl->Release(g.dev);]=])

include("${CMAKE_CURRENT_LIST_DIR}/display_output.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/scene_canvas.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/scene_submission.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/static_shaders.cmake")

option(BAND_FRAME_PROFILE "Record per-present Direct3D timings for local analysis" OFF)
option(BAND_TRACK_SHADER_VARIANTS "Census raw fragment variants during profiling" OFF)
if(BAND_FRAME_PROFILE)
    # This diagnostic hashes per-draw constants. On long songs its bounded
    # table fills up and a failed insertion then scans all 16,384 entries.
    if(NOT BAND_TRACK_SHADER_VARIANTS)
        band_replace_live_site("optional fragment census" [=[
    ld_profile_note_fp_variants(
        fp_uc, fp_size, fp_ctrl_key, cube_mask, &rs);]=] "")
    endif()
    band_replace_live_site("present timing state" "static ld_profile_state g_ld_profile;"
        "static ld_profile_state g_ld_profile;\n#define BAND_PROFILE_TEXTURE_UPLOAD 1\nstatic LONGLONG band_present_ticks;\nstatic struct {u64 layout, geometry, pipeline, targets, materials, submit, batches, resident, fresh, streamed, variants, interpreted, direct_ticks, direct_images, copy_ticks, bulk_bytes;} band_scene_cost;")
    # Keep the reported flush cost exclusive of Present, as before.
    band_replace_live_site("exclusive flush duration"
        "const u64 flush_ticks = (u64)(ld_profile_qpc() - flush_begin);"
        "const u64 flush_ticks = (u64)(ld_profile_qpc() - flush_begin - (reason == LD_FLUSH_PRESENT ? band_present_ticks : 0));")
    # Enable renderer counters after the SDK's unrelated SPU sample window.
    band_replace_live_site("renderer counters" "static u64 g_ld_zdepth_srv_binds = 0;"
        "#define YZ_PERF_PROFILE 1\nstatic u64 g_ld_zdepth_srv_binds = 0;")
    band_replace_live_site("per-present timing" "    g_ld_profile.measured_frames++;" [=[
    // A presentation may contain only UI work. Keep the depth binding
    // counter alongside the timing sample to identify focus passes.
    fprintf(stderr, "[band-frame] %u %.3f %llu %llu %llu %.3f %.3f %.3f %.3f %.3f %.3f %.3f %.3f %llu\n",
            frame, frame_ms, (unsigned long long)executed,
            (unsigned long long)g_ld_zdepth_srv_binds,
            (unsigned long long)LD_PROFILE_DELTA(pso_misses),
            ld_profile_ticks_ms(LD_PROFILE_DELTA(vs_compile_qpc) + LD_PROFILE_DELTA(ps_compile_qpc)),
            ld_profile_ticks_ms(LD_PROFILE_DELTA(create_pso_qpc)),
            ld_profile_ticks_ms(LD_PROFILE_DELTA(fence_wait_qpc)),
            ld_profile_ticks_ms(LD_PROFILE_DELTA(sink_end_qpc)),
            ld_profile_ticks_ms(LD_PROFILE_DELTA(vertex_fetch_pack_qpc)),
            ld_profile_ticks_ms(LD_PROFILE_DELTA(flush_qpc)), ld_profile_ticks_ms(band_present_ticks),
            ld_profile_ticks_ms(LD_PROFILE_DELTA(decompile_qpc)),
            (unsigned long long)LD_PROFILE_DELTA(vertex_upload_bytes));
    if (frame_ms > 1000.0 / 60.0)
        fprintf(stderr, "[band-slow-frame] frame=%u texture_ms=%.3f uploads=%llu decodes=%llu pixel_constants_ms=%.3f\n",
                frame, ld_profile_ticks_ms(LD_PROFILE_DELTA(texture_decode_qpc)),
                (unsigned long long)LD_PROFILE_DELTA(texture_upload_bytes),
                (unsigned long long)LD_PROFILE_DELTA(texture_decode_calls),
                ld_profile_ticks_ms(LD_PROFILE_DELTA(ps_constant_upload_qpc)));
    if (frame_ms > 1000.0 / 60.0 && LD_PROFILE_DELTA(texture_decode_calls))
        fprintf(stderr, "[texture-stage] frame=%u direct=%llu direct_ms=%.3f copy_ms=%.3f bulk_bytes=%llu\n",
            frame, band_scene_cost.direct_images, ld_profile_ticks_ms(band_scene_cost.direct_ticks),
            ld_profile_ticks_ms(band_scene_cost.copy_ticks), band_scene_cost.bulk_bytes);
    if (frame_ms > 1000.0 / 60.0 || LD_PROFILE_DELTA(pso_misses) >= 4 ||
        LD_PROFILE_DELTA(vertex_upload_bytes) >= 2u * 1024u * 1024u)
        fprintf(stderr, "[scene-work] frame=%u geometry=%.3f pipeline=%.3f targets=%.3f materials=%.3f submit=%.3f layout=%.3f batches=%.3f resident=%llu fresh=%llu streamed=%llu\n",
            frame, ld_profile_ticks_ms(band_scene_cost.geometry), ld_profile_ticks_ms(band_scene_cost.pipeline),
            ld_profile_ticks_ms(band_scene_cost.targets), ld_profile_ticks_ms(band_scene_cost.materials),
            ld_profile_ticks_ms(band_scene_cost.submit), ld_profile_ticks_ms(band_scene_cost.layout),
            ld_profile_ticks_ms(band_scene_cost.batches), band_scene_cost.resident,
            band_scene_cost.fresh, band_scene_cost.streamed);
    if (band_scene_cost.interpreted || LD_PROFILE_DELTA(pso_misses) >= 4)
        fprintf(stderr, "[variant-work] frame=%u misses=%llu interpreted=%llu build_ms=%.3f translation_ms=%.3f batches_ms=%.3f\n",
            frame, (unsigned long long)LD_PROFILE_DELTA(pso_misses), band_scene_cost.interpreted,
            ld_profile_ticks_ms(band_scene_cost.variants), ld_profile_ticks_ms(LD_PROFILE_DELTA(decompile_qpc)),
            ld_profile_ticks_ms(band_scene_cost.batches));
    memset(&band_scene_cost, 0, sizeof band_scene_cost);
    g_ld_profile.measured_frames++;]=])
endif()
include("${CMAKE_CURRENT_LIST_DIR}/performance_overlay.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/frame_retirement.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/texture_upload.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/surface_lifetime.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/resident_meshes.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/vertex_program.cmake")
include("${CMAKE_CURRENT_LIST_DIR}/live_pipeline.cmake")
if(BAND_FRAME_PROFILE)
    # Attribute individual stalls without adding counters to release builds.
    band_replace_live_site("new pipeline work" "    g.motion_flags[g.n_psos] = g.draw_flags;" [=[
    band_scene_cost.variants += ld_profile_qpc() - decompile_begin;
    if (g.vertex_programs[g.n_psos] || g.pixel_programs[g.n_psos])
        ++band_scene_cost.interpreted;
    g.motion_flags[g.n_psos] = g.draw_flags;]=])
    band_replace_live_site("layout timer" "    ld_current_vertex_layout(&used_layout, &program);"
        "    const LONGLONG band_before_layout = ld_profile_qpc();\n    ld_current_vertex_layout(&used_layout, &program);")
    band_replace_live_site("draw batch timer" "    band_finish_draw();" [=[
    const LONGLONG band_before_batch = ld_profile_qpc();
    band_finish_draw();
    band_scene_cost.batches += ld_profile_qpc() - band_before_batch;]=])
    band_replace_live_site("resident byte counter" "    const LONGLONG fetch_pack_begin = ld_profile_qpc();"
        "    const u32 band_previous_resident_bytes = g.resident_bytes;\n    const LONGLONG fetch_pack_begin = ld_profile_qpc();")
    band_replace_live_site("pipeline timer" "    ID3D12PipelineState* pso = get_pso(program,"
        "    const LONGLONG band_before_pipeline = ld_profile_qpc();\n    ID3D12PipelineState* pso = get_pso(program,")
    band_replace_live_site("binding timer" "    u32 mrt[4] = { target, 0, 0, 0 };"
        "    const LONGLONG band_before_targets = ld_profile_qpc();\n    u32 mrt[4] = { target, 0, 0, 0 };")
    band_replace_live_site("material timer" "    u32 slots[SRV_TABLE_SIZE], smp_slots[SMP_TABLE_SIZE];"
        "    const LONGLONG band_before_material = ld_profile_qpc();\n    u32 slots[SRV_TABLE_SIZE], smp_slots[SMP_TABLE_SIZE];")
    band_replace_live_site("submission timer" "    band_bind_scene_pipeline(pso);"
        "    const LONGLONG band_before_submit = ld_profile_qpc();\n    band_bind_scene_pipeline(pso);")
    band_replace_live_site("slow draw" "    g.vb_used += (u32)draw_vb_bytes;" [=[
    const LONGLONG band_after_submit = ld_profile_qpc();
    band_scene_cost.layout += fetch_pack_begin - band_before_layout;
    band_scene_cost.geometry += band_before_pipeline - fetch_pack_begin;
    band_scene_cost.pipeline += band_before_targets - band_before_pipeline;
    band_scene_cost.targets += band_before_material - band_before_targets;
    band_scene_cost.materials += band_before_submit - band_before_material;
    band_scene_cost.submit += band_after_submit - band_before_submit;
    if (dc.resident.bytes) {
        if (band_previous_resident_bytes != g.resident_bytes) band_scene_cost.fresh += dc.resident.bytes;
        else band_scene_cost.resident += dc.resident.bytes;
    } else band_scene_cost.streamed += draw_vb_bytes;
    if (ld_profile_ticks_ms(band_after_submit - fetch_pack_begin) >= 1.0)
        fprintf(stderr, "[band-slow-draw] frame=%u vertices=%u pack_ms=%.3f pipeline_constants_ms=%.3f targets_ms=%.3f material_ms=%.3f submit_ms=%.3f\n",
            g_ld_frames, dc.n_refs, ld_profile_ticks_ms(band_before_pipeline - fetch_pack_begin),
            ld_profile_ticks_ms(band_before_targets - band_before_pipeline),
            ld_profile_ticks_ms(band_before_material - band_before_targets),
            ld_profile_ticks_ms(band_before_submit - band_before_material),
            ld_profile_ticks_ms(band_after_submit - band_before_submit));
    g.vb_used += (u32)draw_vb_bytes;]=])
endif()
file(GENERATE OUTPUT "${CMAKE_CURRENT_BINARY_DIR}/band_live_draw.inc" CONTENT "${live_code}")
