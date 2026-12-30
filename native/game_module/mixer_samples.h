// Called only from the AVX-512 mixer translation units. Embedded rounding
// preserves the host thread's floating-point environment across SPU calls.
#pragma once
#include "spu_helpers.h"
#include <immintrin.h>

enum BandMixerOp { BAND_ADD, BAND_SUB, BAND_MUL, BAND_MADD, BAND_MSUB, BAND_NMSUB };

static inline __m128i band_magnitude(__m128i value) {
    return _mm_and_si128(value, _mm_set1_epi32(0x7fffffff));
}

// The SPU treats exponent zero as positive zero, including on input.
static inline __m128i band_flush(__m128i bits) {
    return _mm_and_si128(bits, _mm_cmpgt_epi32(band_magnitude(bits), _mm_set1_epi32(0x007fffff)));
}

static inline __m512 band_samples(__m128i bits) {
    // Embedded rounding requires a full-width instruction. Only the four
    // low lanes are observed and exceptions are suppressed for every lane.
    return _mm512_castps128_ps512(_mm_castsi128_ps(band_flush(bits)));
}

static __attribute__((cold, noinline)) u128 band_extended_mix(
    u128 a, u128 b, u128 c, enum BandMixerOp op) {
    switch (op) {
        case BAND_ADD: return spu__fa_s(a, b);
        case BAND_SUB: return spu__fs_s(a, b);
        case BAND_MUL: return spu__fm_s(a, b);
        case BAND_MADD: return spu__fma_s(a, b, c);
        case BAND_MSUB: return spu__fms_s(a, b, c);
        case BAND_NMSUB: return spu__fnms_s(a, b, c);
    }
    __builtin_unreachable();
}

#define BAND_TRUNCATE (_MM_FROUND_TO_ZERO | _MM_FROUND_NO_EXC)

static inline __attribute__((always_inline)) u128 band_mix_samples(
    u128 a, u128 b, u128 c, enum BandMixerOp op) {
    const __m128i x = _mm_loadu_si128((const __m128i*)a._u32);
    const __m128i y = _mm_loadu_si128((const __m128i*)b._u32);
    const __m128i z = _mm_loadu_si128((const __m128i*)c._u32);
    const __m512 left = band_samples(x), right = band_samples(y), bias = band_samples(z);
    __m512 value;
    switch (op) {
        case BAND_ADD: value = _mm512_add_round_ps(left, right, BAND_TRUNCATE); break;
        case BAND_SUB: value = _mm512_sub_round_ps(left, right, BAND_TRUNCATE); break;
        case BAND_MUL: value = _mm512_mul_round_ps(left, right, BAND_TRUNCATE); break;
        case BAND_MADD: value = _mm512_fmadd_round_ps(left, right, bias, BAND_TRUNCATE); break;
        case BAND_MSUB: value = _mm512_fmsub_round_ps(left, right, bias, BAND_TRUNCATE); break;
        case BAND_NMSUB: value = _mm512_fnmadd_round_ps(left, right, bias, BAND_TRUNCATE); break;
    }
    const __m128i result = _mm_castps_si128(_mm512_castps512_ps128(value));
    // Exponent 255 is finite on SPU. Truncating an overflow on x86 yields
    // FLT_MAX, so the boundary itself must use the SDK's exact helpers too.
    const __m128i peak = _mm_max_epu32(_mm_max_epu32(band_magnitude(x), band_magnitude(y)),
                                       _mm_max_epu32(band_magnitude(z), band_magnitude(result)));
    if (_mm_movemask_epi8(_mm_cmpgt_epi32(peak, _mm_set1_epi32(0x7f7ffffe))))
        return band_extended_mix(a, b, c, op);
    u128 out;
    _mm_storeu_si128((__m128i*)out._u32, band_flush(result));
    return out;
}

#define spu_fa(a,b) band_mix_samples(a,b,(u128){0},BAND_ADD)
#define spu_fs(a,b) band_mix_samples(a,b,(u128){0},BAND_SUB)
#define spu_fm(a,b) band_mix_samples(a,b,(u128){0},BAND_MUL)
#define spu_fma(a,b,c) band_mix_samples(a,b,c,BAND_MADD)
#define spu_fms(a,b,c) band_mix_samples(a,b,c,BAND_MSUB)
#define spu_fnms(a,b,c) band_mix_samples(a,b,c,BAND_NMSUB)
