# Keep immutable vertex slices separate from both transient recording slots.
band_vk_replace("    vk_buffer        vb, ib, ub, sb;" [=[    vk_buffer        vb, ib, ub, sb;
    vk_buffer mesh_buffer;
    void *mesh_cache;
    unsigned long long mesh_reuse_bytes, mesh_vertex_bytes, mesh_fetches;]=])
band_vk_replace("static int vk_eb_on(void)\n{"
    "#include \"vulkan_resident_meshes.h\"\nstatic int vk_eb_on(void)\n{")
band_vk_replace("    band_vk_open_spare(&pci);"
    "    band_vk_open_spare(&pci);\n    band_vk_open_vertex_storage();")
band_vk_replace("    band_vk_close_spare();\n    vk_destroy_buffer(&s_eb.vb);"
    [=[    band_vk_close_spare();
    band_close_meshes(s_eb.mesh_cache);
    vk_destroy_buffer(&s_eb.mesh_buffer);
    vk_destroy_buffer(&s_eb.vb);]=])
band_vk_replace("    VkDeviceSize voff = 0, ioff = 0;" [=[    VkDeviceSize voff = 0, ioff = 0;
    const bool resident = band_vk_mesh_offset(vertices, vbytes, &voff);]=])
band_vk_replace("            voff = vk_eb_take(&vh, VK_EB_VB_BYTES, vbytes, 16u);"
    "            if (!resident) voff = vk_eb_take(&vh, VK_EB_VB_BYTES, vbytes, 16u);")
band_vk_replace("        memcpy((u8*)s_eb.vb.ptr + voff, vertices, (size_t)vbytes);"
    "        if (!resident) memcpy((u8*)s_eb.vb.ptr + voff, vertices, (size_t)vbytes);")
band_vk_replace("        vbuf = s_eb.vb.buf; ibuf = s_eb.ib.buf;"
    "        vbuf = resident ? s_eb.mesh_buffer.buf : s_eb.vb.buf; ibuf = s_eb.ib.buf;")
