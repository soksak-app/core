#define _GNU_SOURCE
#include <glib.h>
#include <linux/futex.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <unistd.h>

#include "main_thread_linux.h"

// The main-thread protocol of the purego build (main_thread_linux.h). Each side waits on a futex word of its own and runs the
// records that the other side puts in its slot meanwhile. GCond needs a mutex that both sides take around each exchange, and the
// main thread would hold none while it runs a call of the worker anyway; a futex word per side makes an exchange one atomic swap
// and one wake, which GLib makes for GCond on Linux as well.
typedef enum { RECORD_ENTER, RECORD_CALL, RECORD_TASK } record_kind;

// A record lives on the stack of the thread that waits for it until its done word is set.
typedef struct {
    record_kind kind;
    void *function;
    void *argument;
    int count;
    uintptr_t context;
    _Atomic uint32_t done;
} main_thread_record;

static atomic_bool started;
static pthread_t mainThread;
static sp_main_thread_call_function callFunction;
static sp_main_thread_enter enterFunction;
static atomic_bool workerClaimed;
static atomic_bool workerStarted;
static pthread_t workerThread;
static _Atomic uint32_t mainWord, workerWord;
static _Atomic(main_thread_record *) mainSlot, workerSlot;

// A protocol error ends the process: write is safe on every thread and in a signal handler, and no Go code may run on the main
// thread to report the error.
static void writeText(const char *text) {
    size_t length = strlen(text);
    while (length > 0) {
        ssize_t written = write(STDERR_FILENO, text, length);
        if (written <= 0) return;
        text += written;
        length -= (size_t)written;
    }
}

static _Noreturn void protocolError(const char *where, const char *reason) {
    writeText("main-thread protocol: ");
    writeText(where);
    writeText(": ");
    writeText(reason);
    writeText("\n");
    abort();
}

static void futexWait(_Atomic uint32_t *word, uint32_t value) {
    syscall(SYS_futex, word, FUTEX_WAIT_PRIVATE, value, NULL, NULL, 0);
}

static void futexWake(_Atomic uint32_t *word) { syscall(SYS_futex, word, FUTEX_WAKE_PRIVATE, INT32_MAX, NULL, NULL, 0); }

static void signalWord(_Atomic uint32_t *word) {
    atomic_fetch_add(word, 1);
    futexWake(word);
}

static void requireStarted(const char *where) {
    if (!atomic_load(&started)) protocolError(where, "the protocol is not started");
}

static bool onMainThread(void) { return pthread_equal(pthread_self(), mainThread); }

// The main-thread functions: those that a host installed, or the task entries of the protocol, which its start installs.
static _Atomic(sp_main_thread_function) installedWorker, installedMain;

void hostInstallMainThread(sp_main_thread_function worker, sp_main_thread_function main) {
    if (atomic_load(&started))
        protocolError("hostInstallMainThread", "the protocol is started and its task entries are the main-thread functions");
    atomic_store(&installedWorker, worker);
    atomic_store(&installedMain, main);
}

// A call before the installation is a programming error of the binding: the process ends with the name of the missing function
// instead of running the task on the calling thread.
static void hostAbortMissing(const char *name) {
    fprintf(stderr, "main-thread function %s is not installed: the host installs it through installMainThread or starts the "
                    "main-thread protocol before the start of the library, and a test installs a test function before its first "
                    "call\n", name);
    abort();
}

void hostRunOnWorker(sp_main_thread_task task, void *context) {
    sp_main_thread_function worker = atomic_load(&installedWorker);
    if (worker == NULL) hostAbortMissing("hostRunOnWorker");
    worker(task, context);
}

void hostRunOnMain(sp_main_thread_task task, void *context) {
    sp_main_thread_function main = atomic_load(&installedMain);
    if (main == NULL) hostAbortMissing("hostRunOnMain");
    main(task, context);
}

void hostMainThreadInstalled(bool *worker, bool *main) {
    *worker = atomic_load(&installedWorker) != NULL;
    *main = atomic_load(&installedMain) != NULL;
}

bool sp_main_thread_is_worker(void) { return atomic_load(&workerStarted) && pthread_equal(pthread_self(), workerThread); }

// The worker runs a record of the main thread as a step and marks it done.
static void runStep(main_thread_record *record) {
    if (record->kind == RECORD_ENTER) enterFunction(record->function, record->argument, record->count, record->context);
    else ((sp_main_thread_task)record->function)(record->argument);
    atomic_store(&record->done, 1);
    signalWord(&mainWord);
}

// The worker waits until its record is done, or without end for NULL, and runs each step that the main thread hands it meanwhile.
static void workerWait(main_thread_record *record) {
    for (;;) {
        uint32_t seen = atomic_load(&workerWord);
        if (record != NULL && atomic_load(&record->done)) return;
        main_thread_record *step = atomic_exchange(&workerSlot, NULL);
        if (step != NULL) {
            runStep(step);
            continue;
        }
        futexWait(&workerWord, seen);
    }
}

static void runOnMain(main_thread_record *record) {
    if (record->kind == RECORD_CALL) callFunction(record->argument);
    else ((sp_main_thread_task)record->function)(record->argument);
}

