# The SDK's private rectangle lookup returns the first overlapping allocation.
# Route only NV3089 copies through the port's ordered view selection.
set(live_source "${PS3RECOMP_DIR}/libs/video/rsx_live_draw.c")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${live_source}")
file(READ "${live_source}" live_code)
foreach(side IN ITEMS src dst)
    set(lookup "surface_containing(${side}_loc, ${side}_abs, ${side}_pitch, w, h, &")
    string(REPLACE "${lookup}"
        "band_blit_view(${side}_loc, ${side}_abs, ${side}_pitch, w, h, ${side}_view, &"
        adapted_code "${live_code}")
    if(adapted_code STREQUAL live_code)
        message(FATAL_ERROR "Review the live renderer's ${side} blit lookup for this SDK")
    endif()
    set(live_code "${adapted_code}")
endforeach()
file(GENERATE OUTPUT "${CMAKE_CURRENT_BINARY_DIR}/band_live_draw.inc" CONTENT "${live_code}")
