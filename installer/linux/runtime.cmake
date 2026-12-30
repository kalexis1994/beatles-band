# Cache only the fixed release. An offline override must pass the same check.
set(release 20251108)
set(expected "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d")
if(NOT RUNTIME)
    set(RUNTIME "${work}/runtime-${release}-x86_64")
    if(NOT EXISTS "${RUNTIME}")
        file(DOWNLOAD
            "https://github.com/AppImage/type2-runtime/releases/download/${release}/runtime-x86_64"
            "${RUNTIME}.part" TLS_VERIFY ON EXPECTED_HASH "SHA256=${expected}" TIMEOUT 90)
        file(RENAME "${RUNTIME}.part" "${RUNTIME}")
    endif()
endif()
file(SHA256 "${RUNTIME}" actual)
if(NOT actual STREQUAL expected)
    message(FATAL_ERROR "Unexpected AppImage runtime. Use the ${release} x86-64 release.")
endif()
