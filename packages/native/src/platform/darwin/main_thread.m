#import <Foundation/Foundation.h>
#include <objc/message.h>
#include <pthread.h>
#include <pthread/qos.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "main_thread.h"
#include "main_thread_darwin.h"

// The main-thread functions of main_thread.h: those that a host installed, or the task entries of the main-thread protocol of
// main_thread_darwin.h, which its start installs.
typedef void (*main_thread_function)(void (^)(void));
static _Atomic(main_thread_function) installedWorker, installedMain;
static atomic_bool started;

// A protocol error ends the process: write is safe on every thread, and no Go code may run on the main thread to report it.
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

void hostInstallMainThread(void (*worker)(void (^)(void)), void (*main)(void (^)(void))) {
    if (atomic_load(&started))
        protocolError("hostInstallMainThread", "the protocol is started and its task entries are the main-thread functions");
    atomic_store(&installedWorker, worker);
    atomic_store(&installedMain, main);
}

// A call before the installation went past the check of the start of the library (RequireMainThread), so it is a programming
// error: the process ends with the name of the missing function instead of running the block on the calling thread.
static void hostAbortMissing(const char *name) {
    fprintf(stderr, "main-thread function %s is not installed: the framework adapter installs it through darwin.InstallMainThread "
                    "or starts the main-thread protocol before the start of the library, and a test installs a test function in "
                    "its TestMain\n", name);
    abort();
}

void hostRunOnWorker(void (^task)(void)) {
    main_thread_function worker = atomic_load(&installedWorker);
    if (worker == NULL) hostAbortMissing("hostRunOnWorker");
    worker(task);
}

void hostRunOnMain(void (^call)(void)) {
    main_thread_function main = atomic_load(&installedMain);
    if (main == NULL) hostAbortMissing("hostRunOnMain");
    main(call);
}

void hostMainThreadInstalled(bool *worker, bool *main) {
    *worker = atomic_load(&installedWorker) != NULL;
    *main = atomic_load(&installedMain) != NULL;
}

// The main-thread protocol (main_thread_darwin.h). Each side waits on a word of its own under a condition variable and runs the
// records that the other side puts in its slot meanwhile; macOS offers no public futex, and the condition variable of each side is
// signaled only by the other side.
typedef enum { RECORD_ENTER, RECORD_CALL, RECORD_TASK } record_kind;

// A record lives on the stack of the thread that waits for it until its done word is set.
typedef struct {
    record_kind kind;
    void *function;
    void *argument;
    int count;
    uintptr_t context;
    void (^task)(void);
    atomic_bool done;
} main_thread_record;

typedef struct {
    pthread_mutex_t lock;
    pthread_cond_t changed;
    uint64_t value;
} wait_word;

static sp_main_thread_call_function callFunction;
static sp_main_thread_enter enterFunction;
static atomic_bool workerClaimed;
static atomic_bool workerStarted;
static pthread_t workerThread;
static wait_word mainWord = {PTHREAD_MUTEX_INITIALIZER, PTHREAD_COND_INITIALIZER, 0};
static wait_word workerWord = {PTHREAD_MUTEX_INITIALIZER, PTHREAD_COND_INITIALIZER, 0};
static _Atomic(main_thread_record *) mainSlot, workerSlot;

static uint64_t readWord(wait_word *word) {
    pthread_mutex_lock(&word->lock);
    uint64_t value = word->value;
    pthread_mutex_unlock(&word->lock);
    return value;
}

// waitWord returns when the word differs from seen, which a signal after the read of seen makes it do.
static void waitWord(wait_word *word, uint64_t seen) {
    pthread_mutex_lock(&word->lock);
    while (word->value == seen) pthread_cond_wait(&word->changed, &word->lock);
    pthread_mutex_unlock(&word->lock);
}

static void signalWord(wait_word *word) {
    pthread_mutex_lock(&word->lock);
    word->value++;
    pthread_cond_broadcast(&word->changed);
    pthread_mutex_unlock(&word->lock);
}

static void requireStarted(const char *where) {
    if (!atomic_load(&started)) protocolError(where, "the protocol is not started");
}

static bool onMainThread(void) { return pthread_main_np() != 0; }

bool sp_main_thread_is_worker(void) { return atomic_load(&workerStarted) && pthread_equal(pthread_self(), workerThread); }

// The worker runs a record of the main thread as a step, in an autorelease pool of its own, and marks it done.
static void runStep(main_thread_record *record) {
    @autoreleasepool {
        if (record->kind == RECORD_ENTER) enterFunction(record->function, record->argument, record->count, record->context);
        else record->task();
    }
    atomic_store(&record->done, true);
    signalWord(&mainWord);
}

