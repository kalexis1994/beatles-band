#pragma once

// Conversion targets are sampled through the SDK's normal component remap.
// One color image per depth target is sufficient on the ordered graphics queue.
static u32 band_vk_packed_image(u32 depth, u32 w, u32 h) {
    const u32 handle = vk_eng_alloc();
    if (!handle) return 0;
    vk_eng_obj *image = &s_eobj[handle];
    if (vk_create_image(&image->im, VK_FORMAT_R8G8B8A8_UNORM, w, h,
                        VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_STORAGE_BIT,
                        VK_IMAGE_ASPECT_COLOR_BIT)) {
        vk_destroy_image(&image->im);
        return 0;
    }
    image->kind = VK_ENG_COLOR;
    image->fmt = VK_FORMAT_R8G8B8A8_UNORM;
    image->packed_source = depth;
    image->bpp = 4;
    image->w = w;
    image->h = h;
    return handle;
}

static VkDescriptorSet band_vk_depth_set(VkImageView source, VkImageView output) {
    const VkDescriptorSetAllocateInfo allocate = {
        .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO,
        .descriptorPool = s_eb.pool, .descriptorSetCount = 1, .pSetLayouts = &s_vk.depth_bindings
    };
    VkDescriptorSet set;
    if (pvkAllocateDescriptorSets(s_vk.device, &allocate, &set) != VK_SUCCESS)
        return VK_NULL_HANDLE;
    s_eb.sets++;
    const VkDescriptorImageInfo images[] = {
        { VK_NULL_HANDLE, source, VK_IMAGE_LAYOUT_GENERAL },
        { VK_NULL_HANDLE, output, VK_IMAGE_LAYOUT_GENERAL }
    };
    const VkWriteDescriptorSet writes[] = {
        { .sType = VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET, .dstSet = set, .dstBinding = 0,
          .descriptorCount = 1, .descriptorType = VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE, .pImageInfo = images },
        { .sType = VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET, .dstSet = set, .dstBinding = 1,
          .descriptorCount = 1, .descriptorType = VK_DESCRIPTOR_TYPE_STORAGE_IMAGE, .pImageInfo = images + 1 }
    };
    pvkUpdateDescriptorSets(s_vk.device, 2, writes, 0, NULL);
    return set;
}

// Called only after the engine verifies Z24S8, matching pitch and linear
// layout. Returning zero retains the SDK's CPU conversion for unsupported reads.
static u32 band_vk_depth_as_color(void *user, u32 depth, u32 w, u32 h, u32 format) {
    vk_eng_obj *source = vk_eng_get(depth, VK_ENG_DEPTH);
    if (!source || !source->depth_view || !w || !h || w > source->w || h > source->h ||
        format != 0x85u || !vk_eb_active() || s_eb.sets >= VK_EB_MAX_SETS ||
        !band_vk_depth_pipeline()) return 0;

    u32 handle = source->packed_color;
    vk_eng_obj *output = vk_eng_get(handle, VK_ENG_COLOR);
    const int fresh = !output || output->packed_source != depth || output->w != w || output->h != h;
    if (fresh) {
        handle = band_vk_packed_image(depth, w, h);
        if (!handle) return 0;
        output = &s_eobj[handle];
    }
    band_vk_end_pass();
    if (!s_eb_pending && vk_begin()) {
        if (fresh) vk_eng_release(user, handle);
        return 0;
    }
    VkDescriptorSet set = band_vk_depth_set(source->depth_view, output->im.view);
    if (!set) {
        if (fresh) vk_eng_release(user, handle);
        return 0;
    }
    vk_barrier_image(source->im.img, s_vk.depth_aspect, VK_IMAGE_LAYOUT_GENERAL);
    vk_barrier_image(output->im.img, VK_IMAGE_ASPECT_COLOR_BIT,
                     fresh ? VK_IMAGE_LAYOUT_UNDEFINED : VK_IMAGE_LAYOUT_GENERAL);
    pvkCmdBindPipeline(s_vk.cmd, VK_PIPELINE_BIND_POINT_COMPUTE, s_vk.depth_pipeline);
    pvkCmdBindDescriptorSets(s_vk.cmd, VK_PIPELINE_BIND_POINT_COMPUTE, s_vk.depth_layout,
                             0, 1, &set, 0, NULL);
    pvkCmdDispatch(s_vk.cmd, (w + 15) / 16, (h + 15) / 16, 1);
    vk_barrier_image(output->im.img, VK_IMAGE_ASPECT_COLOR_BIT, VK_IMAGE_LAYOUT_GENERAL);
    source->packed_color = handle;
    vk_eb_recorded();
    return handle;
}
