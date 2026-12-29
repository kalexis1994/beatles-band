// b0 extends the ordinary compact vertex constants with per-draw operations.
cbuffer VertexState : register(b0) {
    float4 constants[512];
    float4 scale;
    float4 offset;
    uint4 programSize;
    uint4 instructions[511];
};

struct VertexOutput {
    float4 position : SV_Position;
    float4 primary : COLOR0;
    float4 secondary : COLOR1;
    float4 fog : FOG;
    float4 uv[10] : TEXCOORD0;
};

float4 selectLanes(float4 value, uint source) {
    if (source & (1u << 19)) value = abs(value);
    if (source & (1u << 18)) value = -value;
    return float4(value[(source >> 16) & 3], value[(source >> 14) & 3],
                  value[(source >> 12) & 3], value[(source >> 10) & 3]);
}

float4 evaluate(uint opcode, float4 a, float4 b, float4 c) {
    // Match the guest's zero-times-infinity behavior and dot product order.
    float4 product = (a == 0 || b == 0) ? 0 : a * b;
    float sum = product.x + product.y + product.z;
    switch (opcode) {
        case 1: return a;
        case 2: return product;
        case 3: return a + c;
        case 4: return product + c;
        case 5: return sum;
        case 6: return sum + b.w;
        case 7: return sum + product.w;
        case 9: return min(a,b);
        case 10: return max(a,b);
        case 14: return frac(a);
        case 15: return floor(a);
        case 33: return c;
        case 34: return 1.0 / c.x;
        case 35: return clamp(1.0 / c.x, 5.42101e-20, 1.884467e19);
        case 36: return rsqrt(max(abs(c.x), 1e-10));
        case 37: case 46: return exp2(c.x);
        case 38: case 45: return log2(max(abs(c.x), 1e-10));
        case 47: return sin(c.x);
        case 48: return cos(c.x);
        default: return 0;
    }
}

VertexOutput main(INPUT_PARAMETERS) {
    float4 registers[38];
    float4 outputs[16];
    [unroll] for (int i = 0; i < 38; ++i) registers[i] = 0;
    [unroll] for (int j = 0; j < 16; ++j) outputs[j] = float4(0,0,0,1);
LOAD_INPUTS
    [loop] for (uint pc = 0; pc < min(programSize.x, 511u); ++pc) {
        uint4 op = instructions[pc];
        float4 args[3];
        [unroll] for (uint arg = 0; arg < 3; ++arg) {
            uint source = op[arg + 1];
            uint index = source & 1023u;
            float4 value = index >= 512 ? constants[index & 511u] : registers[min(index, 37u)];
            args[arg] = selectLanes(value, source);
        }
        float4 result = evaluate(op.x & 63u, args[0], args[1], args[2]);
        if (op.x & 64u) result = saturate(result);
        bool4 lanes = ((op.x >> 8) & uint4(8,4,2,1)) != 0;
        uint temporary = (op.x >> 12) & 63;
        uint destination = (op.x >> 18) & 31;
        if (temporary != 63) registers[temporary & 31] = lanes ? result : registers[temporary & 31];
        if (destination != 31) outputs[destination & 15] = lanes ? result : outputs[destination & 15];
    }
    VertexOutput vertex;
    float4 clip = outputs[0];
    vertex.position = float4(clip.xyz * scale.xyz + clip.w * offset.xyz, clip.w);
    vertex.primary = outputs[1];
    vertex.secondary = outputs[2];
    vertex.fog = outputs[5].xxxx;
    [unroll] for (int k = 0; k < 9; ++k) vertex.uv[k] = outputs[7 + k];
    vertex.uv[9] = outputs[6];
    return vertex;
}
