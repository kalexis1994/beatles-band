//! State shared by successive engine draws inside one Vulkan render pass.
//! The adapter supplies the final viewport and clamped scissor. Compare
//! floating-point words bitwise, including signed zero and NaN payloads.

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DrawState {
    pipeline: u64,
    viewport: [u32; 6],
    scissor: [u32; 4],
    blend: [u32; 4],
    depth_bounds: [u32; 2],
    depth_bias: [u32; 2],
    stencil_reference: u32,
}

#[repr(C)]
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Commands {
    pipeline: u8,
    viewport: u8,
    scissor: u8,
    blend: u8,
    depth_bounds: u8,
    depth_bias: u8,
    stencil_reference: u8,
}

/// A null previous pipeline marks the start of a new pass. All engine
/// variants declare the same dynamic states, so a pipeline switch alone
/// does not invalidate the values recorded in the current command buffer.
#[unsafe(no_mangle)]
pub extern "C" fn band_vk_draw_commands(previous: &DrawState, draw: &DrawState) -> Commands {
    let first = previous.pipeline == 0;
    Commands {
        pipeline: u8::from(first || previous.pipeline != draw.pipeline),
        viewport: u8::from(first || previous.viewport != draw.viewport),
        scissor: u8::from(first || previous.scissor != draw.scissor),
        blend: u8::from(first || previous.blend != draw.blend),
        depth_bounds: u8::from(first || previous.depth_bounds != draw.depth_bounds),
        depth_bias: u8::from(first || previous.depth_bias != draw.depth_bias),
        stencil_reference: u8::from(first || previous.stencil_reference != draw.stencil_reference),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_pass_reissues_every_command_even_for_zero_values() {
        assert_eq!(size_of::<DrawState>(), 88);
        assert_eq!(size_of::<Commands>(), 7);
        let draw = DrawState {
            pipeline: 1,
            ..DrawState::default()
        };
        let mut retired = draw;
        retired.pipeline = 0;
        assert_eq!(
            band_vk_draw_commands(&retired, &draw),
            Commands {
                pipeline: 1,
                viewport: 1,
                scissor: 1,
                blend: 1,
                depth_bounds: 1,
                depth_bias: 1,
                stencil_reference: 1,
            }
        );
        assert_eq!(band_vk_draw_commands(&draw, &draw), Commands::default());
    }

    #[test]
    fn pipeline_changes_preserve_dynamic_state() {
        let draw = DrawState {
            pipeline: 1,
            ..DrawState::default()
        };
        let next = DrawState {
            pipeline: 2,
            ..draw
        };
        assert_eq!(
            band_vk_draw_commands(&draw, &next),
            Commands {
                pipeline: 1,
                ..Commands::default()
            }
        );
    }

    #[test]
    fn individual_state_changes_use_exact_command_values() {
        let draw = DrawState {
            pipeline: 1,
            ..DrawState::default()
        };
        let mut next = draw;
        next.viewport[3] = 1080f32.to_bits();
        next.scissor[0] = 10;
        next.blend[2] = (-0.0f32).to_bits();
        assert_eq!(
            band_vk_draw_commands(&draw, &next),
            Commands {
                viewport: 1,
                scissor: 1,
                blend: 1,
                ..Commands::default()
            }
        );
        let mut depth = next;
        depth.depth_bias[1] = 1;
        depth.depth_bounds[0] = 2;
        depth.stencil_reference = 255;
        assert_eq!(
            band_vk_draw_commands(&next, &depth),
            Commands {
                depth_bias: 1,
                depth_bounds: 1,
                stencil_reference: 1,
                ..Commands::default()
            }
        );
    }
}
