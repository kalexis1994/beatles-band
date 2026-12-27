// A song browser can allocate more than 64 distinct preview events over time.
#include <windows.h>
#include <assert.h>
#include <stdio.h>
#include "cellSpurs.h"
#include "event_flag_locks.h"

enum { FLAG_COUNT = 1024, MASK = 16 };
static uint8_t memory[(FLAG_COUNT + 1) * 128];
static uint8_t *vm_base = memory;
static int line_locked;
void (*g_spu_line_commit_hook)(uint32_t);
void (*g_rsx_main_release_hook)(uint32_t);
static void spurs_commit_hook(uint32_t line) { ef_line_committed(line); }
static void spurs_line_committed(uint32_t line) { (void)line; }
void spu_lockline_lock(void) { assert(!line_locked); line_locked = 1; }
void spu_lockline_unlock(void) { assert(line_locked); line_locked = 0; }
int spu_coh_is_reserved(uint32_t line) { (void)line; return 0; }
void spu_coh_notify_write(uint32_t address) { (void)address; assert(0); }

static u8 vm_read8(u32 address) { return memory[address]; }
static u16 vm_read16(u32 address) { return memory[address] * 256u + memory[address + 1]; }
static void vm_write8(u32 address, u8 value) { memory[address] = value; }
static void vm_write16(u32 address, u16 value) {
    memory[address] = value >> 8;
    memory[address + 1] = (u8)value;
}
static void vm_write64(u32 address, u64 value) {
    for (unsigned offset = 0; offset < 8; ++offset)
        memory[address + offset] = (u8)(value >> ((7 - offset) * 8));
}
#include "event_flag_probe.inc"

static CellSpursEventFlag *flag(unsigned index) {
    return (CellSpursEventFlag *)(uintptr_t)(index * 128);
}

int main(void) {
    for (unsigned i = 1; i <= FLAG_COUNT; ++i) {
        assert(cellSpursEventFlagInitialize(NULL, flag(i), CELL_SPURS_EVENT_FLAG_CLEAR_AUTO, 1) == CELL_OK);
        vm_write16(i * 128, 3);
    }
    assert(ef_sync_get(128) == ef_sync_get(65 * 128));
    assert(cellSpursEventFlagInitialize(NULL, flag(65), 0, 1) == CELL_OK);
    vm_write16(MASK, 1);
    assert(cellSpursEventFlagTryWait(flag(65), (u16 *)MASK, CELL_SPURS_EVENT_FLAG_AND)
           == CELL_SPURS_TASK_ERROR_BUSY);
    assert(vm_read16(128) == 3);
    vm_write16(65 * 128, 3);
    for (unsigned i = FLAG_COUNT; i; --i) {
        vm_write16(MASK, 1);
        assert(cellSpursEventFlagTryWait(flag(i), (u16 *)MASK, CELL_SPURS_EVENT_FLAG_AND) == CELL_OK);
        assert(vm_read16(MASK) == 3 && vm_read16(i * 128) == 2);
    }
    assert(!line_locked);
    return 0;
}
