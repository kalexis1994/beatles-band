// The font's UVs name the symbol. Evaluate the paths at this fragment,
// preserving the game's own vertex transforms, tint, fades and clipping.
float4 bandGlyph(float2 uv) {
    float2 grid = uv * (512.0 / 85.0);
    float2 p = (frac(grid) - 0.5) * 71.5 + 32.0;
    float pixelWidth = max(0.001, length(fwidth(grid)) * 50.56);
    int2 cell = (int2)floor(grid);
    int id = cell.y * 6 + cell.x;
    if (any(cell < 0) || cell.x >= 6 || id >= 17) return 0;
    int2 range = (int2)bandPaths[id].xy;
    float4 result = 0;
    [loop] for (int i = range.x; i < range.y;) {
        float4 paint = bandPaths[i++];
        int2 rule = (int2)bandPaths[i++].xy;
        float nearest = 1e8;
        int winding = 0;
        [loop] for (int j = 0; j < rule.x; ++j) {
            float4 edge = bandPaths[i++];
            float2 d = edge.zw - edge.xy;
            float2 v = p - edge.xy;
            float2 q = v - d * saturate(dot(v,d) / max(1e-9, dot(d,d)));
            nearest = min(nearest, dot(q,q));
            float side = d.x * v.y - d.y * v.x;
            if (edge.y <= p.y && edge.w > p.y && side > 0) winding++;
            if (edge.w <= p.y && edge.y > p.y && side < 0) winding--;
        }
        bool inside = rule.y ? (winding & 1) != 0 : winding != 0;
        float distanceToEdge = sqrt(nearest) * (inside ? 1 : -1);
        float alpha = paint.a * saturate(0.5 + distanceToEdge / pixelWidth);
        result = lerp(result, float4(paint.rgb, 1), alpha);
    }
    return float4(result.rgb / max(1e-6, result.a), result.a);
}
