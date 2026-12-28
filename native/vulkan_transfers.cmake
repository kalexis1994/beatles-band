band_vk_replace("static u32 vk_eng_texture_create(void* user,"
    "#include \"vulkan_texture_layout.h\"\nstatic u32 vk_eng_texture_create(void* user,")
band_vk_replace([=[    if (vk_begin()) goto fail;
    vk_barrier_image(o->im.img, VK_IMAGE_ASPECT_COLOR_BIT, VK_IMAGE_LAYOUT_UNDEFINED);
    if (vk_submit_and_wait()) goto fail;]=]
    "    if (band_vk_initialize_texture(o->im.img)) goto fail;")

band_vk_replace("    int material_filter;" [=[    int material_filter;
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
