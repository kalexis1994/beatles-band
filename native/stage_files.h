#pragma once

static SRWLOCK band_stage_files = SRWLOCK_INIT;

static ID3DBlob *shader_disk_cache_load(u32 stage, const char *source, u32 size, u64 hash) {
    AcquireSRWLockExclusive(&band_stage_files);
    ID3DBlob *blob = band_read_stage_file(stage, source, size, hash);
    ReleaseSRWLockExclusive(&band_stage_files);
    return blob;
}

static void shader_disk_cache_store(u32 stage, const char *source, u32 size, u64 hash, ID3DBlob *blob) {
    AcquireSRWLockExclusive(&band_stage_files);
    band_write_stage_file(stage, source, size, hash, blob);
    ReleaseSRWLockExclusive(&band_stage_files);
}
