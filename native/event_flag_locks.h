#pragma once

// Lock lifetime is independent of guest allocations. All event predicates,
// auto-clear masks and task ownership remain in the SDK's guest structures.
enum { BAND_EVENT_LOCK_COUNT = 64 };
typedef struct {
#ifdef _WIN32
    CRITICAL_SECTION cs;
    CONDITION_VARIABLE cv;
#else
    pthread_mutex_t mtx;
    pthread_cond_t cond;
#endif
    long waiters;
} EventFlagSync;

static EventFlagSync event_locks[BAND_EVENT_LOCK_COUNT];
static void spurs_commit_hook(uint32_t line);
static void spurs_line_committed(uint32_t line);
extern void (*g_spu_line_commit_hook)(uint32_t);
extern void (*g_rsx_main_release_hook)(uint32_t);
extern uint32_t band_event_flag_lock(uint32_t address, uint32_t count, void (*initialize)(void));

static void initialize_event_locks(void) {
    for (unsigned i = 0; i < BAND_EVENT_LOCK_COUNT; ++i) {
#ifdef _WIN32
        InitializeCriticalSection(&event_locks[i].cs);
        InitializeConditionVariable(&event_locks[i].cv);
#else
        pthread_mutex_init(&event_locks[i].mtx, NULL);
        pthread_cond_init(&event_locks[i].cond, NULL);
#endif
    }
    g_spu_line_commit_hook = spurs_commit_hook;
    g_rsx_main_release_hook = spurs_line_committed;
}

static EventFlagSync *ef_sync_get(uint32_t address) {
    return &event_locks[band_event_flag_lock(address, BAND_EVENT_LOCK_COUNT, initialize_event_locks)];
}

static inline void ef_lock(EventFlagSync *);
static inline void ef_unlock(EventFlagSync *);
static inline void ef_broadcast(EventFlagSync *);

static void ef_line_committed(uint32_t line) {
    EventFlagSync *sync = ef_sync_get(line);
    if (!__atomic_load_n(&sync->waiters, __ATOMIC_SEQ_CST)) return;
    ef_lock(sync);
    ef_broadcast(sync);
    ef_unlock(sync);
}
