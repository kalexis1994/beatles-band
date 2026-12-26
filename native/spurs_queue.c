#include "cellSpurs.h"
#include "spu_coherency.h"
#include <stdbool.h>
#include <string.h>

extern uint8_t *vm_base;
extern s32 sdk_queue_push(u64 queue, u64 data, u32 blocking);
extern s32 sdk_queue_pop(u64 queue, u64 data, u32 peek, u32 blocking);
extern void spu_taskset_signal_task(uint32_t taskset, uint32_t task);

// Keep synchronous console I/O out of the audio thread. The SDK logs every
// signal before waking the task, which can block for an entire audio period.
s32 _cellSpursSendSignal(void *taskset, u32 task) {
    const uint32_t address = (uint32_t)(uintptr_t)taskset;
    if (address)
        spu_taskset_signal_task(address, task);
    return CELL_OK;
}

enum { TRANSFER, DELEGATE, RETRY_LATER, INVALID };
enum { MESSAGE_BYTES = 0x1080 };
typedef struct {
    uint8_t bytes[128];
} QueueLine;
typedef struct {
    uint32_t status, slot_address, taskset, task;
} Plan;
extern Plan band_plan_transfer(QueueLine *line, bool push, bool peek);

static s32 queue_transfer(u64 queue, u64 data, bool push, bool peek, u32 blocking) {
    if (!queue || !data || !vm_base)
        return (s32)CELL_SPURS_TASK_ERROR_NULL_POINTER;
    if (queue > UINT32_MAX || (queue & 127) || data > UINT32_MAX - MESSAGE_BYTES)
        return (s32)CELL_SPURS_TASK_ERROR_INVAL;

    if (!blocking) {
        QueueLine snapshot;
        spu_lockline_lock();
        memcpy(&snapshot, vm_base + queue, sizeof snapshot);
        const Plan plan = band_plan_transfer(&snapshot, push, peek);
        if (plan.status == TRANSFER) {
            uint8_t *slot = vm_base + plan.slot_address;
            uint8_t *payload = vm_base + data;
            memmove(push ? slot : payload, push ? payload : slot, MESSAGE_BYTES);
            if (!peek) {
                memcpy(vm_base + queue, &snapshot, sizeof snapshot);
                spu_coh_notify_write((uint32_t)queue);
            }
        }
        spu_lockline_unlock();

        if (plan.status == TRANSFER) {
            // The signal path can acquire the lock again.
            if (plan.taskset)
                spu_taskset_signal_task(plan.taskset, plan.task);
            return CELL_OK;
        }
        // The stream retries queue operations on AGAIN. BUSY is used for
        // event polling and would let a failed peek replay the previous PCM.
        if (plan.status == RETRY_LATER)
            return (s32)CELL_SPURS_TASK_ERROR_AGAIN;
        if (plan.status == INVALID)
            return (s32)CELL_SPURS_TASK_ERROR_INVAL;
    }
    return push ? sdk_queue_push(queue, data, blocking)
                : sdk_queue_pop(queue, data, peek, blocking);
}

s32 cellSpursQueuePushBody(u64 queue, u64 data, u32 blocking) {
    return queue_transfer(queue, data, true, false, blocking);
}

s32 cellSpursQueuePopBody(u64 queue, u64 data, u32 peek, u32 blocking) {
    return queue_transfer(queue, data, false, peek != 0, blocking);
}
