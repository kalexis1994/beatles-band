ByteAddressBuffer pixels : register(t0);
cbuffer Bounds : register(b0) { uint2 origin; uint2 destination; uint2 source; float opacity; uint scrgb; };
float4 vertex(uint id : SV_VertexID) : SV_Position {
    float2 uv = float2((id << 1) & 2, id & 2);
    return float4(uv * float2(2, -2) + float2(-1, 1), 0, 1);
}
float4 pixel(float4 position : SV_Position) : SV_Target {
    uint2 xy = uint2((position.xy - origin) * source / destination);
    uint rgba = pixels.Load((xy.y * source.x + xy.x) * 4);
    float4 color = float4((rgba >> uint4(0, 8, 16, 24)) & 255) * (opacity / 255.0);
    if (scrgb && color.a > 0) {
        float3 encoded = saturate(color.rgb / color.a);
        float3 linearColor = lerp(encoded / 12.92, pow((encoded + .055) / 1.055, 2.4),
                                  step(.04045, encoded));
        color.rgb = linearColor * (203.0 / 80.0) * color.a;
    }
    return color;
}
