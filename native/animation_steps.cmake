# Gate only the frame-counted updates. Build private copies, leaving the
# generated PPU files and the native zero-delta pose paths intact.
function(band_animation_site original replacement)
    string(FIND "${code}" "${original}" first)
    string(FIND "${code}" "${original}" last REVERSE)
    if(first LESS 0 OR NOT first EQUAL last)
        message(FATAL_ERROR "Review BLES00532 animation site: ${original}")
    endif()
    string(REPLACE "${original}" "${replacement}" patched "${code}")
    set(code "${patched}" PARENT_SCOPE)
endfunction()

function(band_animation_unit number)
    set(original "${RECOMP_DIR}/ppu_recomp_${number}.cpp")
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${original}")
    file(READ "${original}" code)
    if(number STREQUAL "019")
        band_animation_site("{ g_trampoline_fn = (void(*)(void*))func_00322EF0; return; }"
            "{ band_place_strands(ctx); return; }")
    elseif(number STREQUAL "023")
        band_animation_site("void func_003C6B38(ppu_context* ctx) {" [=[
static void band_camera_step(ppu_context*, bool);
void func_003C6B38(ppu_context* ctx) { band_update_camera(ctx, band_camera_step); }
static void band_camera_step(ppu_context* ctx, bool advance) {]=])
        set(delta "ctx->lr = 0x003C6BAC; func_005A1C00(ctx); DRAIN_TRAMPOLINE(ctx);")
        band_animation_site("${delta}" "${delta} if (!advance) ctx->fpr[1] = 0.0;")
    elseif(number STREQUAL "026")
        band_animation_site([=[loc_0042D708:
        vm_write32(ctx->gpr[31] + 0x11C, ctx->gpr[0]);]=] [=[loc_0042D708:
        ctx->gpr[0] = band_flare_progress(ctx->gpr[31], vm_read32(ctx->gpr[31] + 0x11C),
                                         ctx->gpr[0], ctx->gpr[11], band_animation_word);
        vm_write32(ctx->gpr[31] + 0x11C, ctx->gpr[0]);]=])
    endif()
    set(unit "${CMAKE_CURRENT_BINARY_DIR}/band_animation_${number}.cpp")
    band_animation_site("#define PPU_MM_SNAP " "#include \"animation_steps.h\"\n#define PPU_MM_SNAP ")
    file(GENERATE OUTPUT "${unit}" CONTENT "${code}")
    get_source_file_property(options "${original}" COMPILE_OPTIONS)
    set_source_files_properties("${original}" PROPERTIES HEADER_FILE_ONLY TRUE)
    set_source_files_properties("${unit}" PROPERTIES INCLUDE_DIRECTORIES "${CMAKE_CURRENT_FUNCTION_LIST_DIR}")
    if(options)
        set_source_files_properties("${unit}" PROPERTIES COMPILE_OPTIONS "${options}")
    endif()
    target_sources(${PORT_TARGET} PRIVATE "${unit}")
endfunction()

band_animation_unit(019)
band_animation_unit(023)
band_animation_unit(026)
