# Export a short ABI name from each already registered SPU image. A stale
# non-relocatable lift would branch into the mixer's own local-store code.
function(band_bind_mixer_effect image pc entry)
    set(source "${SPU_DIR}/spu_${image}/spu_recomp.c")
    file(STRINGS "${source}" relocation REGEX "ctx->reloc_delta" LIMIT_COUNT 1)
    if(NOT relocation)
        message(FATAL_ERROR "Regenerate spu-fast with tools/lift_spu.py (docs/feasibility.md)")
    endif()
    set_property(DIRECTORY APPEND PROPERTY BAND_MIXER_EFFECTS "${source}")
    set_property(SOURCE "${source}" APPEND PROPERTY COMPILE_DEFINITIONS
        "spu_${image}_spu_func_${pc}=${entry}")
endfunction()

band_bind_mixer_effect(ce4a3a2217b4b4b0be3f4e24452f9cb1ba75deb48019b24afdd879c4873a5f83 00000218 band_process_effect_ce4a)
band_bind_mixer_effect(a9c7e63fd193d5d8148da1b5d2d5bd5372b65622700063f21b737275e5893fdd 00000218 band_process_effect_a9c7)
band_bind_mixer_effect(84a30035980ead86652c558ff2cd33e1b76c677cd616b289a89281042c07a269 00000148 band_process_effect_84a3)
band_bind_mixer_effect(877a895fce2c11f44338af108c1592e98b22fa6ca9f2a179ca50c98959d0a81c 00000230 band_process_effect_877a)
band_bind_mixer_effect(50512d040db72706b07491fa1a6fccd9d98f428f908883f34af9284f483e5f31 00000F38 band_process_effect_5051)
target_sources(${PORT_TARGET} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/mixer_effects.c")
