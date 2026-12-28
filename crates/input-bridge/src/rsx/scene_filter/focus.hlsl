// Joint bilateral upsampling of the game's blur buffer. Preserve the
// animated focus curve, lens distortion, bloom and the original alpha.
float4 band_blur(float2 uv) {
    float4 original = rsx_tex[8].Sample(rsx_samp[8], uv);
    [branch] if (fp_alpha.z < 1.0) return original;
    uint width, height;
    rsx_tex[8].GetDimensions(width, height);
    float2 size = float2(width, height);
    float2 position = uv * size - 0.5;
    int2 base = int2(floor(position));
    [branch] if (any(base < 0) || any(base + 1 >= int2(width, height))) return original;

    float center = rsx_tex[9].SampleLevel(rsx_samp[9], uv, 0).r;
    // Projected depth approaches one at distance. Reduce the tolerance
    // with distance while retaining a floor for nearly coplanar geometry.
    float tolerance = max(0.00002, (1.0 - center) * 0.12);
    float2 fraction = frac(position);
    float3 sum = 0.0;
    float total = 0.0;
    [unroll] for (int tap = 0; tap < 4; ++tap) {
        int2 offset = int2(tap & 1, tap >> 1);
        int2 texel = base + offset;
        float2 weight = lerp(1.0 - fraction, fraction, float2(offset));
        float depth = rsx_tex[9].SampleLevel(rsx_samp[9], (float2(texel) + 0.5) / size, 0).r;
        float delta = (depth - center) / tolerance;
        float contribution = weight.x * weight.y / (1.0 + delta * delta);
        sum += rsx_tex[8].Load(int3(texel, 0)).rgb * contribution;
        total += contribution;
    }
    // Fall back smoothly when no nearby sample represents this surface.
    float confidence = smoothstep(0.02, 0.2, total);
    original.rgb = lerp(original.rgb, sum / max(total, 0.00001), confidence);
    return original;
}
