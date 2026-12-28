# These programs have no draw-dependent inputs. Compile them when building
# the Windows executable, including both SDR and scRGB presentation paths.
set(panel_source "${CMAKE_CURRENT_LIST_DIR}/panel_blend.hlsl")
set(panel_header "${CMAKE_CURRENT_BINARY_DIR}/band_panel_shaders.h")
set_property(SOURCE "${CMAKE_CURRENT_LIST_DIR}/panel_blend.cpp" APPEND PROPERTY
    INCLUDE_DIRECTORIES "${CMAKE_CURRENT_BINARY_DIR}")
set(fxc "${windows_sdk_bin}/x64/fxc.exe")
if(NOT EXISTS "${fxc}")
    message(STATUS "Windows SDK FXC unavailable, keeping runtime utility shaders")
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${panel_source}")
    file(READ "${panel_source}" panel)
    file(CONFIGURE OUTPUT "${panel_header}" CONTENT "constexpr char shader[] = R\"(${panel})\";\n" @ONLY)
    return()
endif()

# Extract the final SDK strings after the port's HDR edits. Refuse new C
# escape forms rather than silently compiling a different shader.
function(band_shader_source name function_name variable)
    string(FIND "${live_code}" "${function_name}(" start)
    if(start LESS 0)
        message(FATAL_ERROR "Missing shader function: ${function_name}")
    endif()
    string(SUBSTRING "${live_code}" ${start} -1 body)
    string(REGEX MATCH "static const char ${variable}\\[\\] =[ \t\n]+(\"[^\"\n]*\"[ \t\n]*)+;" declaration "${body}")
    if(NOT declaration)
        message(FATAL_ERROR "Review embedded shader: ${name}")
    endif()
    string(FIND "${declaration}" "\"" first_quote)
    string(LENGTH "${declaration}" length)
    math(EXPR offset "${first_quote} + 1")
    math(EXPR length "${length} - ${offset} - 2")
    string(SUBSTRING "${declaration}" ${offset} ${length} text)
    string(REGEX REPLACE "\"[ \t\n]+\"" "" text "${text}")
    string(REPLACE "\\n" "\n" text "${text}")
    if(text MATCHES "[\"\\\\]")
        message(FATAL_ERROR "Review shader escapes: ${name}")
    endif()
    file(CONFIGURE OUTPUT "${CMAKE_CURRENT_BINARY_DIR}/${name}.hlsl" CONTENT "${text}" @ONLY)
    band_replace_live_site("${name} offline source" "${declaration}" "/* Embedded bytecode: ${name} */")
    set(live_code "${live_code}" PARENT_SCOPE)
endfunction()

function(band_shader_header source symbol entry profile optimization)
    set(header "${CMAKE_CURRENT_BINARY_DIR}/${symbol}.h")
    add_custom_command(OUTPUT "${header}"
        COMMAND "${fxc}" /nologo /T "${profile}_5_0" /E "${entry}" /O${optimization}
                /Fh "${header}" /Vn "${symbol}" "${source}"
        DEPENDS "${source}" "${fxc}" VERBATIM)
    set(shader_headers ${shader_headers} "${header}" PARENT_SCOPE)
endfunction()

band_shader_source(downsample ld_downsample src)
band_shader_source(display band_scaled_pipeline src)
band_shader_source(snapshot make_depth_snapshot_pipeline source)
set(shader_headers)
band_shader_header("${panel_source}" band_panel_vs vertex vs 1)
band_shader_header("${panel_source}" band_panel_ps pixel ps 1)
file(CONFIGURE OUTPUT "${panel_header}" CONTENT
    "#define BAND_STATIC_SHADERS 1\n#include \"band_panel_vs.h\"\n#include \"band_panel_ps.h\"\n" @ONLY)
foreach(stage IN ITEMS vs ps)
    band_shader_header("${CMAKE_CURRENT_BINARY_DIR}/downsample.hlsl" band_downsample_${stage} ${stage} ${stage} 3)
    band_shader_header("${CMAKE_CURRENT_BINARY_DIR}/display.hlsl" band_display_${stage} ${stage} ${stage} 1)
endforeach()
band_shader_header("${CMAKE_CURRENT_BINARY_DIR}/display.hlsl" band_display_hdr scrgb ps 1)
band_shader_header("${CMAKE_CURRENT_BINARY_DIR}/snapshot.hlsl" band_snapshot_cs main cs 3)
add_custom_target(band_static_shaders DEPENDS ${shader_headers})
add_dependencies(ps3recomp_runtime band_static_shaders)
add_dependencies(${PORT_TARGET} band_static_shaders)

band_replace_live_site("offline utility shader adapter" "static int ld_downsample("
    "#include \"${CMAKE_CURRENT_LIST_DIR}/static_shaders.h\"\nstatic int ld_downsample(")
foreach(stage IN ITEMS vs ps)
    string(REGEX MATCH "D3DCompile\\(src, sizeof\\(src\\) - 1u, \"ld_downsample\",[^)]*&${stage}b, &err\\)" call "${live_code}")
    band_replace_live_site("downsample ${stage}" "${call}" "band_shader_blob(band_downsample_${stage}, &${stage}b)")
endforeach()
band_replace_live_site("display vertex" [=[D3DCompile(src, sizeof(src) - 1u, "scaled_blit", NULL, NULL, "vs", "vs_5_0", 0, 0, &vs, &err)]=]
    "band_shader_blob(band_display_vs, &vs)")
band_replace_live_site("display pixel" [=[D3DCompile(src, sizeof(src) - 1u, "scaled_blit", NULL, NULL, hdr ? "scrgb" : "ps", "ps_5_0", 0, 0, &ps, &err)]=]
    "(hdr ? band_shader_blob(band_display_hdr, &ps) : band_shader_blob(band_display_ps, &ps))")
band_replace_live_site("depth snapshot" [=[D3DCompile(
        source, sizeof(source) - 1u, "depth_snapshot_compute", NULL, NULL,
        "main", "cs_5_0", D3DCOMPILE_OPTIMIZATION_LEVEL3, 0,
        &shader, &errors)]=] "band_shader_blob(band_snapshot_cs, &shader)")
