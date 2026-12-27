//! Host rendering decisions shared with the live RSX adapter.
#[allow(unsafe_code)]
mod blit;
#[allow(unsafe_code)]
mod color_copy;
#[allow(unsafe_code)]
mod color_readback;
#[allow(unsafe_code)]
mod command_batches;
#[allow(unsafe_code)]
mod packed_depth;
#[cfg(any(windows, test))]
mod pipeline_cache;
#[allow(unsafe_code)]
mod presentation;
#[allow(unsafe_code)]
mod sampling;
#[allow(unsafe_code)]
mod vertices;
#[allow(unsafe_code)]
mod vulkan_sampler;
