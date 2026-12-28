# Cache only state set by the engine within the active graphics pass.
# Descriptor and geometry bindings still belong to each individual draw.
band_vk_replace("    VkRenderPass active_pass;" [=[    BandVkDrawState recorded;
    VkRenderPass active_pass;]=])
band_vk_replace("#include \"rsx_shader_spirv.h\""
    "#include \"rsx_shader_spirv.h\"\n#include \"vulkan_draw_state.h\"")
band_vk_replace([=[    pvkCmdBindPipeline(s_vk.cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, pipe);
    VkViewport vp = { 0.0f, 0.0f, (float)w, (float)h, 0.0f, 1.0f };]=]
    "    VkViewport vp = { 0.0f, 0.0f, (float)w, (float)h, 0.0f, 1.0f };")
band_vk_replace([=[    pvkCmdSetViewport(s_vk.cmd, 0, 1, &vp);
    pvkCmdSetScissor(s_vk.cmd, 0, 1, &sc);
    pvkCmdSetStencilReference(s_vk.cmd, VK_STENCIL_FACE_FRONT_AND_BACK, s_e2.stencil_ref & 0xFFu);
    pvkCmdSetBlendConstants(s_vk.cmd, s_e2.blend_color);
    if (s_vk.depth_bounds_ok)
        pvkCmdSetDepthBounds(s_vk.cmd, s_e2.depth_bounds[0], s_e2.depth_bounds[1]);
    pvkCmdSetDepthBias(s_vk.cmd, s_e2.depth_bias[0], 0.0f, s_e2.depth_bias[1]);]=]
    "    band_vk_apply_draw_state(pipe, vp, sc);")
