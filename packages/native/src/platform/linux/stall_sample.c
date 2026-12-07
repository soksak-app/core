// The sample of the threads of a stalled host on Linux (stall_sample.h, docs/spec/hosts.md#linux-thread-sample).
//
// A thread of Linux reads the registers of another thread of its process only through a signal to that thread or through ptrace,
// and ptrace refuses a tracer of its own thread group. The sample therefore follows the sampling profilers of Chromium and Firefox:
// the sampling thread sends each thread the sample signal with rt_tgsigqueueinfo, the handler stores the registers of the
// interrupted context and waits, the sampling thread copies the stack of the thread with process_vm_readv, which returns an error
// instead of a fault for an unmapped page, and releases the thread, and only then unwinds the copy with libdw, as perf unwinds the
// stack that it copied. The handler calls only functions that are safe in a signal handler, and the sampling thread calls no
// function that takes a lock while a thread waits in the handler, so a thread that holds a lock of the allocator or of the loader
// when the signal arrives keeps no sample from its end. The rounds are paced by the clock, because no event marks the time of a
// sample of a thread that does not run.
#define _GNU_SOURCE
#include "stall_sample.h"

#include <dirent.h>
#include <elfutils/libdwfl.h>
#include <errno.h>
#include <glib.h>
#include <inttypes.h>
#include <linux/futex.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <sys/uio.h>
#include <time.h>
#include <ucontext.h>
#include <unistd.h>

#if !defined(__x86_64__) && !defined(__aarch64__)
#error "stall_sample.c reads the registers of x86_64 and aarch64 only"
#endif

// The length of the sample and the interval of its rounds, which the sample of macOS also takes (one second).
#define SAMPLE_LENGTH_NS 1000000000ull
#define SAMPLE_INTERVAL_NS 10000000ull
// The time that a thread has to answer the signal. A thread that does not answer in it waits in the kernel without being
// interruptible or does not run; it is reported with its kernel state and receives no further signal in the sample.
#define ANSWER_LIMIT_NS 50000000ull
// The longest wait of a thread in the handler, so a sampling thread that never releases it does not hold it.
#define PARK_LIMIT_NS 1000000000ull
// The bytes of a stack that the copy holds from the stack pointer. A frame beyond them is read from the running thread.
#define STACK_COPY_BYTES (64 * 1024)
#define FRAME_LIMIT 256
#if defined(__x86_64__)
// The System V ABI of x86_64 lets a function use 128 bytes below the stack pointer without moving it.
#define RED_ZONE 128
#else
#define RED_ZONE 0
#endif

// The request of one thread: the generation of the request in the high bits and its phase in the low three bits, so a handler
// that runs late for an earlier request cannot take the current one.
enum { PHASE_REQUESTED = 1, PHASE_CLAIMED, PHASE_ANSWERED, PHASE_RELEASED, PHASE_EXPIRED, PHASE_ABANDONED };
static _Atomic uint32_t request;
// The registers of the answering thread, which the handler writes between PHASE_CLAIMED and PHASE_ANSWERED.
static mcontext_t requestRegisters;

static inline uint32_t requestWord(uint32_t generation, uint32_t phase) { return generation << 3 | phase; }

static uint64_t monotonicNs(void) {
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return (uint64_t)now.tv_sec * 1000000000ull + (uint64_t)now.tv_nsec;
}

static void futexWait(_Atomic uint32_t *word, uint32_t value, uint64_t ns) {
    struct timespec timeout = {.tv_sec = (time_t)(ns / 1000000000ull), .tv_nsec = (long)(ns % 1000000000ull)};
    syscall(SYS_futex, word, FUTEX_WAIT_PRIVATE, value, &timeout, NULL, 0);
}

static void futexWake(_Atomic uint32_t *word) { syscall(SYS_futex, word, FUTEX_WAKE_PRIVATE, 1, NULL, NULL, 0); }

