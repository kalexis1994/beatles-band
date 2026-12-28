# Keep SDK metadata and guest memory access in logical pixels.
band_replace_live_site("canvas adapter" "static u32 surface_get(u32 location,"
    "#include \"${CMAKE_CURRENT_LIST_DIR}/scene_canvas.h\"\nstatic u32 surface_get(u32 location,")
band_replace_live_site("choose startup canvas" "    g.width = width; g.height = height;" [=[
    g.width = width; g.height = height;
    const BandCanvas canvas = band_scene_canvas(width, height, ld_movie_composite_ui_enabled());
    g.canvas_width = canvas.width;
    g.canvas_height = canvas.height;
    fprintf(stderr, "[display] logical=%ux%u canvas=%ux%u\n", width, height, canvas.width, canvas.height);]=])

band_replace_live_site("color allocation" "    rd.Width = want_w; rd.Height = want_h; rd.DepthOrArraySize = 1;" [=[
    const BandCanvas extent = band_canvas_extent(want_w, want_h);
    rd.Width = extent.width; rd.Height = extent.height; rd.DepthOrArraySize = 1;]=])
band_replace_live_site("shared depth" "    drd.Width = width; drd.Height = height; drd.DepthOrArraySize = 1;"
    "    drd.Width = g.canvas_width; drd.Height = g.canvas_height; drd.DepthOrArraySize = 1;")
band_replace_live_site("depth allocation" "    rd.Width = want_w;\n    rd.Height = want_h;" [=[
    const BandCanvas extent = band_canvas_extent(want_w, want_h);
    rd.Width = extent.width;
    rd.Height = extent.height;]=])
band_replace_live_site("depth snapshot" "    snapshot_rd.Width = z->snapshot_w;\n    snapshot_rd.Height = z->snapshot_h;" [=[
    const BandCanvas snapshot = band_canvas_extent(z->snapshot_w, z->snapshot_h);
    snapshot_rd.Width = snapshot.width;
    snapshot_rd.Height = snapshot.height;]=])
band_replace_live_site("resize depth snapshot" "    rd.Width = nw;\n    rd.Height = nh;" [=[
    const BandCanvas extent = band_canvas_extent(nw, nh);
    rd.Width = extent.width;
    rd.Height = extent.height;]=])
band_replace_live_site("snapshot dispatch" [=[
    g.list->lpVtbl->Dispatch(
        g.list, (z->snapshot_w + 7u) / 8u,
        (z->snapshot_h + 7u) / 8u, 1);]=] [=[
    const BandCanvas extent = band_canvas_extent(z->snapshot_w, z->snapshot_h);
    g.list->lpVtbl->Dispatch(g.list, (extent.width + 7u) / 8u, (extent.height + 7u) / 8u, 1);]=])

band_replace_live_site("window allocation" "        rd.Width = w; rd.Height = h; rd.Alignment = 0;" [=[
        const D3D12_RECT window = band_canvas_rect(s, 0, 0, w, h);
        rd.Width = window.right; rd.Height = window.bottom; rd.Alignment = 0;]=])
band_replace_live_site("window copy" "        D3D12_BOX box = { 0, 0, 0, w, h, 1 };" [=[
        const D3D12_RECT window = band_canvas_rect(s, 0, 0, w, h);
        D3D12_BOX box = { 0, 0, 0, window.right, window.bottom, 1 };]=])
band_replace_live_site("scaled transfer viewport" [=[
    D3D12_VIEWPORT vp = { (float)dx, (float)dy, (float)dw, (float)dh, 0.0f, 1.0f };
    D3D12_RECT sc = { (LONG)dx, (LONG)dy, (LONG)(dx + dw), (LONG)(dy + dh) };]=] [=[
    D3D12_RECT sc = band_canvas_rect(d, dx, dy, dw, dh);
    D3D12_VIEWPORT vp = { (float)sc.left, (float)sc.top, (float)(sc.right - sc.left),
                          (float)(sc.bottom - sc.top), 0.0f, 1.0f };]=])
band_replace_live_site("scaled surface resolve" "    if (scaled) {\n        /* Source extent"
    "    if (scaled || band_enlarged(dst) || band_enlarged(&g.surfaces[si])) {\n        /* Source extent")
band_replace_live_site("saved frame transfer" "    if (g.surfaces[di].fmt != g.surfaces[si].fmt) return -5;" [=[
    if (g.surfaces[di].fmt != g.surfaces[si].fmt) return -5;
    if (!band_map_copy(&g.surfaces[si], &g.surfaces[di], &sx, &sy, &dx, &dy, &w, &h))
        return ld_scaled_blit(si, (float)sx, (float)sy, (float)w, (float)h, di, dx, dy, w, h);]=])
band_replace_live_site("physical frame readback" "    const u32 width = surface->w;\n    const u32 height = surface->h;" [=[
    D3D12_RESOURCE_DESC desc;
    rt->lpVtbl->GetDesc(rt, &desc);
    const u32 width = (u32)desc.Width;
    const u32 height = desc.Height;]=])
