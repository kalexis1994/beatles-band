#include <assert.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef int VkResult;
typedef unsigned VkInstance;
typedef struct { const char *extensionName; } VkExtensionProperties;
typedef struct {
    uint32_t enabledExtensionCount;
    const char *const *ppEnabledExtensionNames;
} VkInstanceCreateInfo;
enum { VK_SUCCESS = 0 };
#define VK_LOG(...) ((void)0)
static struct { const char *inst_exts[16]; } s_vk;
static const char *names[] = {
    "VK_KHR_surface", "VK_KHR_get_physical_device_properties2",
    "VK_KHR_get_surface_capabilities2", "VK_EXT_surface_maintenance1"
};
static uint32_t available, calls, last_count;
static int reject_extended;

static VkResult pvkEnumerateInstanceExtensionProperties(const char *layer, uint32_t *count,
                                                       VkExtensionProperties *properties) {
    assert(!layer);
    if (properties) {
        assert(*count == available);
        for (uint32_t i = 0; i < available; ++i)
            properties[i].extensionName = names[i + 1];
    }
    *count = available;
    return VK_SUCCESS;
}

static VkResult pvkCreateInstance(const VkInstanceCreateInfo *info, void *allocator, VkInstance *out) {
    assert(!allocator && out);
    ++calls;
    last_count = info->enabledExtensionCount;
    assert(last_count <= 4);
    for (uint32_t i = 0; i < last_count; ++i)
        assert(!strcmp(info->ppEnabledExtensionNames[i], names[i]));
    return reject_extended && last_count == 4 ? -1 : VK_SUCCESS;
}

#include "vulkan_surface_extensions.h"

int main(void) {
    VkInstance instance;
    VkInstanceCreateInfo request = {0, NULL};
    assert(!band_vk_create_instance(&request, &instance) && !last_count);
    memcpy(s_vk.inst_exts, names, sizeof(names));
    request = (VkInstanceCreateInfo){1, s_vk.inst_exts};
    available = 1;
    assert(!band_vk_create_instance(&request, &instance) && last_count == 1);
    available = 3;
    assert(!band_vk_create_instance(&request, &instance) && last_count == 4);
    assert(request.enabledExtensionCount == 1 && request.ppEnabledExtensionNames == s_vk.inst_exts);
    request.enabledExtensionCount = 2;
    assert(!band_vk_create_instance(&request, &instance) && last_count == 4);
    reject_extended = 1;
    calls = 0;
    assert(!band_vk_create_instance(&request, &instance) && last_count == 2 && calls == 2);
    return 0;
}