// The handler of the sample signal. It answers only a signal of the sampling thread of this process for the current request: it
// stores the registers of the interrupted context, wakes the sampling thread and waits until that thread released it.
static void answerSample(int signal, siginfo_t *info, void *context) {
    (void)signal;
    if (info == NULL || info->si_code != SI_QUEUE || info->si_pid != getpid()) return;
    int saved = errno;
    uint32_t generation = (uint32_t)(uintptr_t)info->si_value.sival_ptr;
    uint32_t expected = requestWord(generation, PHASE_REQUESTED);
    if (atomic_compare_exchange_strong(&request, &expected, requestWord(generation, PHASE_CLAIMED))) {
        requestRegisters = ((const ucontext_t *)context)->uc_mcontext;
        uint32_t answered = requestWord(generation, PHASE_ANSWERED);
        atomic_store(&request, answered);
        futexWake(&request);
        uint64_t start = monotonicNs();
        while (atomic_load(&request) == answered) {
            uint64_t waited = monotonicNs() - start;
            if (waited >= PARK_LIMIT_NS) {
                uint32_t current = answered;
                if (atomic_compare_exchange_strong(&request, &current, requestWord(generation, PHASE_ABANDONED))) {
                    futexWake(&request);
                }
                break;
            }
            futexWait(&request, answered, PARK_LIMIT_NS - waited);
        }
    }
    errno = saved;
}

static pthread_once_t installOnce = PTHREAD_ONCE_INIT;
static int installError;

static void install(void) {
    struct sigaction action = {0};
    action.sa_sigaction = answerSample;
    // SA_ONSTACK runs the handler on the signal stack of a thread that has one, as the Go runtime requires of a handler on its
    // threads; SA_RESTART restarts the system calls that the signal interrupts where the kernel restarts them.
    action.sa_flags = SA_SIGINFO | SA_ONSTACK | SA_RESTART;
    sigfillset(&action.sa_mask);
    if (sigaction(SP_STALL_SAMPLE_SIGNAL, &action, NULL)) installError = errno;
}

int sp_stall_sample_install(void) {
    pthread_once(&installOnce, install);
    return installError;
}

// A stack of a thread: the program counters from the innermost frame, whether each is the interrupted one, and the reason that
// the unwind ended before the outermost frame, or NULL.
typedef struct {
    Dwarf_Addr pcs[FRAME_LIMIT];
    bool activations[FRAME_LIMIT];
    int count;
    char *end;
} Stack;

// The registers and the copy of the stack of the thread that libdw unwinds.
typedef struct {
    mcontext_t registers;
    uintptr_t base;
    unsigned char copy[STACK_COPY_BYTES];
    size_t length;
} UnwindSource;

static uintptr_t stackPointer(const mcontext_t *registers) {
#if defined(__x86_64__)
    return (uintptr_t)registers->gregs[REG_RSP];
#else
    return (uintptr_t)registers->sp;
#endif
}

static bool readLive(Dwarf_Addr address, void *into, size_t size) {
    struct iovec local = {into, size}, remote = {(void *)(uintptr_t)address, size};
    return process_vm_readv(getpid(), &local, 1, &remote, 1, 0) == (ssize_t)size;
}

static pid_t noThread(Dwfl *dwfl, void *source, void **thread) {
    (void)dwfl;
    (void)source;
    (void)thread;
    return 0;
}

static bool getThread(Dwfl *dwfl, pid_t tid, void *source, void **thread) {
    (void)dwfl;
    (void)tid;
    *thread = source;
    return true;
}

// Reads a word of the stack from the copy, and a word outside it from the memory of the process, as perf reads the words of a
// sample outside its copy of the stack from the mapped files.
static bool readWord(Dwfl *dwfl, Dwarf_Addr address, Dwarf_Word *result, void *argument) {
    (void)dwfl;
    const UnwindSource *source = argument;
    if (address >= source->base && address - source->base + sizeof *result <= source->length) {
        memcpy(result, source->copy + (address - source->base), sizeof *result);
        return true;
    }
    return readLive(address, result, sizeof *result);
}

