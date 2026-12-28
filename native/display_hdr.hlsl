Texture2D stage_light : register(t1);

float4 scrgb(V i) : SV_Target {
    float3 encoded = max(0.0, saturate(ps(i).rgb) + stage_light.SampleLevel(s0, i.uv, 0).rgb);
    float3 scene = lerp(encoded / 12.92, pow((encoded + 0.055) / 1.055, 2.4),
                        step(0.04045, encoded));

    // Leave diffuse white and darker colors unchanged. Compress all channels
    // by the same factor above white to preserve linear RGB ratios.
    float peak = max(1.0, max(scene.r, max(scene.g, scene.b)));
    float excess = peak - 1.0;
    float mapped = 1.0 + excess * headroom / (headroom + excess);
    return float4(scene * (mapped / peak) * (203.0 / 80.0), 1.0);
}
