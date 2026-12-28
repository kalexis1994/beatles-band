// Work in source texels before bloom, color grading and HUD composition.
float band_luma(int2 texel, int2 last) {
    float3 color = rsx_tex[6].Load(int3(clamp(texel, int2(0, 0), last), 0)).rgb;
    return dot(color, float3(0.2126, 0.7152, 0.0722));
}

// Follow a contrast boundary in both directions. Positive distances end
// on our side of the silhouette, negative distances on its opposite side.
float band_span(int2 p, int2 normal, int2 tangent, int2 last, float center, float delta) {
    float direction = sign(delta);
    float threshold = abs(delta) * 0.55;
    [loop] for (int i = 1; i <= 4; ++i) {
        int2 q = p + i * tangent;
        float a = (band_luma(q, last) - center) * direction;
        float b = (center + delta - band_luma(q + normal, last)) * direction;
        if (max(a, b) > threshold) return a > b ? float(i) : -float(i);
    }
    return 5.0;
}

float3 band_edge(float2 uv) {
    [branch] if (fp_alpha.y < 1.0) return 0.0;
    uint width, height;
    rsx_tex[6].GetDimensions(width, height);
    int2 size = int2(width, height);
    int2 last = size - 1;
    int2 p = min(int2(saturate(uv) * size), last);
    float center = band_luma(p, last);
    float2 before = float2(band_luma(p - int2(1, 0), last), band_luma(p - int2(0, 1), last));
    float2 after = float2(band_luma(p + int2(1, 0), last), band_luma(p + int2(0, 1), last));
    float2 gradient = abs(after - before);
    float peak = max(center, max(max(before.x, before.y), max(after.x, after.y)));
    float threshold = max(0.035, 0.11 * peak);
    [branch] if (max(gradient.x, gradient.y) <= threshold) return 0.0;
    float strength = smoothstep(threshold, 3.0 * threshold, min(gradient.x, gradient.y));

    // A smooth ramp also has a gradient. Reject it using the second difference.
    float2 curvature = abs(before + after - 2.0 * center);
    float corner = saturate(min(curvature.x, curvature.y) / max(0.001, max(gradient.x, gradient.y)));
    float2 stepToEdge = abs(before - center) > abs(after - center) ? -1.0 : 1.0;
    float2 texel = 1.0 / max(size, int2(1, 1));
    float coverage = strength * corner * 0.25;
    [branch] if (fp_alpha.y < 2.0) return float3(stepToEdge * texel, coverage);

    // High quality resolves shallow stair steps as well as 45-degree
    // corners. Reject symmetric ridges and ramps before the span search.
    bool horizontal = gradient.y > gradient.x;
    int2 normal = horizontal ? int2(0, stepToEdge.y) : int2(stepToEdge.x, 0);
    int2 tangent = int2(normal.y, -normal.x);
    float2 crossEdge = stepToEdge > 0.0 ? after : before;
    float delta = (horizontal ? crossEdge.y : crossEdge.x) - center;
    float curvatureAlong = horizontal ? curvature.y : curvature.x;
    float confidence = smoothstep(threshold, 2.5 * threshold, abs(delta))
                     * smoothstep(0.2, 0.85, curvatureAlong / max(abs(delta), 0.001));
    [branch] if (confidence == 0.0) return 0.0;
    float a = band_span(p, normal, tangent, last, center, delta);
    float b = band_span(p, normal, -tangent, last, center, delta);
    float nearest = abs(a) < abs(b) ? a : b;
    float offset = 0.5 - abs(nearest) / (abs(a) + abs(b));
    float spanWeight = nearest > 0.0 ? confidence * offset : 0.0;
    return float3(float2(normal) * texel, max(coverage, spanWeight));
}

float4 band_scene(float3 edge, float2 uv) {
    float4 color = rsx_tex[6].Sample(rsx_samp[6], uv);
    [branch] if (edge.z > 0.0) {
        float3 across = rsx_tex[6].SampleLevel(rsx_samp[6], saturate(uv + edge.xy), 0).rgb;
        color.rgb = lerp(color.rgb, across, edge.z);
    }
    return color;
}
