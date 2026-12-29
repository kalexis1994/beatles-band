// Constant values change on every draw. Instructions belong to the live slot.
cbuffer PixelState : register(b1) {
    float4 constants[64];
    uint4 program;
    uint4 operations[96];
};
Texture2D diffuse : register(t0);
SamplerState surfaceSampler : register(s0);

struct PixelInput {
    float4 position : SV_POSITION;
    // Match the packed output registers of the translated vertex stage.
    float4 primary : COLOR0;
    float4 secondary : COLOR1;
    float4 fog : FOG;
    float4 tc0 : TEXCOORD0;
    float4 tc1 : TEXCOORD1;
    float4 tc2 : TEXCOORD2;
    float4 tc3 : TEXCOORD3;
};

// Dynamic component indexing can lower to a dot product. A masked-out
// log2(0) lane would then contaminate every selected component via 0 * -INF.
float channel(float4 v, uint lane) {
    return lane < 2 ? (lane == 0 ? v.x : v.y) : (lane == 2 ? v.z : v.w);
}

float4 readSource(uint encoded, float4 values[16]) {
    uint index = encoded & 255;
    float4 value = index >= 32 ? constants[(index - 32) & 63] : values[index & 15];
    if (encoded & 65536) value = -value;
    return float4(channel(value, (encoded >> 8) & 3), channel(value, (encoded >> 10) & 3),
                  channel(value, (encoded >> 12) & 3), channel(value, (encoded >> 14) & 3));
}

float4 main(PixelInput input) : SV_TARGET0 {
    float4 values[16];
    [unroll] for (uint i = 0; i < 8; ++i) values[i] = 0;
    values[8] = input.tc0;
    values[9] = input.tc1;
    values[10] = input.tc2;
    values[11] = input.tc3;
    [unroll] for (uint j = 8; j < 12; ++j) values[j + 4] = values[j] * (1.0 / input.position.w);
    // Evaluate implicit derivatives outside the interpreter loop.
    float4 sampled = 0;
    [branch] if (program.z != 0) sampled = diffuse.Sample(surfaceSampler, input.tc0.xy);
    [loop] for (uint pc = 0; pc < program.x; ++pc) {
        uint4 op = operations[pc];
        float4 a = readSource(op.y, values);
        float4 b = readSource(op.z, values);
        float4 c = readSource(op.w, values);
        float4 result = a;
        switch (op.x & 255) {
        case 2: result = a * b; break;
        case 3: result = a + b; break;
        case 4: result = a * b + c; break;
        case 5: result = dot(a.xyz, b.xyz); break;
        case 6: result = dot(a, b); break;
        case 8: result = min(a, b); break;
        case 9: result = max(a, b); break;
        case 23: result = sampled; break;
        case 28: result = exp2(a.x); break;
        case 29: result = log2(a.x); break;
        case 59: result = abs(a) > 0.0 ? a / sqrt(abs(c.x)) : (float4)0; break;
        }
        if (op.x & (1u << 17)) result *= 2.0;
        if (op.x & (1u << 16)) result = saturate(result);
        uint dest = (op.x >> 8) & 7;
        values[dest] = (op.x & uint4(4096,8192,16384,32768)) != 0 ? result : values[dest];
    }
    return values[0] == values[0] ? values[0] : (float4)0;
}
