# Counters belong to the engine producer. Sample totals at direct presentation
# without synchronizing with the GPU or resetting at skipped presents.
band_vk_replace("    double present_slot_seconds;" [=[    double present_slot_seconds;
    unsigned long long traced_draws, upload_bytes, variants;
    unsigned long long state_commands, state_candidates;
    unsigned long long block_uploads, block_levels;
    double translation_seconds, pipeline_seconds, upload_seconds;]=])
band_vk_replace("    if (vk_eng_translate(vs_hlsl, RSX_SHADER_STAGE_VERTEX, &P->vs)) return 0;" [=[    const double translation_start = s_vk.trace_batches ? vk_now_seconds() : 0;
    if (vk_eng_translate(vs_hlsl, RSX_SHADER_STAGE_VERTEX, &P->vs)) return 0;]=])
band_vk_replace("    P->rs = *rs;" [=[    if (s_vk.trace_batches) s_vk.translation_seconds += vk_now_seconds() - translation_start;
    P->rs = *rs;]=])
band_vk_replace("    if (pvkCreateGraphicsPipelines(s_vk.device, VK_NULL_HANDLE, 1, &gci, NULL," [=[    const double pipeline_start = s_vk.trace_batches ? vk_now_seconds() : 0;
    if (pvkCreateGraphicsPipelines(s_vk.device, VK_NULL_HANDLE, 1, &gci, NULL,]=])
band_vk_replace("    return P->variant[topo_idx];" [=[    if (s_vk.trace_batches) {
        s_vk.pipeline_seconds += vk_now_seconds() - pipeline_start;
        ++s_vk.variants;
    }
    return P->variant[topo_idx];]=])
band_vk_replace("    vk_eng_upload_rows(o->im.img, face, mip, w, h, tight, rows, src, row_bytes);" [=[    const double upload_start = s_vk.trace_batches ? vk_now_seconds() : 0;
    vk_eng_upload_rows(o->im.img, face, mip, w, h, tight, rows, src, row_bytes);
    if (s_vk.trace_batches) {
        s_vk.upload_seconds += vk_now_seconds() - upload_start;
        s_vk.upload_bytes += tight * rows;
    }]=])
band_vk_replace("    s_eb.draws++;" [=[    s_eb.draws++;
    if (s_vk.trace_batches) ++s_vk.traced_draws;]=])
band_vk_replace("            const double accepted = vk_now_seconds();" [=[            const double accepted = vk_now_seconds();
            /* An optional presenter thread does not own the producer counters. */
            if (!rsx_present_thread_requested()) {
                RsxSpirvCacheStats translations = {0};
                rsx_hlsl_to_spirv_cache_stats(&translations);
                fprintf(stderr, "[vk-work] %.6f %u %u %.6f %llu %.6f %llu %.6f %llu %llu %llu %llu %llu\n",
                        accepted, translations.translations, translations.disk_hits,
                        s_vk.translation_seconds, s_vk.variants, s_vk.pipeline_seconds,
                        s_vk.upload_bytes, s_vk.upload_seconds, s_vk.traced_draws,
                        s_vk.state_commands, s_vk.state_candidates, s_vk.block_uploads, s_vk.block_levels);
            }]=])
