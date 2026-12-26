# Export a short ABI name from each already registered SPU image. A stale
# non-relocatable lift would branch into the mixer's own local-store code.
function(band_bind_mixer_effect image entry)
    set(source "${SPU_DIR}/spu_${image}/spu_recomp.c")
    file(STRINGS "${source}" relocation REGEX "ctx->reloc_delta" LIMIT_COUNT 1)
    if(NOT relocation)
        message(FATAL_ERROR "Regenerate spu-fast with tools/lift_spu.py (docs/feasibility.md)")
    endif()
    set_property(SOURCE "${source}" APPEND PROPERTY COMPILE_DEFINITIONS
        "spu_${image}_spu_func_00000218=${entry}")
endfunction()

band_bind_mixer_effect(ce4a3a2217b4b4b0be3f4e24452f9cb1ba75deb48019b24afdd879c4873a5f83 band_process_effect_ce4a)
band_bind_mixer_effect(a9c7e63fd193d5d8148da1b5d2d5bd5372b65622700063f21b737275e5893fdd band_process_effect_a9c7)
target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/mixer_effects.c")
