// Owned by the SDK device. Each upload is retired by the corresponding
// present fence before the host writes to that slot again.
struct {
    VkDescriptorSetLayout bindings;
    VkDescriptorPool pool;
    VkPipelineLayout layout;
    VkPipeline pipeline;
    VkDescriptorSet sets[VK_PRESENT_SLOTS];
    vk_buffer pixels[VK_PRESENT_SLOTS];
} panel;
