# All triangle indices share one upload resource. Keep the binding alive
# across consecutive draws and select the range in DrawIndexedInstanced.
band_replace_live_site("index ring view" [=[
        D3D12_INDEX_BUFFER_VIEW ibv;
        ibv.BufferLocation =
            g.ib->lpVtbl->GetGPUVirtualAddress(g.ib) + g.ib_used;
        ibv.SizeInBytes = (u32)draw_ib_bytes;
        ibv.Format = DXGI_FORMAT_R32_UINT;
        g.list->lpVtbl->IASetIndexBuffer(g.list, &ibv);
        g.list->lpVtbl->DrawIndexedInstanced(
            g.list, n_tri, 1, 0, 0, 0);]=] [=[
        band_draw_indexed(n_tri);]=])

# The sampler ring is immutable during recording. SRV contents can change
# when a texture is replaced, so their tables are still rebuilt per draw.
band_replace_live_site("scene sampler" [=[
    g.list->lpVtbl->SetGraphicsRootDescriptorTable(g.list, 2, stbl);]=] "")
band_replace_live_site("scene raster state" [=[
    g.list->lpVtbl->RSSetViewports(g.list, 1, &dvp);
    g.list->lpVtbl->RSSetScissorRects(g.list, 1, &sc);
    /* Dynamic stencil reference (kept out of the PSO key on purpose). */
    g.list->lpVtbl->OMSetStencilRef(
        g.list, rsx_dsp_reg(&g.rsx, M_STENCIL_FUNC_REF) & 0xFFu);]=] [=[
    band_bind_scene_raster(&dvp, &sc, rsx_dsp_reg(&g.rsx, M_STENCIL_FUNC_REF) & 0xFFu, stbl);]=])
