    // The existing light plane already carries the excess above white.
    // Add the signed rounding error of the base without changing coverage.
    if (fp_alpha.w >= 1.0) {
        float3 band_base_rgb = saturate(_out.t0.rgb);
        _out.t1.rgb += band_base_rgb - round(band_base_rgb * 255.0) / 255.0;
    }
