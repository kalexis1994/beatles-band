# Adapt the same private PPU unit as the microphone gain hook. Only the
# BLES00532 four-block policy uses the Rust cursor checks.
function(band_bind_multistream_writer source)
    set(code "${${source}}")
    set(poll [=[loc_005393EC:
        ctx->gpr[3] = (int64_t)(int32_t)(0x3E8);
        ctx->gpr[11] = (int64_t)(int32_t)(0x8D);
        lv2_syscall(ctx);
        ctx->gpr[29] = vm_read32(ctx->gpr[1] + 0x70);
        ctx->gpr[11] = vm_read64(ctx->gpr[29] + 0x0);
        ctx->gpr[9] = ctx->gpr[31] - ctx->gpr[11];]=])
    set(copy [=[loc_00539468:
        ctx->gpr[0] = vm_read32(ctx->gpr[1] + 0x8C);]=])
    foreach(site IN ITEMS poll copy)
        string(FIND "${code}" "${${site}}" first)
        string(FIND "${code}" "${${site}}" last REVERSE)
        if(first LESS 0 OR NOT first EQUAL last)
            message(FATAL_ERROR "Review the BLES00532 Multistream ${site} site")
        endif()
    endforeach()
    set(cursor "vm_read64(vm_read32(ctx->gpr[1] + 0x70))")
    set(blocks "vm_read64(ctx->gpr[1] + 0x80)")
    set(paced "loc_005393EC:
        if (!band_multistream_four_block_queue || band_multistream_wait(${cursor}, ctx->gpr[31], ${blocks})) {
            ctx->gpr[3] = (int64_t)(int32_t)(0x3E8);
            ctx->gpr[11] = (int64_t)(int32_t)(0x8D);
            lv2_syscall(ctx);
        }
        ctx->gpr[29] = vm_read32(ctx->gpr[1] + 0x70);
        ctx->gpr[11] = vm_read64(ctx->gpr[29] + 0x0);
        if (band_multistream_four_block_queue)
            ctx->gpr[31] = band_multistream_slot(ctx->gpr[11], ctx->gpr[31], ${blocks});
        ctx->gpr[9] = ctx->gpr[31] - ctx->gpr[11];")
    string(REPLACE "${poll}" "${paced}" code "${code}")
    string(REPLACE "${copy}" "${copy}
        if (band_multistream_four_block_queue)
            ctx->gpr[31] = band_multistream_slot(${cursor}, ctx->gpr[31], ${blocks});" code "${code}")
    set(abi [=[extern "C" bool band_multistream_wait(unsigned long long, unsigned long long, unsigned long long);
extern "C" unsigned long long band_multistream_slot(unsigned long long, unsigned long long, unsigned long long);]=])
    set(${source} "${abi}\n${code}" PARENT_SCOPE)
endfunction()