// Gives libdw the registers in the DWARF numbering of the architecture (x86_64_initreg.c and aarch64_initreg.c of elfutils).
static bool initialRegisters(Dwfl_Thread *thread, void *argument) {
    const mcontext_t *registers = &((const UnwindSource *)argument)->registers;
#if defined(__x86_64__)
    const greg_t *g = registers->gregs;
    Dwarf_Word dwarf[17] = {(Dwarf_Word)g[REG_RAX], (Dwarf_Word)g[REG_RDX], (Dwarf_Word)g[REG_RCX], (Dwarf_Word)g[REG_RBX],
        (Dwarf_Word)g[REG_RSI], (Dwarf_Word)g[REG_RDI], (Dwarf_Word)g[REG_RBP], (Dwarf_Word)g[REG_RSP], (Dwarf_Word)g[REG_R8],
        (Dwarf_Word)g[REG_R9], (Dwarf_Word)g[REG_R10], (Dwarf_Word)g[REG_R11], (Dwarf_Word)g[REG_R12], (Dwarf_Word)g[REG_R13],
        (Dwarf_Word)g[REG_R14], (Dwarf_Word)g[REG_R15], (Dwarf_Word)g[REG_RIP]};
    if (!dwfl_thread_state_registers(thread, 0, 17, dwarf)) return false;
    dwfl_thread_state_register_pc(thread, (Dwarf_Word)g[REG_RIP]);
#else
    Dwarf_Word dwarf[32];
    for (int index = 0; index < 31; index++) dwarf[index] = (Dwarf_Word)registers->regs[index];
    dwarf[31] = (Dwarf_Word)registers->sp;
    if (!dwfl_thread_state_registers(thread, 0, 32, dwarf)) return false;
    dwfl_thread_state_register_pc(thread, (Dwarf_Word)registers->pc);
#endif
    return true;
}

static const Dwfl_Thread_Callbacks threadCallbacks = {
    .next_thread = noThread,
    .get_thread = getThread,
    .memory_read = readWord,
    .set_initial_registers = initialRegisters,
};

static int addFrame(Dwfl_Frame *frame, void *argument) {
    Stack *stack = argument;
    Dwarf_Addr pc;
    bool activation;
    if (!dwfl_frame_pc(frame, &pc, &activation)) return DWARF_CB_ABORT;
    if (stack->count == FRAME_LIMIT) {
        stack->end = g_strdup_printf("the stack has more than %d frames", FRAME_LIMIT);
        return DWARF_CB_ABORT;
    }
    stack->pcs[stack->count] = pc;
    stack->activations[stack->count] = activation;
    stack->count++;
    return DWARF_CB_OK;
}

// What the sample holds of one thread.
typedef struct {
    pid_t tid;
    char *name;
    int rounds;
    int answers;
    int states[128];
    // The kernel states and the stacks, each a text with the number of rounds that found it.
    GHashTable *kernel;
    GHashTable *stacks;
    // Why the thread receives no further signal in this sample, or NULL.
    char *signalNote;
    // The last round whose list of the threads held the thread, and whether the thread ended during the sample.
    int lastRound;
    bool ended;
} ThreadRecord;

typedef struct {
    Dwfl *dwfl;
    UnwindSource *source;
    GHashTable *threads;
    GPtrArray *order;
    pid_t pid;
} Sample;

static void freeRecord(gpointer data) {
    ThreadRecord *record = data;
    g_free(record->name);
    g_hash_table_unref(record->kernel);
    g_hash_table_unref(record->stacks);
    g_free(record->signalNote);
    g_free(record);
}

// Reads the file of the thread into text and removes its last newline. Returns false when the thread no longer exists or the
// read fails, with the error number in errno.
static bool readTaskFile(pid_t tid, const char *name, char *text, size_t size) {
    char path[64];
    snprintf(path, sizeof path, "/proc/self/task/%d/%s", tid, name);
    FILE *file = fopen(path, "re");
    if (file == NULL) return false;
    size_t length = fread(text, 1, size - 1, file);
    int failed = ferror(file);
    fclose(file);
    if (failed) {
        errno = EIO;
        return false;
    }
    text[length] = 0;
    if (length > 0 && text[length - 1] == '\n') text[length - 1] = 0;
    return true;
}

