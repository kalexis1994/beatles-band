#pragma once
#include "material_stages.h"

static int band_translate_vertex(const BandShaderOptions *options, const u8 *code, u32 size,
                                 char *output, u32 capacity, u32 *constants) {
    (void)constants;
    return rsx_vp_decompile_compact_ex(code, size, options->texture_mask,
                                        options->control, output, capacity);
}

// The renderer's compact input layout is uniquely determined by its mask.
// Only scalar render state crosses the disk boundary, never D3D descriptors.
typedef struct BandPipelineState {
    u32 words[32];
    u32 attribute_mask;
} BandPipelineState;
_Static_assert(sizeof(render_state_t) == sizeof(((BandPipelineState *)0)->words),
               "Review the render state schema and bump the pipeline cache version");
_Static_assert(sizeof(BandPipelineState) == 132, "Pipeline state ABI mismatch");
_Static_assert(offsetof(render_state_t, rt_fp16) == 18 * sizeof(u32) &&
               offsetof(render_state_t, rt_count) == 19 * sizeof(u32), "Review recipe stage targets");
_Static_assert(offsetof(render_state_t, blend_enable) == 4 * sizeof(u32) &&
               offsetof(render_state_t, depth_test) == 11 * sizeof(u32) &&
               offsetof(render_state_t, cull_enable) == 14 * sizeof(u32) &&
               offsetof(render_state_t, stencil_enable) == 20 * sizeof(u32) &&
               offsetof(render_state_t, bs_func) == 28 * sizeof(u32), "Review render_state.rs");
extern void band_normalize_render_state(u32 words[32]);

static void band_normalize_pipeline(render_state_t *state) {
    u32 words[32];
    memcpy(words, state, sizeof words);
    band_normalize_render_state(words);
    memcpy(state, words, sizeof words);
}

typedef void *(*BandCreatePipeline)(const BandPipelineState *, const char *, const char *);
typedef void (*BandPresentStartup)(const u8 *, u32, u32);
extern void band_present_startup(const u8 *pixels, u32 width, u32 height);
extern void *band_prepare_pipelines(BandCreatePipeline create, void (*release)(void *),
                                    BandPresentStartup present, uint16_t language, _Bool enabled,
                                    _Bool (*preparing_new)(void), u32 version,
                                    int (*translate)(_Bool, u32, u32, u32, const u8 *, u32, u8 *, u32),
                                    int (*compile)(_Bool, _Bool, const u8 *, u32, u64 *),
                                    u32 (*probe)(_Bool, _Bool, const u8 *, u32),
                                    void *(*build)(const BandPipelineState *, const char *, const char *, _Bool),
                                    void (*promote)(u32, void *, void *));
extern void *band_find_pipeline(void *session, const BandPipelineState *state,
                                const char *vertex, const char *pixel);
extern void band_record_pipeline(void *session, void *owned_pipeline);
extern void band_close_pipelines(void *session);
extern size_t band_prime_interpreters(const void *session, void (*bind)(void *));
static void band_bind_interpreter(void *pipeline) {
    g.list->lpVtbl->SetPipelineState(g.list, pipeline);
}
extern void band_prepare_song_frame(void *pipelines, void *textures);

extern char *band_scene_filter(const char *source, size_t length, u32 target);
extern u32 band_live_pipeline_slot(const void *session, u64 key);
extern void band_index_live_pipeline(void *session, u64 key, u32 slot);
extern void band_release_filter(char *shader);

// Transform after recipe lookup, before bytecode lookup. Both warmup and
// live draws use the same variant, including when loading old recipes.
static ID3D12PipelineState *band_compile_recipe(const char *vertex, const char *pixel,
                                                const render_state_t *state,
                                                const rsx_vertex_layout_plan *layout, int packed) {
    if (strstr(pixel, "rsx_tex[6].Sample(")) {
        char *filtered = band_scene_filter(pixel, strlen(pixel), state->rt_fp16);
        if (filtered) {
            ID3D12PipelineState *pipeline = build_pso(vertex, filtered, state, layout, packed);
            band_release_filter(filtered);
            if (pipeline) return pipeline;
            fprintf(stderr, "[stage-filter] Cannot compile scene filter, using original shader\n");
        }
    }
    return build_pso(vertex, pixel, state, layout, packed);
}

static void *band_rebuild_pipeline(const BandPipelineState *state, const char *vertex,
                                   const char *pixel) {
    render_state_t rs;
    memcpy(&rs, state->words, sizeof rs);
    if (rs.rt_count > 4 || state->attribute_mask > 0xffffu) return NULL;
    rsx_vertex_layout_plan layout;
    rsx_vertex_layout_plan_init(&layout, state->attribute_mask);
    return band_compile_recipe(vertex, pixel, &rs, &layout, 1);
}

static void band_release_pipeline(void *handle) {
    ID3D12PipelineState *pipeline = handle;
    pipeline->lpVtbl->Release(pipeline);
}

#include "live_pipeline.h"

static ID3D12PipelineState *band_build_pipeline(const char *vertex, const char *pixel,
                                                const render_state_t *rs,
                                                const rsx_vertex_layout_plan *layout, int packed) {
    if (!g.pipeline_cache || !layout || !packed)
        return band_compile_recipe(vertex, pixel, rs, layout, packed);

    // Buffered shaders read the alpha reference from the current draw.
    render_state_t fixed = *rs;
    fixed.alpha_ref_raw = fixed.alpha_ref_format = 0;
    BandPipelineState state;
    memcpy(state.words, &fixed, sizeof fixed);
    state.attribute_mask = layout->mask;
    ID3D12PipelineState *pipeline = band_find_pipeline(g.pipeline_cache, &state, vertex, pixel);
    if (pipeline) {
        pipeline->lpVtbl->AddRef(pipeline);
        return pipeline;
    }
    const u32 start = g_ld_current_pso.vp_start;
    const u32 count = g_ld_current_pso.vp_instrs;
    if (g.n_psos < MAX_PSOS && start < RSX_DSP_VP_INSTR && count <= RSX_DSP_VP_INSTR - start)
        pipeline = band_queue_live(g.pipeline_cache, g.n_psos, &g.rsx.vp[start * 4],
                                   count * 4, &g.vertex_programs[g.n_psos], &g.pixel_programs[g.n_psos]);
    if (pipeline) {
        pipeline->lpVtbl->AddRef(pipeline);
        return pipeline;
    }
    const u32 before = g.stage_compiles;
    pipeline = band_compile_recipe(vertex, pixel, rs, layout, packed);
    if (before != g.stage_compiles)
        fprintf(stderr, "[pipelines] live_shader_compiles=%u\n", g.stage_compiles - before);
    if (pipeline) {
        pipeline->lpVtbl->AddRef(pipeline);
        band_record_pipeline(g.pipeline_cache, pipeline);
    }
    return pipeline;
}
