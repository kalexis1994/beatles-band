    // Frame-stable interleaved gradient noise with the same sub-code
    // offset in each channel. Flat 8-bit colors retain their code values.
    if (fp_alpha.y >= 1.0) {
        float3 band_base_rgb = saturate(_out.t0.rgb);
        float band_phase = dot(floor(input.position.xy), float2(0.06711056, 0.00583715));
        float band_noise = frac(52.9829189 * frac(band_phase)) - 0.5;
        _out.t0.rgb = saturate(band_base_rgb + band_noise * (0.999 / 255.0));
    }
