//! Host rendering decisions shared with the live RSX adapter.
#[allow(unsafe_code)]
mod blit;
#[cfg(any(windows, target_os = "linux", test))]
mod cache_writer;
#[allow(unsafe_code)]
mod color_copy;
#[allow(unsafe_code)]
mod color_readback;
#[allow(unsafe_code)]
mod command_batches;
#[cfg(any(windows, target_os = "linux", test))]
mod disc_materials;
#[cfg(any(windows, test))]
#[allow(unsafe_code)]
mod hdr;
#[cfg(any(windows, test))]
mod motion;
#[allow(unsafe_code)]
mod packed_depth;
#[cfg(any(windows, test))]
mod pipeline_cache;
#[allow(unsafe_code)]
mod presentation;
#[allow(unsafe_code)]
mod sampling;
#[cfg(any(windows, test))]
mod scene_filter;
#[cfg(any(windows, test))]
#[allow(unsafe_code)]
mod shader_translation;
#[cfg(any(windows, test))]
mod song_preload;
#[cfg(any(windows, test))]
#[allow(unsafe_code)]
mod surface_lifetime;
#[allow(unsafe_code)]
mod texture_fingerprint;
#[cfg(any(windows, test))]
#[allow(unsafe_code)]
mod texture_heap;
#[cfg(any(windows, test))]
mod texture_preload;
#[cfg(any(windows, test))]
mod texture_upload;
mod transform_upload;
#[allow(unsafe_code)]
mod vertices;
#[cfg(any(target_os = "linux", test))]
#[allow(unsafe_code)]
mod vulkan_block_upload;
#[cfg(any(target_os = "linux", test))]
#[allow(unsafe_code)]
mod vulkan_draw_state;
#[allow(unsafe_code)]
mod vulkan_fragment;
#[cfg(any(target_os = "linux", test))]
#[allow(unsafe_code)]
mod vulkan_material;
#[cfg(any(target_os = "linux", test))]
mod vulkan_pipelines;
#[allow(unsafe_code)]
mod vulkan_sampler;