static void countText(GHashTable *table, char *text) {
    gpointer count = g_hash_table_lookup(table, text);
    if (count == NULL) {
        g_hash_table_insert(table, text, GINT_TO_POINTER(1));
    } else {
        g_hash_table_insert(table, text, GINT_TO_POINTER(GPOINTER_TO_INT(count) + 1));
    }
}

// Reads the state, the system call and the wait channel of the thread and counts them. Returns false when the thread ended.
static bool readKernelState(ThreadRecord *record) {
    char stat[1024], call[256], channel[128];
    if (!readTaskFile(record->tid, "stat", stat, sizeof stat)) return false;
    // The state follows the name, which ends at the last parenthesis because a name may hold one.
    const char *close = strrchr(stat, ')');
    if (close == NULL || close[1] != ' ' || close[2] == 0) return false;
    char state = close[2];
    record->states[(unsigned char)state & 127]++;
    GString *text = g_string_new(NULL);
    g_string_append_printf(text, "state %c", state);
    if (readTaskFile(record->tid, "syscall", call, sizeof call)) {
        if (strcmp(call, "running") == 0) {
            g_string_append(text, ", running");
        } else if (strncmp(call, "-1 ", 3) == 0) {
            g_string_append(text, ", in no system call");
        } else {
            g_string_append_printf(text, ", system call %ld", strtol(call, NULL, 10));
        }
    } else {
        g_string_append_printf(text, ", system call unreadable: %s", g_strerror(errno));
    }
    if (readTaskFile(record->tid, "wchan", channel, sizeof channel) && strcmp(channel, "0") != 0 && channel[0] != 0) {
        g_string_append_printf(text, ", wait channel %s", channel);
    }
    countText(record->kernel, g_string_free(text, false));
    return true;
}

// Whether the thread blocks the sample signal, from the mask SigBlk of its status.
static bool blocksSignal(pid_t tid) {
    char status[4096];
    if (!readTaskFile(tid, "status", status, sizeof status)) return false;
    const char *line = strstr(status, "\nSigBlk:");
    if (line == NULL) return false;
    unsigned long long mask = strtoull(line + 8, NULL, 16);
    return mask >> (SP_STALL_SAMPLE_SIGNAL - 1) & 1;
}

// Copies the stack of the parked thread from its stack pointer. The remote ranges end at page boundaries, so a read that meets an
// unmapped page returns the pages before it.
static void copyStack(UnwindSource *source, pid_t pid, size_t page) {
    uintptr_t from = stackPointer(&source->registers) - RED_ZONE;
    struct iovec local = {source->copy, STACK_COPY_BYTES};
    struct iovec remote[STACK_COPY_BYTES / 4096 + 2];
    size_t count = 0;
    for (uintptr_t at = from, end = from + STACK_COPY_BYTES; at < end && count < sizeof remote / sizeof remote[0]; count++) {
        uintptr_t next = (at / page + 1) * page;
        if (next > end) next = end;
        remote[count] = (struct iovec){(void *)at, next - at};
        at = next;
    }
    ssize_t copied = process_vm_readv(pid, &local, 1, remote, count, 0);
    source->base = from;
    source->length = copied < 0 ? 0 : (size_t)copied;
}

// The generation of the last request. The sample and the read of one stack pointer (sp_stall_sample_stack_pointer_for_test) take
// their generations from this one counter under the lock of the sample, so a late handler of an expired request of either never
// finds a request of the same generation.
static uint32_t lastGeneration;

static uint32_t nextGeneration(void) {
    lastGeneration = (lastGeneration + 1) & 0x1fffffff;
    if (lastGeneration == 0) lastGeneration = 1;
    return lastGeneration;
}