// The main thread waits until its step is done and meanwhile runs only the records of the worker, never a source of the default
// main context, so a record of another thread never runs inside a step.
static void mainWait(main_thread_record *step) {
    for (;;) {
        uint32_t seen = atomic_load(&mainWord);
        if (atomic_load(&step->done)) return;
        main_thread_record *record = atomic_exchange(&mainSlot, NULL);
        if (record != NULL) {
            runOnMain(record);
            atomic_store(&record->done, 1);
            signalWord(&workerWord);
            continue;
        }
        futexWait(&mainWord, seen);
    }
}

static void handToWorker(const char *where, main_thread_record *step) {
    if (atomic_exchange(&workerSlot, step) != NULL) protocolError(where, "the slot of the worker holds a record");
    signalWord(&workerWord);
    mainWait(step);
}

// The worker runs only in steps, so the main thread waits in a step whenever the worker hands it a record.
static void handToMain(const char *where, main_thread_record *record) {
    if (atomic_exchange(&mainSlot, record) != NULL) protocolError(where, "the slot of the main thread holds a record");
    signalWord(&mainWord);
    workerWait(record);
}

static gboolean runIdle(gpointer data) {
    main_thread_record *record = data;
    runOnMain(record);
    atomic_store(&record->done, 1);
    // The waiter may return as soon as it reads done, after which the wake addresses a word of its released stack; the kernel
    // reads no memory for a private wake, which at most wakes a later wait on that word, and every wait checks its condition.
    futexWake(&record->done);
    return G_SOURCE_REMOVE;
}

// A record of a thread that is neither the main thread nor the worker runs from an idle source of the default main context. The
// main thread owns that context from its start, so g_main_context_invoke never runs the record on the calling thread.
static void runFromIdle(main_thread_record *record) {
    g_main_context_invoke(NULL, runIdle, record);
    while (!atomic_load(&record->done)) futexWait(&record->done, 0);
}

static void runOnMainThread(const char *where, main_thread_record *record) {
    requireStarted(where);
    if (onMainThread()) runOnMain(record);
    else if (sp_main_thread_is_worker()) handToMain(where, record);
    else runFromIdle(record);
}

static void runOnWorkerTask(sp_main_thread_task task, void *context);
static void runOnMainTask(sp_main_thread_task task, void *context);

void sp_main_thread_start(sp_main_thread_call_function call, sp_main_thread_enter enter) {
    if (atomic_load(&started)) protocolError("sp_main_thread_start", "the protocol is already started");
    if (call == NULL || enter == NULL) protocolError("sp_main_thread_start", "the call or the enter function is NULL");
    if (atomic_load(&installedWorker) != NULL || atomic_load(&installedMain) != NULL)
        protocolError("sp_main_thread_start", "a host installed main-thread functions of its own");
    if (!g_main_context_acquire(NULL))
        protocolError("sp_main_thread_start", "the calling thread cannot acquire the default main context");
    mainThread = pthread_self();
    callFunction = call;
    enterFunction = enter;
    atomic_store(&installedWorker, runOnWorkerTask);
    atomic_store(&installedMain, runOnMainTask);
    atomic_store(&started, true);
}

void sp_main_thread_worker_loop(void) {
    requireStarted("sp_main_thread_worker_loop");
    if (onMainThread()) protocolError("sp_main_thread_worker_loop", "the calling thread is the main thread");
    if (atomic_exchange(&workerClaimed, true)) protocolError("sp_main_thread_worker_loop", "the worker is already started");
    workerThread = pthread_self();
    atomic_store(&workerStarted, true);
    workerWait(NULL);
}

void sp_main_thread_callback(void *function, void *frame, int count, uintptr_t context) {
    requireStarted("sp_main_thread_callback");
    if (!onMainThread()) {
        enterFunction(function, frame, count, context);
        return;
    }
    main_thread_record step = {.kind = RECORD_ENTER, .function = function, .argument = frame, .count = count, .context = context};
    handToWorker("sp_main_thread_callback", &step);
}

void sp_main_thread_call(void *block) {
    main_thread_record record = {.kind = RECORD_CALL, .argument = block};
    runOnMainThread("sp_main_thread_call", &record);
}

// The task entries of the protocol, which hostRunOnWorker and hostRunOnMain call once the protocol is started. A task runs on the
// worker from the main thread as a step and on the worker at once, and a task for the worker from any other thread is a protocol
// error; a task for the main thread runs by the rules of a call.
static void runOnWorkerTask(sp_main_thread_task task, void *context) {
    if (sp_main_thread_is_worker()) {
        task(context);
        return;
    }
    if (!onMainThread()) protocolError("hostRunOnWorker", "the calling thread is neither the main thread nor the worker");
    main_thread_record step = {.kind = RECORD_TASK, .function = (void *)task, .argument = context};
    handToWorker("hostRunOnWorker", &step);
}

static void runOnMainTask(sp_main_thread_task task, void *context) {
    main_thread_record record = {.kind = RECORD_TASK, .function = (void *)task, .argument = context};
    runOnMainThread("hostRunOnMain", &record);
}

int sp_main_thread_run(sp_main_thread_loop loop, void *application, int count, char **arguments, sp_main_thread_ended ended) {
    requireStarted("sp_main_thread_run");
    if (!onMainThread()) protocolError("sp_main_thread_run", "the calling thread is not the main thread");
    ended(loop(application, count, arguments));
    for (;;) g_main_context_iteration(NULL, TRUE);
}
