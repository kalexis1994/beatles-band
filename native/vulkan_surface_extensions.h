#pragma once

// Gamescope WSI can enable VK_EXT_swapchain_maintenance1 during device
// creation. Its instance dependencies must already be enabled by then.
static VkResult band_vk_create_instance(const VkInstanceCreateInfo *requested, VkInstance *instance) {
    static const char *const dependencies[] = {
        "VK_KHR_get_physical_device_properties2", "VK_KHR_get_surface_capabilities2",
        "VK_EXT_surface_maintenance1"
    };
    enum { EXTRA = sizeof(dependencies) / sizeof(dependencies[0]) };
    const char *names[sizeof(s_vk.inst_exts) / sizeof(s_vk.inst_exts[0]) + EXTRA];
    uint32_t count = requested->enabledExtensionCount;
    if (!count || count > sizeof(names) / sizeof(names[0]) - EXTRA)
        return pvkCreateInstance(requested, NULL, instance);
    memcpy(names, requested->ppEnabledExtensionNames, count * sizeof(*names));

    uint32_t available = 0;
    if (pvkEnumerateInstanceExtensionProperties(NULL, &available, NULL) != VK_SUCCESS ||
        !available || available > 4096)
        return pvkCreateInstance(requested, NULL, instance);
    VkExtensionProperties *properties = calloc(available, sizeof(*properties));
    if (!properties) return pvkCreateInstance(requested, NULL, instance);
    int supported = pvkEnumerateInstanceExtensionProperties(NULL, &available, properties) == VK_SUCCESS;
    for (unsigned i = 0; supported && i < EXTRA; ++i) {
        uint32_t j = 0;
        while (j < count && strcmp(names[j], dependencies[i])) ++j;
        if (j < count) continue;
        j = 0;
        while (j < available && strcmp(properties[j].extensionName, dependencies[i])) ++j;
        if (j == available) supported = 0;
        else names[count++] = dependencies[i];
    }
    free(properties);
    if (supported && count > requested->enabledExtensionCount) {
        VkInstanceCreateInfo extended = *requested;
        extended.enabledExtensionCount = count;
        extended.ppEnabledExtensionNames = names;
        if (pvkCreateInstance(&extended, NULL, instance) == VK_SUCCESS) return VK_SUCCESS;
        VK_LOG("optional surface extensions rejected, retrying the SDL extension list\n");
    }
    return pvkCreateInstance(requested, NULL, instance);
}
