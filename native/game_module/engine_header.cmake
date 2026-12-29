# The SDK template requires a PPU header at configure time. Use the fixed
# ABI portion from a synthetic probe, never a game-specific header.
file(READ build/ppu-probe/ppu_recomp.h header)
string(FIND "${header}" "void func_00539400(" first)
if(first LESS 0)
    message(FATAL_ERROR "Unexpected synthetic PPU header")
endif()
string(SUBSTRING "${header}" 0 ${first} header)
string(REPLACE "extern const func_entry function_table[];" "extern const func_entry *function_table;" header "${header}")
string(REPLACE "extern const uint64_t  function_table_count;" "extern uint64_t function_table_count;" header "${header}")
file(CONFIGURE OUTPUT build/engine-abi/ppu_recomp.h CONTENT "${header}" @ONLY)
file(CONFIGURE OUTPUT build/engine-abi/engine.cpp CONTENT "#include \"module_host.cpp\"\n")
