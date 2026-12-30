cmake_minimum_required(VERSION 3.24)
include("${CMAKE_CURRENT_LIST_DIR}/../native/profile_defaults.cmake")

# The same sequence outside a constructor must stay unchanged.
set(initial [=[vm_write32(ctx->gpr[29] + 0x640, ctx->gpr[0]);
        vm_write8(ctx->gpr[29] + 0x644, ctx->gpr[0]);
        vm_write8(ctx->gpr[29] + 0x645, ctx->gpr[0]);]=])
set(enabled [=[vm_write32(ctx->gpr[29] + 0x640, ctx->gpr[0]);
        vm_write8(ctx->gpr[29] + 0x644, 1);
        vm_write8(ctx->gpr[29] + 0x645, ctx->gpr[0]);]=])
set(saved [=[vm_write8(ctx->gpr[27] + 0x644, ctx->gpr[0]);]=])
set(first "void func_0011E418(ppu_context* ctx) {")
set(second "void func_0011E738(ppu_context* ctx) {")
set(other "void restore(ppu_context* ctx) {\n${initial}\n${saved}\n}")
set(code "${first}\n${initial}\n}\n${other}\n${second}\n${initial}\n}")
if(CASE STREQUAL "missing")
    set(code "${first}\n}\n${other}\n${second}\n${initial}\n}")
elseif(CASE STREQUAL "duplicate")
    set(code "${first}\n${initial}\n}\n${second}\n${initial}\n${initial}\n}")
endif()
band_enable_image_size(code)
if(DEFINED CASE)
    return()
endif()
set(expected "${first}\n${enabled}\n}\n${other}\n${second}\n${enabled}\n}")
if(NOT code STREQUAL expected)
    message(FATAL_ERROR "Image Size must change only in the two constructors")
endif()
foreach(case IN ITEMS missing duplicate)
    execute_process(COMMAND "${CMAKE_COMMAND}" "-DCASE=${case}" -P "${CMAKE_CURRENT_LIST_FILE}"
        RESULT_VARIABLE result ERROR_VARIABLE error)
    if(result EQUAL 0 OR NOT error MATCHES "Review Image Size initialization")
        message(FATAL_ERROR "Expected a diagnostic for a ${case} initializer")
    endif()
endforeach()
