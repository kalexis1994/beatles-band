# Keep the SDK's exact view keys and descriptor offsets. Only a full table
# chooses a replacement, and failed allocations leave the prior owner intact.
band_replace_live_site("surface ages" "    u32                        n_surfaces;" [=[
    u32                        n_surfaces;
    u32 color_used[MAX_SURFACES], depth_used[MAX_SURFACES], recycled_colors;]=])
band_replace_live_site("surface adapter" "static u32 surface_get(u32 location,"
    "#include \"${CMAKE_CURRENT_LIST_DIR}/surface_lifetime.h\"\nstatic u32 surface_get(u32 location,")
band_replace_live_site("color reuse" [=[
            g.surfaces[i].fmt == want_fmt)
            return i;]=] [=[
            g.surfaces[i].fmt == want_fmt) {
            g.color_used[i] = g_ld_frames;
            return i;
        }]=])
band_replace_live_site("color capacity" "    if (g.n_surfaces >= MAX_SURFACES) {" [=[
    slot = band_color_slot();
    if (slot == LD_INVALID_SURFACE) {]=])
band_replace_live_site("color insertion" "    slot = g.n_surfaces;" "")
band_replace_live_site("failed color allocation"
    "        return slot < g.n_surfaces && s->tex ? slot : LD_INVALID_SURFACE;"
    "        return LD_INVALID_SURFACE;")
band_replace_live_site("color retirement" [=[
    if (s->tex)
        retire_texture(s->tex);
    if (s->fb_tex) {                 /* sized for the old resource */
        retire_texture(s->fb_tex);
        s->fb_tex = NULL;
    }
    for (u32 j = 0; j < LD_SWIN_PER; j++)   /* windows are sized and typed for the old resource */
        if (s->swin[j].tex) { retire_texture(s->swin[j].tex); s->swin[j].tex = NULL; }
    s->tex = replacement;]=] "    band_replace_color(slot, replacement);")
band_replace_live_site("color sampling" "        } else if (sampled >= 0) {" [=[
        } else if (sampled >= 0) {
            g.color_used[sampled] = g_ld_frames;]=])
band_replace_live_site("scaled copy input" "    const u32 slot = surface_get(db->location,"
    "    g.color_used[si] = g_ld_frames;\n    const u32 slot = surface_get(db->location,")
band_replace_live_site("presented surface" "    surface_t* presented_surface = &g.surfaces[target];"
    "    g.color_used[target] = g_ld_frames;\n    surface_t* presented_surface = &g.surfaces[target];")
band_replace_live_site("release surface companions" [=[
    for (u32 i = 0; i < g.n_surfaces; i++) if (g.surfaces[i].tex) g.surfaces[i].tex->lpVtbl->Release(g.surfaces[i].tex);]=] [=[
    for (u32 i = 0; i < g.n_surfaces; i++) {
        surface_t *s = &g.surfaces[i];
        if (s->tex) s->tex->lpVtbl->Release(s->tex);
        if (s->fb_tex) s->fb_tex->lpVtbl->Release(s->fb_tex);
        for (u32 j = 0; j < LD_SWIN_PER; ++j)
            if (s->swin[j].tex) s->swin[j].tex->lpVtbl->Release(s->swin[j].tex);
    }]=])

band_replace_live_site("depth reuse" "                zdepth_grow_snapshot(i, rt_w, rt_h);"
    "                g.depth_used[i] = g_ld_frames;\n                zdepth_grow_snapshot(i, rt_w, rt_h);")
band_replace_live_site("depth sampling" "    zdepth_t* z = &g.zdepths[slot - 1];"
    "    g.depth_used[slot - 1] = g_ld_frames;\n    zdepth_t* z = &g.zdepths[slot - 1];")
band_replace_live_site("depth capacity" [=[
        if (g.n_zdepths >= MAX_SURFACES) {
            fprintf(stderr, "[zetatrack] live cache full; shared fallback\n");
            return 0;
        }
        slot = g.n_zdepths;]=] [=[
        slot = g.n_zdepths < MAX_SURFACES ? g.n_zdepths :
            band_idle_target(&g.depth_used, 0, g_ld_frames, g.retained_frames);
        if (slot == LD_INVALID_SURFACE) {
            fprintf(stderr, "[zetatrack] all depth targets active; shared fallback\n");
            return 0;
        }]=])
band_replace_live_site("defer depth retirement until successful allocation" [=[
        if (old->tex) {
            /* Draws already recorded in the open command list may still
             * reference this DSV.  D3D12 command lists do not retain resource
             * lifetimes for the application, so release it only after the
             * next submit/fence completes. */
            retire_texture(old->tex);
            old->tex = NULL;
        }
        if (old->snapshot) {
            retire_texture(old->snapshot);
            old->snapshot = NULL;
        }]=] "")
band_replace_live_site("depth replacement" "    zdepth_t* z = &g.zdepths[slot];"
    "    zdepth_t* z = &g.zdepths[slot];\n    ID3D12Resource* replacement = NULL;")
band_replace_live_site("depth allocation output" "(void**)&z->tex);" "(void**)&replacement);")
band_replace_live_site("depth ownership transfer" [=[
        z->tex = NULL;
        return 0;
    }
    z->location = location;]=] [=[
        return 0;
    }
    band_replace_depth(slot, replacement);
    z->location = location;]=])
