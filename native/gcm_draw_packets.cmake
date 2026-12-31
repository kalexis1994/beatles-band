# Separate the draw-engine mirror from the SDK's per-word observers.
# Preserve the original diagnostic path for tracing and legacy renderers.
set(mirror "rsx_live_draw_enabled() || rsx_draw_engine_enabled()) ? 1 : 0;")
string(FIND "${gcm_code}" "${mirror}" mirror_start)
string(FIND "${gcm_code}" "${mirror}" mirror_last REVERSE)
if(mirror_start EQUAL -1 OR NOT mirror_start EQUAL mirror_last)
    message(FATAL_ERROR "Review the GCM word observer list")
endif()
string(REPLACE "${mirror}" "rsx_live_draw_enabled() || getenv(\"RSX_CONST_LOG\")) ? 1 : 0;"
       gcm_code "${gcm_code}")
string(REPLACE "    const int wdiag = gcm_word_diag();"
    "    const int band_observed = gcm_word_diag();\n    const int wdiag = band_observed || rsx_draw_engine_enabled();"
    gcm_code "${gcm_code}")
band_gcm_insert("static void gcm_rsx_process_fifo_unlocked(void)\n{"
    "#include \"gcm_draw_packets.h\"")
band_gcm_insert("            if (!wdiag && count && (subch == 0 || (subch == 1 && !s1_2d)) &&" [=[
            if (!band_observed && !legacy_state_live && !subch &&
                band_draw_packet(&s_state, s_fifo_getoff, method, count, type)) {
                s_fifo_getoff += 4 + count * 4;
                continue;
            }]=])
