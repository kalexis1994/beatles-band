band_replace_live_site("performance adapter" "    ld_open_info_queue();" [=[
    {
        LUID luid = {0};
        g.dev->lpVtbl->GetAdapterLuid(g.dev, &luid);
        factory->lpVtbl->EnumAdapterByLuid(factory, luid, &IID_IDXGIAdapter3,
                                          (void **)&g.performance_adapter);
        QueryPerformanceFrequency(&g.performance_frequency);
    }
    ld_open_info_queue();]=])
band_replace_live_site("performance cleanup" "    band_close_output();" [=[
    if (g.performance_adapter) g.performance_adapter->lpVtbl->Release(g.performance_adapter);
    g.performance_adapter = NULL;
    band_close_output();]=])
band_replace_live_site("performance wait start" [=[
        wait_result = WaitForSingleObject(g.fence_event, INFINITE);]=] [=[
        LARGE_INTEGER wait_started;
        if (g.performance_enabled) QueryPerformanceCounter(&wait_started);
        wait_result = WaitForSingleObject(g.fence_event, INFINITE);]=])
band_replace_live_site("performance wait end" [=[
        after = g.fence->lpVtbl->GetCompletedValue(g.fence);]=] [=[
        if (g.performance_enabled) {
            LARGE_INTEGER finished;
            QueryPerformanceCounter(&finished);
            g.performance_wait += finished.QuadPart - wait_started.QuadPart;
        }
        after = g.fence->lpVtbl->GetCompletedValue(g.fence);]=])
foreach(reason IN ITEMS MOVIE_PRESENT PRESENT)
    band_replace_live_site("performance panel ${reason}" "    ld_flush(LD_FLUSH_${reason});"
        "    band_draw_performance(bbi);\n    ld_flush(LD_FLUSH_${reason});")
endforeach()
foreach(frame IN ITEMS "g_ld_frames" "g_ld_frames + 1u")
    band_replace_live_site("performance sample ${frame}" "            ld_present_measure_record(${frame});"
        "            { band_measure_performance(); ld_present_measure_record(${frame}); }")
endforeach()
