# BLES00532 and BLUS30282 share the PPU layout. Only two instruction
# immediates differ in the executable segment. Fetch those operands from
# the loaded ELF just as the PPU would, keeping the original comparisons.
function(band_regional_instructions)
    set(original "${RECOMP_DIR}/ppu_recomp_004.cpp")
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${original}")
    file(READ "${original}" code)
    set(limit "ctx->gpr[0] = ctx->gpr[0] | 0xCFFF;")
    set(size [=[void func_000C54B8(ppu_context* ctx) {
    PPU_MM_SNAP
        ctx->gpr[9] = ctx->gpr[3] | ctx->gpr[3];
        ctx->gpr[0] = (int64_t)(int32_t)(0x34);]=])
    foreach(site IN ITEMS limit size)
        string(FIND "${code}" "${${site}}" first)
        string(FIND "${code}" "${${site}}" last REVERSE)
        if(first LESS 0 OR NOT first EQUAL last)
            message(FATAL_ERROR "Review regional PPU instruction: ${site}")
        endif()
    endforeach()
    string(REPLACE "0xCFFF" "vm_read16(0x000C5442)" loaded_limit "${limit}")
    string(REPLACE "(int32_t)(0x34)" "(int16_t)vm_read16(0x000C54BE)" loaded_size "${size}")
    string(REPLACE "${limit}" "${loaded_limit}" code "${code}")
    string(REPLACE "${size}" "${loaded_size}" code "${code}")
    set(unit "${CMAKE_CURRENT_BINARY_DIR}/band_regional_instructions.cpp")
    file(GENERATE OUTPUT "${unit}" CONTENT "${code}")
    get_source_file_property(options "${original}" COMPILE_OPTIONS)
    set_source_files_properties("${original}" PROPERTIES HEADER_FILE_ONLY TRUE)
    if(options)
        set_source_files_properties("${unit}" PROPERTIES COMPILE_OPTIONS "${options}")
    endif()
    target_sources(${PORT_TARGET} PRIVATE "${unit}")
endfunction()

band_regional_instructions()