// The worker waits until its record is done, or without end for NULL, and runs each step that the main thread hands it meanwhile.
static void workerWait(main_thread_record *record) {
    for (;;) {
        uint64_t seen = readWord(&workerWord);
        if (record != NULL && atomic_load(&record->done)) return;
        main_thread_record *step = atomic_exchange(&workerSlot, NULL);
        if (step != NULL) {
            runStep(step);
            continue;
        }
        waitWord(&workerWord, seen);
    }
}

// A call of the worker runs in the pool of the step that the main thread waits in, so what it returns stays valid until that step
// ends.
static void runOnMain(main_thread_record *record) {
    if (record->kind == RECORD_CALL) callFunction(record->argument);
    else record->task();
}

// The main thread waits until its step is done and meanwhile runs only the records of the worker, never a source of the run loop,
// so work of another thread never runs inside a step.
static void mainWait(main_thread_record *step) {
    for (;;) {
        uint64_t seen = readWord(&mainWord);
        if (atomic_load(&step->done)) return;
        main_thread_record *record = atomic_exchange(&mainSlot, NULL);
        if (record != NULL) {
            runOnMain(record);
            atomic_store(&record->done, true);
            signalWord(&workerWord);
            continue;
        }
        waitWord(&mainWord, seen);
    }
}

static void handToWorker(const char *where, main_thread_record *step) {
    main_thread_record *expected = NULL;
    if (!atomic_compare_exchange_strong(&workerSlot, &expected, step))
        protocolError(where, "the slot of the worker holds a record");
    signalWord(&workerWord);
    mainWait(step);
}

// The worker runs only in steps, so the main thread waits in a step whenever the worker hands it a record.
static void handToMain(const char *where, main_thread_record *record) {
    main_thread_record *expected = NULL;
    if (!atomic_compare_exchange_strong(&mainSlot, &expected, record))
        protocolError(where, "the slot of the main thread holds a record");
    signalWord(&mainWord);
    workerWait(record);
}

// A record of the main thread runs at once, a record of the worker on the waiting main thread, and a record of another thread on
// that thread.
static void runOnMainThread(const char *where, main_thread_record *record) {
    requireStarted(where);
    if (sp_main_thread_is_worker()) handToMain(where, record);
    else runOnMain(record);
}

static void runOnWorkerTask(void (^task)(void)) {
    if (!onMainThread()) {
        task();
        return;
    }
    main_thread_record step = {.kind = RECORD_TASK, .task = task};
    handToWorker("hostRunOnWorker", &step);
}

static void runOnMainTask(void (^task)(void)) {
    main_thread_record record = {.kind = RECORD_TASK, .task = task};
    runOnMainThread("hostRunOnMain", &record);
}

void sp_main_thread_start(sp_main_thread_call_function call, sp_main_thread_enter enter) {
    if (atomic_load(&started)) protocolError("sp_main_thread_start", "the protocol is already started");
    if (!onMainThread()) protocolError("sp_main_thread_start", "the calling thread is not the main thread");
    if (call == NULL || enter == NULL) protocolError("sp_main_thread_start", "the call or the enter function is NULL");
    if (atomic_load(&installedWorker) != NULL || atomic_load(&installedMain) != NULL)
        protocolError("sp_main_thread_start", "a host installed main-thread functions of its own");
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
    // The main thread waits for this thread on a condition variable, which passes no priority, so this thread runs at the class of
    // the main thread of an application.
    if (pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0) != 0)
        protocolError("sp_main_thread_worker_loop", "the worker cannot take the user-interactive class");
    pthread_setname_np("main-thread worker");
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

// A source that is never signaled keeps the main run loop from finishing for want of sources once the application stopped.
static void keepAlive(void *info) { (void)info; }

int sp_main_thread_run(void *application, sp_main_thread_ended ended) {
    requireStarted("sp_main_thread_run");
    if (!onMainThread()) protocolError("sp_main_thread_run", "the calling thread is not the main thread");
    ((void (*)(id, SEL))objc_msgSend)((id)application, sel_registerName("run"));
    ended(0);
    CFRunLoopSourceContext context = {.perform = keepAlive};
    CFRunLoopSourceRef source = CFRunLoopSourceCreate(kCFAllocatorDefault, 0, &context);
    CFRunLoopAddSource(CFRunLoopGetMain(), source, kCFRunLoopCommonModes);
    for (;;) CFRunLoopRun();
}
