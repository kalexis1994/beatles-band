cmake_minimum_required(VERSION 3.24)
# Check the payload itself. Script mode has no configured target processor.
function(check_binary path)
    file(READ "${path}" magic LIMIT 6 HEX)
    file(READ "${path}" machine OFFSET 18 LIMIT 2 HEX)
    if(NOT magic STREQUAL "7f454c460201" OR NOT machine STREQUAL "3e00")
        message(FATAL_ERROR "Expected an x86-64 Linux binary: ${path}")
    endif()
endfunction()

find_program(SQUASHFS mksquashfs REQUIRED)
find_program(DESKTOP_VALIDATE desktop-file-validate REQUIRED)
find_file(SDL_LIBRARY libSDL2-2.0.so.0 PATHS /usr/lib /usr/local/lib /lib
    PATH_SUFFIXES x86_64-linux-gnu REQUIRED)
set(assets "${CMAKE_CURRENT_LIST_DIR}")
set(name "the-beatle-band")
set(output "${DIST}/TheBeatleBand-x86_64.AppImage")
set(work "${CMAKE_CURRENT_BINARY_DIR}/appimage")
file(MAKE_DIRECTORY "${work}")
file(LOCK "${work}/package.lock" TIMEOUT 60)
include("${assets}/runtime.cmake")

# Create a clean AppDir every time. Never copy the contents of dist recursively:
# developer builds can share it with unrelated binaries and private test files.
string(RANDOM LENGTH 16 token)
set(stage "${work}/stage-${token}")
set(app "${stage}/AppDir")
set(bin "${app}/usr/bin")
set(licenses "${app}/usr/share/licenses/${name}")
file(MAKE_DIRECTORY "${bin}" "${licenses}")
foreach(program IN ITEMS the-beatle-band-launcher TheBeatleBand libTheBeatleBand.Game.so)
    check_binary("${DIST}/${program}")
    file(COPY_FILE "${DIST}/${program}" "${bin}/${program}")
endforeach()
# The engine resolves its private libraries via $ORIGIN. Avoid exporting a
# library search path to the user's file picker or Vulkan drivers.
check_binary("${SDL_LIBRARY}")
file(COPY_FILE "${SDL_LIBRARY}" "${bin}/libSDL2-2.0.so.0")
file(COPY_FILE "${SDL_NOTICE}" "${licenses}/SDL2.txt")
file(COPY_FILE "${SDK_LICENSE}" "${licenses}/PS3Recomp.txt")
file(CHMOD "${bin}/the-beatle-band-launcher" "${bin}/TheBeatleBand"
    PERMISSIONS OWNER_READ OWNER_WRITE OWNER_EXECUTE GROUP_READ GROUP_EXECUTE WORLD_READ WORLD_EXECUTE)
file(CREATE_LINK "usr/bin/the-beatle-band-launcher" "${app}/AppRun" SYMBOLIC)

foreach(ext IN ITEMS desktop svg)
    configure_file("${assets}/${name}.${ext}" "${app}/${name}.${ext}" @ONLY NEWLINE_STYLE UNIX)
endforeach()
file(CREATE_LINK "${name}.svg" "${app}/.DirIcon" SYMBOLIC)
execute_process(COMMAND "${DESKTOP_VALIDATE}" "${app}/${name}.desktop" COMMAND_ERROR_IS_FATAL ANY)

# Keep the runtime at offset zero. The Type 2 runtime reads SquashFS directly
# after its own ELF image. Publish only a complete file on the same filesystem.
set(payload "${stage}/payload.squashfs")
execute_process(COMMAND "${CMAKE_COMMAND}" -E env --unset=SOURCE_DATE_EPOCH
    "${SQUASHFS}" "${app}" "${payload}" -noappend -all-root -no-xattrs
    -comp zstd -b 256K -processors 4 -mkfs-time 0 -all-time 0 -no-progress
    COMMAND_ERROR_IS_FATAL ANY)
set(candidate "${output}.${token}.tmp")
execute_process(COMMAND "${CMAKE_COMMAND}" -E cat "${RUNTIME}" "${payload}"
    OUTPUT_FILE "${candidate}" COMMAND_ERROR_IS_FATAL ANY)
file(CHMOD "${candidate}" PERMISSIONS OWNER_READ OWNER_WRITE OWNER_EXECUTE GROUP_READ GROUP_EXECUTE WORLD_READ WORLD_EXECUTE)
file(RENAME "${candidate}" "${output}")
file(REMOVE_RECURSE "${stage}")
file(SHA256 "${output}" digest)
message(STATUS "AppImage: ${output} (SHA-256 ${digest})")
