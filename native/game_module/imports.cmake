# Apply imports to build-directory copies only. The engine owns the VM,
# diagnostics and per-thread pending calls across the module boundary.
file(READ "${RECOMP_DIR}/ppu_recomp.h" ppu_header)
foreach(name IN ITEMS vm_base vm_inline_ok vm_inline_st_ok ppu_vm_size ppu_hle_inject_base
                      g_barrier_sync_watch g_null_sweep_hi g_spu_coh_bits)
    string(REGEX REPLACE "extern ([^;\n]+ ${name};)" "extern __declspec(dllimport) \\1" ppu_header "${ppu_header}")
endforeach()
file(CONFIGURE OUTPUT "${generated}/ppu_recomp.h" CONTENT "${ppu_header}" @ONLY)
set(ppu_slot [=[using BandTransfer = void (*)(void*);
extern "C" BandTransfer *band_ppu_transfer_slot();
static inline BandTransfer &band_ppu_transfer() {
    static thread_local BandTransfer *slot = band_ppu_transfer_slot();
    return *slot;
}
#define g_trampoline_fn band_ppu_transfer()]=])
set(RECOMP_SOURCES "")
file(GLOB units CONFIGURE_DEPENDS "${RECOMP_DIR}/ppu_recomp_*.cpp")
list(LENGTH units count)
if(NOT count EQUAL 65)
    message(FATAL_ERROR "Expected the 64 PPU chunks and their dispatch table")
endif()
foreach(source IN LISTS units)
    get_filename_component(name "${source}" NAME)
    file(READ "${source}" code)
    string(REPLACE "extern \"C\" PPU_THREAD_LOCAL void (*g_trampoline_fn)(void*);" "${ppu_slot}" code "${code}")
    string(REPLACE "extern \"C\" int band_multistream_four_block_queue;" "extern \"C\" __declspec(dllimport) int band_multistream_four_block_queue;" code "${code}")
    file(CONFIGURE OUTPUT "${generated}/${name}" CONTENT "${code}" @ONLY)
    list(APPEND RECOMP_SOURCES "${generated}/${name}")
endforeach()
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS ${units} "${RECOMP_DIR}/ppu_recomp.h")
set(RECOMP_DIR "${generated}")
file(READ "${PS3RECOMP_DIR}/runtime/spu/spu_context.h" spu_header)
foreach(decl IN ITEMS "int g_spu_ls_watch_n" "volatile int g_spu_direct" "uint8_t g_spu_stack_reset_hint[1024]")
    string(REPLACE "extern ${decl};" "extern __declspec(dllimport) ${decl};" spu_header "${spu_header}")
endforeach()
set(spu_slot [=[typedef void (*BandSpuTransfer)(spu_context*);
extern BandSpuTransfer *band_spu_transfer_slot(void);
#define g_spu_trampoline_fn (*band_spu_transfer_slot())]=])
string(REPLACE "extern SPU_THREAD_LOCAL void (*g_spu_trampoline_fn)(spu_context*);" "${spu_slot}" spu_header "${spu_header}")
file(CONFIGURE OUTPUT "${generated}/spu_context.h" CONTENT "${spu_header}" @ONLY)