// Asks the thread for its registers. Returns 1 while the thread waits in the handler with its registers in registers, 0 when the
// thread did not answer in time, and the negative error number when the kernel refused the signal.
static int requestRegistersOf(pid_t pid, pid_t tid, uint32_t generation, mcontext_t *registers) {
    atomic_store(&request, requestWord(generation, PHASE_REQUESTED));
    siginfo_t info = {0};
    info.si_signo = SP_STALL_SAMPLE_SIGNAL;
    info.si_code = SI_QUEUE;
    info.si_pid = pid;
    info.si_uid = getuid();
    info.si_value.sival_ptr = (void *)(uintptr_t)generation;
    if (syscall(SYS_rt_tgsigqueueinfo, pid, tid, SP_STALL_SAMPLE_SIGNAL, &info)) {
        int error = errno;
        atomic_store(&request, 0);
        return -error;
    }
    uint64_t deadline = monotonicNs() + ANSWER_LIMIT_NS;
    for (;;) {
        uint32_t current = atomic_load(&request);
        if (current == requestWord(generation, PHASE_ANSWERED)) {
            *registers = requestRegisters;
            return 1;
        }
        uint64_t now = monotonicNs();
        if (current == requestWord(generation, PHASE_REQUESTED)) {
            if (now >= deadline) {
                // The pending signal runs the handler later, which finds another request and returns at once.
                if (atomic_compare_exchange_strong(&request, &current, requestWord(generation, PHASE_EXPIRED))) return 0;
                continue;
            }
            futexWait(&request, current, deadline - now);
        } else {
            // The handler claimed the request and stores the registers.
            futexWait(&request, current, 1000000);
        }
    }
}

// Releases the thread that waits in the handler for the request of generation. Returns false when the thread left the handler
// before, at the end of its longest wait.
static bool releaseThread(uint32_t generation) {
    uint32_t parked = requestWord(generation, PHASE_ANSWERED);
    bool released = atomic_compare_exchange_strong(&request, &parked, requestWord(generation, PHASE_RELEASED));
    futexWake(&request);
    return released;
}

static void sampleThread(Sample *sample, ThreadRecord *record, size_t page, int round) {
    uint32_t generation = nextGeneration();
    int answered = requestRegistersOf(sample->pid, record->tid, generation, &sample->source->registers);
    if (answered == -ESRCH) {
        record->ended = true;
        return;
    }
    if (answered < 0) {
        record->signalNote = g_strdup_printf("the kernel refused the sample signal in round %d: %s", round, g_strerror(-answered));
        return;
    }
    if (answered == 0) {
        record->signalNote = g_strdup_printf("did not answer the sample signal within %llu ms in round %d",
            ANSWER_LIMIT_NS / 1000000, round);
        return;
    }
    copyStack(sample->source, sample->pid, page);
    if (!releaseThread(generation)) {
        record->signalNote = g_strdup_printf("left the handler before its stack was copied in round %d", round);
        return;
    }
    record->answers++;
    Stack *stack = g_new0(Stack, 1);
    if (dwfl_getthread_frames(sample->dwfl, record->tid, addFrame, stack) != 0 && stack->end == NULL) {
        stack->end = g_strdup(dwfl_errmsg(-1));
    }
    GString *key = g_string_new(NULL);
    for (int index = 0; index < stack->count; index++) {
        g_string_append_printf(key, "%c%" PRIx64 " ", stack->activations[index] ? 'a' : 'r', (uint64_t)stack->pcs[index]);
    }
    if (stack->end) g_string_append_printf(key, "|%s", stack->end);
    g_free(stack->end);
    g_free(stack);
    countText(record->stacks, g_string_free(key, false));
}

// Lists the threads of the process except the calling thread into tids.
static bool listThreads(GArray *tids, pid_t self, char **error) {
    DIR *tasks = opendir("/proc/self/task");
    if (tasks == NULL) {
        *error = g_strdup_printf("thread sample: open /proc/self/task: %s", g_strerror(errno));
        return false;
    }
    g_array_set_size(tids, 0);
    struct dirent *entry;
    while ((entry = readdir(tasks)) != NULL) {
        if (entry->d_name[0] < '0' || entry->d_name[0] > '9') continue;
        pid_t tid = (pid_t)strtol(entry->d_name, NULL, 10);
        if (tid != self) g_array_append_val(tids, tid);
    }
    closedir(tasks);
    return true;
}

