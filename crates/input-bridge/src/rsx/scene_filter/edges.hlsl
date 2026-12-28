// Resolve only staircase corners. A straight silhouette or a thin line
// has no gradient on its second axis and retains its native contrast.
float band_luma(int2 texel, int2 last) {
    float3 color = rsx_tex[6].Load(int3(clamp(texel, int2(0, 0), last), 0)).rgb;
    return dot(color, float3(0.2126, 0.7152, 0.0722));
}

float3 band_edge(float2 uv) {
    [branch] if (fp_alpha.y < 1.0) return 0.0;
    uint width, height;
    rsx_tex[6].GetDimensions(width, height);
    int2 size = int2(width, height);
    int2 last = size - 1;
    int2 p = int2(saturate(uv) * size);
    float center = band_luma(p, last);
    float2 before = float2(band_luma(p - int2(1, 0), last), band_luma(p - int2(0, 1), last));
    float2 after = float2(band_luma(p + int2(1, 0), last), band_luma(p + int2(0, 1), last));
    float2 gradient = abs(after - before);
    float peak = max(center, max(max(before.x, before.y), max(after.x, after.y)));
    float threshold = max(0.045, 0.14 * peak);
    float strength = smoothstep(threshold, 3.0 * threshold, min(gradient.x, gradient.y));

    // A smooth ramp also has a gradient. Reject it using the second difference.
    float2 curvature = abs(before + after - 2.0 * center);
    float corner = saturate(min(curvature.x, curvature.y) / max(0.001, max(gradient.x, gradient.y)));
    float2 stepToEdge = abs(before - center) > abs(after - center) ? -1.0 : 1.0;
    return float3(stepToEdge / max(size, int2(1, 1)), strength * corner * 0.25);
}

float4 band_scene(float3 edge, float2 uv) {
    float4 color = rsx_tex[6].Sample(rsx_samp[6], uv);
    [branch] if (edge.z > 0.0) {
        float3 across = rsx_tex[6].SampleLevel(rsx_samp[6], saturate(uv + edge.xy), 0).rgb;
        color.rgb = lerp(color.rgb, across, edge.z);
    }
    return color;
}
