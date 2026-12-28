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
    elseif(number STREQUAL "027")
        if(CMAKE_SYSTEM_NAME STREQUAL "Linux")
            # Observe the actual mask returned to Rnd, including forced passes.
            band_animation_site("void func_00464628(ppu_context* ctx) {" [=[
extern "C" void band_begin_scene(unsigned counter);
extern "C" void band_end_scene(unsigned counter, unsigned mask);
static void band_scene_commands(ppu_context*);
void func_00464628(ppu_context* ctx) {
    const auto counter = static_cast<unsigned>(ctx->gpr[3]);
    band_begin_scene(counter);
    band_scene_commands(ctx);
    band_end_scene(counter, static_cast<unsigned>(ctx->gpr[3]));
}
static void band_scene_commands(ppu_context* ctx) {]=])
        endif()
        # ProcCommands has already handled locked and forced passes. Only
        # adapt its local interval after the guest refreshes the shot rate.
        set(refresh "ctx->lr = 0x004646C0; func_00464510(ctx); DRAIN_TRAMPOLINE(ctx);")
        set(span "ctx->gpr[11] = vm_read32(ctx->gpr[31] + 0x8);")
        band_animation_site("${refresh}\n        ${span}"
            "${refresh}\n        ${span}\n        ctx->gpr[11] = band_scene_span(ctx->gpr[31], vm_read32(ctx->gpr[31] + 0x10), ctx->gpr[11]);")
    elseif(number STREQUAL "044")
        # GemManager::Poll adjusts the ramp in both directions. Preserve
        # the original branch and clamp after scaling the shared increment.
        foreach(operation IN ITEMS fadd fsub)
            set(load_step "{ uint32_t tmp = vm_read32(ctx->gpr[30] + -0x7FA0); float ftmp; memcpy(&ftmp, &tmp, 4); ctx->fpr[12] = ftmp; }")
            set(apply_step "ctx->fpr[0] = ppu_fp_single(ppu_${operation}(ctx->fpr[0], ctx->fpr[12]));")
            band_animation_site("${load_step}\n        ${apply_step}"
                "${load_step}\n        ctx->fpr[12] = band_tail_fade_step(ctx->fpr[12], band_animation_word);\n        ${apply_step}")
        endforeach()
    elseif(number STREQUAL "045")
        # Tail::Poll already asks TaskMgr for elapsed seconds. Keep a
        # local copy because the pulse loop reuses the register.
        set(poll "void func_00725000(ppu_context* ctx) {")
        band_animation_site("${poll}" "${poll}\n    double band_tail_seconds = -1.0;")
        set(delta "ctx->lr = 0x00725230; func_005A1C00(ctx); DRAIN_TRAMPOLINE(ctx);")
        band_animation_site("${delta}" "${delta} band_tail_seconds = ctx->fpr[1];")
        # Leave the fixed-frequency pulse samples at +0x4DC alone.
        foreach(field IN ITEMS 4D4 4E0)
            if(field STREQUAL "4D4")
                set(value 0)
                set(weight 12)
                set(previous 13)
            else()
                set(value 13)
                set(weight 0)
                set(previous 12)
            endif()
            set(mix "ctx->fpr[${value}] = ppu_fp_single(ppu_fmadd_core(ctx->fpr[${value}], ctx->fpr[${weight}], ctx->fpr[${previous}], 0, 0));")
            set(store "{ float ftmp = (float)ctx->fpr[${value}]; uint32_t tmp; memcpy(&tmp, &ftmp, 4); vm_write32(ctx->gpr[31] + 0x${field}, tmp); }")
            set(filter "ctx->fpr[${weight}] = band_tail_weight(ctx->fpr[${weight}], band_tail_seconds);")
            band_animation_site("${mix}\n        ${store}" "${filter}\n        ${mix}\n        ${store}")
        endforeach()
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
band_animation_unit(027)
band_animation_unit(044)
band_animation_unit(045)
