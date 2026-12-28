band_vk_replace("static u32 vk_eng_color_target_create(void* user,"
    "#include \"vulkan_texture_layout.h\"\nstatic u32 vk_eng_color_target_create(void* user,")
band_vk_replace([=[    if (vk_begin()) goto fail;
    vk_barrier_image(o->im.img, VK_IMAGE_ASPECT_COLOR_BIT, VK_IMAGE_LAYOUT_UNDEFINED);
    if (vk_submit_and_wait()) goto fail;]=]
    "    if (band_vk_initialize_texture(o->im.img)) goto fail;")

# The SDK submits each attachment clear synchronously. A subsequent upload,
# draw or readback already records the appropriate GPU dependency.
foreach(aspect IN ITEMS VK_IMAGE_ASPECT_COLOR_BIT s_vk.depth_aspect)
    band_vk_replace("    if (vk_begin()) { vk_eng_release(user, hd); return 0; }\n    vk_barrier_image(o->im.img, ${aspect}, VK_IMAGE_LAYOUT_UNDEFINED);"
        "    if (band_vk_begin_image(o->im.img, ${aspect})) { vk_eng_release(user, hd); return 0; }")
endforeach()
foreach(clear IN ITEMS
        "pvkCmdClearColorImage(s_vk.cmd, o->im.img, VK_IMAGE_LAYOUT_GENERAL, &zero, 1, &r);"
        "pvkCmdClearDepthStencilImage(s_vk.cmd, o->im.img, VK_IMAGE_LAYOUT_GENERAL, &far_plane, 1, &r);")
    band_vk_replace("    ${clear}\n    if (vk_submit_and_wait()) { vk_eng_release(user, hd); return 0; }"
        "    ${clear}\n    if (band_vk_finish_image()) { vk_eng_release(user, hd); return 0; }")
endforeach()

band_vk_replace("static int vk_eb_upload(VkImage img, VkBufferImageCopy* region, const void* src, size_t tight,\n                        u32 rows, u32 row_bytes)\n{"
    "#include \"vulkan_block_upload.h\"\nstatic int vk_eb_upload(VkImage img, VkBufferImageCopy* region, const void* src, size_t tight,\n                        u32 rows, u32 row_bytes)\n{")
band_vk_replace([=[    for (u32 y = 0; y < rows; y++)
        memcpy((u8*)s_eb.sb.ptr + off + (size_t)y * tight, (const u8*)src + (size_t)y * row_bytes, tight);]=]
    [=[    u8 *dst = (u8*)s_eb.sb.ptr + off;
    if (tight == row_bytes) memcpy(dst, src, bytes);
    else for (u32 y = 0; y < rows; y++)
        memcpy(dst + (size_t)y * tight, (const u8*)src + (size_t)y * row_bytes, tight);]=])

band_vk_replace("    u32 material_filter;" [=[    u32 material_filter;
    vk_buffer tile_capture;
    u64 tile_serial;
    u32 tile_surface;]=])
band_vk_replace("    vk_destroy_buffer(&s_rb_stage);" [=[    vk_destroy_buffer(&s_rb_stage);
    vk_destroy_buffer(&s_vk.tile_capture);
    s_vk.tile_serial = 0;]=])
band_vk_replace("    vk_eng_upload_region(o->im.img, 0, 0, x, y, w, h,"
    "    if (surface == s_vk.tile_surface) s_vk.tile_serial = 0;\n    vk_eng_upload_region(o->im.img, 0, 0, x, y, w, h,")
band_vk_replace("static void vk_eng_readback(void* user,"
    "#include \"vulkan_readback.h\"\n#include \"vulkan_color_copy.h\"\nstatic void vk_eng_readback(void* user,")
