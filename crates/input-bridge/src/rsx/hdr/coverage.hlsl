struct BandCoverage {
    float4 color : SV_TARGET0;
    float4 light : SV_TARGET1;
};
BandCoverage main(PSInput input) {
    BandCoverage output;
    output.color = band_color(input);
    output.light = float4(0, 0, 0, saturate(output.color.a));
    return output;
}