static ThreadRecord *recordOf(Sample *sample, pid_t tid) {
    ThreadRecord *record = g_hash_table_lookup(sample->threads, GINT_TO_POINTER(tid));
    if (record) return record;
    record = g_new0(ThreadRecord, 1);
    record->tid = tid;
    char name[64];
    record->name = g_strdup(readTaskFile(tid, "comm", name, sizeof name) ? name : "?");
    record->kernel = g_hash_table_new_full(g_str_hash, g_str_equal, g_free, NULL);
    record->stacks = g_hash_table_new_full(g_str_hash, g_str_equal, g_free, NULL);
    if (blocksSignal(tid)) record->signalNote = g_strdup("blocks the sample signal");
    g_hash_table_insert(sample->threads, GINT_TO_POINTER(tid), record);
    g_ptr_array_add(sample->order, record);
    return record;
}

static gint byRounds(gconstpointer left, gconstpointer right, gpointer table) {
    int a = GPOINTER_TO_INT(g_hash_table_lookup(table, *(char *const *)left));
    int b = GPOINTER_TO_INT(g_hash_table_lookup(table, *(char *const *)right));
    return a != b ? b - a : strcmp(*(char *const *)left, *(char *const *)right);
}

// The keys of the table, the one that most rounds found first.
static GPtrArray *sortedKeys(GHashTable *table) {
    GPtrArray *keys = g_ptr_array_new();
    GHashTableIter iterator;
    gpointer key;
    g_hash_table_iter_init(&iterator, table);
    while (g_hash_table_iter_next(&iterator, &key, NULL)) g_ptr_array_add(keys, key);
    g_ptr_array_sort_with_data(keys, byRounds, table);
    return keys;
}

static void writeFrame(FILE *file, Dwfl *dwfl, Dwarf_Addr pc, bool activation) {
    // A return address follows the call, so its call is found at the address before it.
    Dwarf_Addr lookup = activation ? pc : pc - 1;
    Dwfl_Module *module = dwfl_addrmodule(dwfl, lookup);
    if (module == NULL) {
        fprintf(file, "    0x%016" PRIx64 " ???\n", (uint64_t)pc);
        return;
    }
    Dwarf_Addr start;
    const char *path = dwfl_module_info(module, NULL, &start, NULL, NULL, NULL, NULL, NULL);
    const char *slash = path ? strrchr(path, '/') : NULL;
    const char *name = slash ? slash + 1 : (path ? path : "?");
    GElf_Off offset;
    GElf_Sym symbol;
    const char *function = dwfl_module_addrinfo(module, lookup, &offset, &symbol, NULL, NULL, NULL);
    if (function) {
        uint64_t at = (uint64_t)(offset + (activation ? 0 : 1));
        fprintf(file, "    0x%016" PRIx64 " %s+0x%" PRIx64 " (%s)\n", (uint64_t)pc, function, at, name);
    } else {
        fprintf(file, "    0x%016" PRIx64 " ??? (%s+0x%" PRIx64 ")\n", (uint64_t)pc, name, (uint64_t)(pc - start));
    }
}

static void writeStack(FILE *file, Dwfl *dwfl, const char *key, int rounds) {
    fprintf(file, "  Stack in %d rounds:\n", rounds);
    const char *at = key;
    while (*at == 'a' || *at == 'r') {
        bool activation = *at == 'a';
        char *end;
        uint64_t pc = strtoull(at + 1, &end, 16);
        writeFrame(file, dwfl, pc, activation);
        at = end + 1;
    }
    if (*at == '|') fprintf(file, "    The unwind ended: %s.\n", at + 1);
}

static void writeThread(FILE *file, Dwfl *dwfl, const ThreadRecord *record) {
    fprintf(file, "Thread %d %s: in %d rounds, a stack in %d rounds\n", record->tid, record->name, record->rounds, record->answers);
    fprintf(file, "  States:");
    bool first = true;
    for (int state = 0; state < 128; state++) {
        if (record->states[state] == 0) continue;
        fprintf(file, "%s %c %d", first ? "" : ",", state, record->states[state]);
        first = false;
    }
    fprintf(file, "\n");
    GPtrArray *kernel = sortedKeys(record->kernel);
    for (guint index = 0; index < kernel->len; index++) {
        const char *text = g_ptr_array_index(kernel, index);
        fprintf(file, "  Kernel: %d rounds %s\n", GPOINTER_TO_INT(g_hash_table_lookup(record->kernel, text)), text);
    }
    g_ptr_array_unref(kernel);
    if (record->signalNote) fprintf(file, "  Signal: %s.\n", record->signalNote);
    if (record->ended) fprintf(file, "  Ended during the sample.\n");
    GPtrArray *stacks = sortedKeys(record->stacks);
    for (guint index = 0; index < stacks->len; index++) {
        const char *key = g_ptr_array_index(stacks, index);
        writeStack(file, dwfl, key, GPOINTER_TO_INT(g_hash_table_lookup(record->stacks, key)));
    }
    g_ptr_array_unref(stacks);
    fprintf(file, "\n");
}

static pthread_mutex_t sampling = PTHREAD_MUTEX_INITIALIZER;

static bool sampleInto(FILE *file, const char *path, Sample *sample, char **error) {
    pid_t self = gettid();
    size_t page = (size_t)sysconf(_SC_PAGESIZE);
    GArray *tids = g_array_new(false, false, sizeof(pid_t));
    uint64_t start = monotonicNs(), elapsed = 0;
    int rounds = 0;
    bool listed = true;
    // A round starts every interval from the start, so the sample has the length divided by the interval rounds. A round that
    // ends after the start of the next one is followed at once by the next.
    while ((uint64_t)rounds * SAMPLE_INTERVAL_NS < SAMPLE_LENGTH_NS) {
        uint64_t next = start + (uint64_t)rounds * SAMPLE_INTERVAL_NS;
        if (monotonicNs() < next) {
            struct timespec until = {.tv_sec = (time_t)(next / 1000000000ull), .tv_nsec = (long)(next % 1000000000ull)};
            while (clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &until, NULL) == EINTR) {
            }
        }
        rounds++;
        if (!(listed = listThreads(tids, self, error))) break;
        for (guint index = 0; index < tids->len; index++) {
            ThreadRecord *record = recordOf(sample, g_array_index(tids, pid_t, index));
            if (record->ended) continue;
            record->lastRound = rounds;
            if (!readKernelState(record)) {
                record->ended = true;
                continue;
            }
            record->rounds++;
            if (record->signalNote == NULL) sampleThread(sample, record, page, rounds);
        }
        // A thread that the list of this round does not hold ended.
        for (guint index = 0; index < sample->order->len; index++) {
            ThreadRecord *record = g_ptr_array_index(sample->order, index);
            if (record->lastRound != rounds) record->ended = true;
        }
    }
    g_array_unref(tids);
    if (!listed) return false;
    // The last round samples the last interval, which ends one second after the start, so the sample ends there.
    uint64_t end = start + SAMPLE_LENGTH_NS;
    if (monotonicNs() < end) {
        struct timespec until = {.tv_sec = (time_t)(end / 1000000000ull), .tv_nsec = (long)(end % 1000000000ull)};
        while (clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &until, NULL) == EINTR) {
        }
    }
    elapsed = monotonicNs() - start;
    fprintf(file, "Sample of process %d for %llu ms: %d rounds, one every %llu ms.\n", sample->pid,
        (unsigned long long)(elapsed / 1000000), rounds, SAMPLE_INTERVAL_NS / 1000000);
    fprintf(file, "The sampling thread %d is not sampled.\n", self);
    fprintf(file,
        "A stack lists its frames from the innermost; the first address is where the signal interrupted the thread, and every "
        "other address is a return address.\n\n");
    for (guint index = 0; index < sample->order->len; index++) {
        writeThread(file, sample->dwfl, g_ptr_array_index(sample->order, index));
    }
    if (fflush(file) || ferror(file)) {
        *error = g_strdup_printf("thread sample: write %s: %s", path, g_strerror(errno));
        return false;
    }
    return true;
}

static char *mallocText(char *text) {
    char *copy = strdup(text);
    g_free(text);
    return copy;
}

bool sp_stall_sample(const char *path, char **error) {
    *error = NULL;
    int installed = sp_stall_sample_install();
    if (installed) {
        *error = mallocText(g_strdup_printf("thread sample: install the handler of the sample signal: %s", g_strerror(installed)));
        return false;
    }
    if (pthread_mutex_trylock(&sampling)) {
        *error = strdup("thread sample: another sample of the threads runs");
        return false;
    }
    char *failure = NULL;
    FILE *file = fopen(path, "we");
    if (file == NULL) {
        failure = g_strdup_printf("thread sample: open %s: %s", path, g_strerror(errno));
        pthread_mutex_unlock(&sampling);
        *error = mallocText(failure);
        return false;
    }
    // The symbols come from the symbol tables of the mapped files and from separate debug files under /usr/lib/debug that their
    // build ID names; the sample asks no debuginfod server, so a sample reads no network.
    static const Dwfl_Callbacks callbacks = {
        .find_elf = dwfl_linux_proc_find_elf,
        .find_debuginfo = dwfl_build_id_find_debuginfo,
    };
    Sample sample = {.pid = getpid()};
    sample.dwfl = dwfl_begin(&callbacks);
    if (sample.dwfl == NULL) {
        failure = g_strdup_printf("thread sample: libdw: %s", dwfl_errmsg(-1));
    } else {
        dwfl_report_begin(sample.dwfl);
        int reported = dwfl_linux_proc_report(sample.dwfl, sample.pid);
        if (dwfl_report_end(sample.dwfl, NULL, NULL) != 0 || reported != 0) {
            failure = g_strdup_printf("thread sample: report the modules of process %d: %s", sample.pid,
                reported > 0 ? g_strerror(reported) : dwfl_errmsg(-1));
        }
    }
    if (failure == NULL) {
        sample.source = g_new0(UnwindSource, 1);
        if (!dwfl_attach_state(sample.dwfl, NULL, sample.pid, &threadCallbacks, sample.source)) {
            failure = g_strdup_printf("thread sample: attach the unwinder to process %d: %s", sample.pid, dwfl_errmsg(-1));
        }
    }
    if (failure == NULL) {
        sample.threads = g_hash_table_new(g_direct_hash, g_direct_equal);
        sample.order = g_ptr_array_new_with_free_func(freeRecord);
        if (!sampleInto(file, path, &sample, &failure)) {
            if (failure == NULL) failure = g_strdup("thread sample: the sample failed without its reason");
        }
        g_hash_table_unref(sample.threads);
        g_ptr_array_unref(sample.order);
    }
    if (fclose(file) && failure == NULL) failure = g_strdup_printf("thread sample: close %s: %s", path, g_strerror(errno));
    if (sample.dwfl) dwfl_end(sample.dwfl);
    g_free(sample.source);
    pthread_mutex_unlock(&sampling);
    if (failure) {
        *error = mallocText(failure);
        return false;
    }
    return true;
}

int sp_stall_sample_stack_pointer_for_test(pid_t tid, uintptr_t *sp) {
    int installed = sp_stall_sample_install();
    if (installed) return -installed;
    if (pthread_mutex_trylock(&sampling)) return -EBUSY;
    mcontext_t registers;
    uint32_t generation = nextGeneration();
    int answered = requestRegistersOf(getpid(), tid, generation, &registers);
    if (answered == 1) {
        // The stack pointer is read before the release, while the registers are those of the thread that waits in the handler.
        *sp = stackPointer(&registers);
        if (!releaseThread(generation)) answered = -ETIMEDOUT;
    } else if (answered == 0) {
        answered = -ETIMEDOUT;
    }
    pthread_mutex_unlock(&sampling);
    return answered == 1 ? 0 : answered;
}
