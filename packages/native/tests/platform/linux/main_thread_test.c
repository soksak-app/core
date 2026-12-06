// The native library owns the installed thread dispatch functions, so every host binding uses the same dispatch state, and it
// owns the main-thread protocol of the purego build, which these checks run with C threads in place of the Go worker and with
// test functions in place of crosscall2 and syscallX.
#define _GNU_SOURCE
#include "main_thread_linux.h"
#include "host_api_ui_queue.h"
#include <glib.h>
#include <pthread.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static int workerCalls;
static int mainCalls;
static void worker(sp_main_thread_task task, void *context) { workerCalls++; task(context); }
static void mainThread(sp_main_thread_task task, void *context) { mainCalls++; task(context); }

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static void nothing(void *context) { (void)context; }
static void store(void *context) { *(int *)context = 17; }
static void storeOther(void *context) { *(int *)context = 23; }

static void checkMissing(bool missingWorker) {
    int output[2];
    if (pipe(output) != 0) { perror("pipe"); exit(2); }
    fflush(NULL);
    pid_t child = fork();
    if (child < 0) { perror("fork"); exit(2); }
    if (child == 0) {
        close(output[0]);
        if (dup2(output[1], STDERR_FILENO) < 0) _exit(2);
        close(output[1]);
        hostInstallMainThread(missingWorker ? NULL : worker, missingWorker ? mainThread : NULL);
        if (missingWorker) hostRunOnWorker(nothing, NULL);
        else hostRunOnMain(nothing, NULL);
        _exit(3);
    }
    close(output[1]);
    int status = 0;
    if (waitpid(child, &status, 0) != child) { perror("waitpid"); exit(2); }
    char message[1024];
    ssize_t count = read(output[0], message, sizeof(message) - 1);
    if (count < 0) { perror("read"); exit(2); }
    message[count] = '\0';
    close(output[0]);
    const char *missing = missingWorker ? "main-thread function hostRunOnWorker is not installed"
                                        : "main-thread function hostRunOnMain is not installed";
    check(WIFSIGNALED(status) && WTERMSIG(status) == SIGABRT && strstr(message, missing) != NULL,
          missingWorker ? "a missing worker ends the process and names the missing function"
                        : "a missing main-thread function ends the process and names the missing function");
}

// The stand-ins of purego: testEnter enters a callback as crosscall2 does, by calling the function with the frame, and testCall
// makes the call that a block describes, as syscallX does.
typedef struct {
    void (*function)(void *argument);
    void *argument;
} test_block;

static void testEnter(void *function, void *frame, int count, uintptr_t context) {
    (void)count;
    (void)context;
    ((void (*)(void *))function)(frame);
}

static void testCall(void *block) { ((test_block *)block)->function(((test_block *)block)->argument); }

static pthread_t mainPthread;
static pthread_t workerPthread;

// A thread record: the thread that ran a function and whether the protocol counted it as the worker.
typedef struct {
    pthread_t thread;
    bool ran;
    bool worker;
} thread_record;

static void recordThread(void *context) {
    thread_record *record = context;
    record->thread = pthread_self();
    record->worker = sp_main_thread_is_worker();
    record->ran = true;
}

static bool ranOn(const thread_record *record, pthread_t thread) { return record->ran && pthread_equal(record->thread, thread); }

static void *runWorker(void *unused) {
    (void)unused;
    sp_main_thread_worker_loop();
    return NULL;
}

static pthread_t startThread(void *(*function)(void *), void *argument) {
    pthread_t thread;
    int failure = pthread_create(&thread, NULL, function, argument);
    if (failure != 0) {
        fprintf(stderr, "pthread_create: %s\n", strerror(failure));
        exit(2);
    }
    return thread;
}

static void joinThread(pthread_t thread) {
    int failure = pthread_join(thread, NULL);
    if (failure != 0) {
        fprintf(stderr, "pthread_join: %s\n", strerror(failure));
        exit(2);
    }
}

static void *callbackOnThread(void *context) {
    sp_main_thread_callback((void *)recordThread, context, 0, 0);
    return NULL;
}

// A call of the worker in a step, the callback that it emits on the main thread, and the tasks of the worker.
typedef struct {
    thread_record step, call, nested, inlineTask, mainTask;
    bool nestedBeforeCallEnded;
} forward_case;

static void nestedStep(void *context) { recordThread(&((forward_case *)context)->nested); }

static void callOnMain(void *context) {
    forward_case *state = context;
    recordThread(&state->call);
    sp_main_thread_callback((void *)nestedStep, state, 0, 0);
    state->nestedBeforeCallEnded = state->nested.ran;
}

static void forwardingStep(void *context) {
    forward_case *state = context;
    recordThread(&state->step);
    test_block block = {callOnMain, state};
    sp_main_thread_call(&block);
    hostRunOnWorker(recordThread, &state->inlineTask);
    hostRunOnMain(recordThread, &state->mainTask);
}

// A call of another thread while the main thread waits in a step: the step holds the main thread until the call is attached to
// the default main context, and the call records whether the step was still open when it ran.
typedef struct {
    atomic_bool inStep;
    bool ranInStep;
    bool attachedDuringStep;
    thread_record call;
    pthread_t thread;
} idle_case;

static void idleCall(void *context) {
    idle_case *state = context;
    state->ranInStep = atomic_load(&state->inStep);
    recordThread(&state->call);
}

static void *callFromThread(void *context) {
    test_block block = {idleCall, context};
    sp_main_thread_call(&block);
    return NULL;
}

static void readPending(void *context) { *(bool *)context = g_main_context_pending(NULL); }

static void holdingStep(void *context) {
    idle_case *state = context;
    atomic_store(&state->inStep, true);
    state->thread = startThread(callFromThread, state);
    // No event tells another thread that a source was attached to the default main context, so the step asks the main thread,
    // through calls of the worker, whether the context has a pending source, until it has one or 10 seconds passed.
    struct timespec start, now, pause = {0, 1000000};
    clock_gettime(CLOCK_MONOTONIC, &start);
    bool pending = false;
    for (;;) {
        hostRunOnMain(readPending, &pending);
        if (pending) break;
        clock_gettime(CLOCK_MONOTONIC, &now);
        if (now.tv_sec - start.tv_sec >= 10) break;
        nanosleep(&pause, NULL);
    }
    state->attachedDuringStep = pending;
    atomic_store(&state->inStep, false);
}

// Case N4 of the plan: a call of the worker runs a nested main loop, which dispatches the idle source of a call of another
// thread, and that call emits a callback, which runs as a nested step of the waiting worker.
typedef struct {
    thread_record foreign, nested, step;
    bool nestedInLoop;
    pthread_t thread;
} nested_loop_case;

static void nestedLoopStep(void *context) { recordThread(&((nested_loop_case *)context)->nested); }

static void foreignTask(void *context) {
    nested_loop_case *state = context;
    recordThread(&state->foreign);
    sp_main_thread_callback((void *)nestedLoopStep, state, 0, 0);
}

static void *runOnMainFromThread(void *context) {
    hostRunOnMain(foreignTask, context);
    return NULL;
}

static void nestedLoopCall(void *context) {
    nested_loop_case *state = context;
    state->thread = startThread(runOnMainFromThread, state);
    while (!state->foreign.ran) g_main_context_iteration(NULL, TRUE);
    state->nestedInLoop = state->nested.ran;
}

static void nestedLoopWorkerStep(void *context) {
    nested_loop_case *state = context;
    recordThread(&state->step);
    test_block block = {nestedLoopCall, state};
    sp_main_thread_call(&block);
}

// Each protocol error runs in a child process, which must end with SIGABRT and write the message to the standard error.
static void checkProtocolError(void (*start)(void), const char *message, const char *name) {
    int output[2];
    if (pipe(output) != 0) { perror("pipe"); exit(2); }
    fflush(NULL);
    pid_t child = fork();
    if (child < 0) { perror("fork"); exit(2); }
    if (child == 0) {
        close(output[0]);
        if (dup2(output[1], STDERR_FILENO) < 0) _exit(2);
        close(output[1]);
        start();
        _exit(3);
    }
    close(output[1]);
    char text[1024];
    size_t length = 0;
    for (;;) {
        ssize_t count = read(output[0], text + length, sizeof(text) - 1 - length);
        if (count < 0) { perror("read"); exit(2); }
        length += (size_t)count;
        if (count == 0 || length == sizeof(text) - 1) break;
    }
    text[length] = '\0';
    close(output[0]);
    int status = 0;
    if (waitpid(child, &status, 0) != child) { perror("waitpid"); exit(2); }
    bool passed = WIFSIGNALED(status) && WTERMSIG(status) == SIGABRT && strstr(text, message) != NULL;
    if (!passed) fprintf(stderr, "child status %d, standard error: %s\n", status, text);
    check(passed, name);
}

static void hookBeforeStart(void) { sp_main_thread_callback((void *)nothing, NULL, 0, 0); }

static void *runOnWorkerFromThread(void *unused) {
    (void)unused;
    hostRunOnWorker(nothing, NULL);
    return NULL;
}

static void runOnWorkerFromAnotherThread(void) {
    sp_main_thread_start(testCall, testEnter);
    joinThread(startThread(runOnWorkerFromThread, NULL));
}

// A host either installs its own main-thread functions or starts the protocol, whose start installs its task entries.
static void installAfterStart(void) {
    sp_main_thread_start(testCall, testEnter);
    hostInstallMainThread(worker, mainThread);
}

static void startAfterInstall(void) {
    hostInstallMainThread(worker, mainThread);
    sp_main_thread_start(testCall, testEnter);
}

// A full slot: the main thread puts a step in the slot of the worker, which no worker takes, and a signal handler on the main
// thread enters a second callback while the main thread waits.
static pid_t mainTask;
static atomic_bool calling;

static void secondCallback(int signal) {
    (void)signal;
    sp_main_thread_callback((void *)nothing, NULL, 0, 0);
}

// The main thread puts its step in the slot before its first system call after calling is set, so the signal waits until the
// main thread is in a futex call. No event reports that another thread entered a system call, so the thread reads the system
// call of the main thread from /proc until it is futex, for at most 10 seconds.
static void *signalInWait(void *unused) {
    (void)unused;
    char path[64];
    snprintf(path, sizeof path, "/proc/self/task/%d/syscall", (int)mainTask);
    struct timespec pause = {0, 1000000};
    for (int attempt = 0; attempt < 10000; attempt++) {
        if (atomic_load(&calling)) {
            FILE *file = fopen(path, "r");
            if (file == NULL) { perror(path); _exit(2); }
            long number = -1;
            int scanned = fscanf(file, "%ld", &number);
            fclose(file);
            if (scanned == 1 && number == SYS_futex) {
                pthread_kill(mainPthread, SIGUSR2);
                return NULL;
            }
        }
        nanosleep(&pause, NULL);
    }
    fprintf(stderr, "the main thread did not wait in a futex call within 10 seconds\n");
    _exit(4);
}

static void fullSlot(void) {
    sp_main_thread_start(testCall, testEnter);
    struct sigaction action = {.sa_handler = secondCallback};
    sigemptyset(&action.sa_mask);
    if (sigaction(SIGUSR2, &action, NULL) != 0) { perror("sigaction"); _exit(2); }
    mainPthread = pthread_self();
    mainTask = (pid_t)syscall(SYS_gettid);
    startThread(signalInWait, NULL);
    atomic_store(&calling, true);
    sp_main_thread_callback((void *)nothing, NULL, 0, 0);
}

// The run loop: the loop of the framework returns its status, the end runs on the worker as a step, and the main thread keeps
// iterating the default main context, which a call of another thread shows before that thread ends the process.
typedef struct {
    thread_record loop, ended, after;
    int status;
} run_case;

static run_case runState;

static int testLoop(void *application, int count, char **arguments) {
    (void)count;
    (void)arguments;
    recordThread(&((run_case *)application)->loop);
    return 7;
}

static void endedStep(void *context);

// testEnded stands in for the purego callback of the end, which enters the callback hook.
static void testEnded(int status) {
    runState.status = status;
    sp_main_thread_callback((void *)endedStep, &runState, 0, 0);
}

static void *endProcess(void *unused) {
    (void)unused;
    hostRunOnMain(recordThread, &runState.after);
    check(ranOn(&runState.after, mainPthread),
          "the main thread keeps iterating the default main context after the end of the loop");
    exit(failures ? 1 : 0);
}

static void endedStep(void *context) {
    run_case *state = context;
    recordThread(&state->ended);
    check(ranOn(&state->loop, mainPthread), "the run loop runs the loop of the framework on the main thread");
    check(ranOn(&state->ended, workerPthread) && state->ended.worker && state->status == 7,
          "the run loop hands the end of the loop with its status to the worker as a step");
    int failure = pthread_detach(startThread(endProcess, NULL));
    if (failure != 0) {
        fprintf(stderr, "pthread_detach: %s\n", strerror(failure));
        exit(2);
    }
}

static void checkProtocol(void) {
    // The checks above installed test functions; the protocol starts only in a library without them.
    hostInstallMainThread(NULL, NULL);
    checkProtocolError(hookBeforeStart, "main-thread protocol: sp_main_thread_callback: the protocol is not started",
                       "a hook before the start of the protocol ends the process with its message");
    checkProtocolError(runOnWorkerFromAnotherThread,
                       "main-thread protocol: hostRunOnWorker: the calling thread is neither the main thread nor the worker",
                       "a task for the worker from another thread ends the process with its message");
    checkProtocolError(installAfterStart,
                       "main-thread protocol: hostInstallMainThread: the protocol is started and its task entries are the "
                       "main-thread functions",
                       "an installation of main-thread functions after the start of the protocol ends the process with its message");
    checkProtocolError(startAfterInstall,
                       "main-thread protocol: sp_main_thread_start: a host installed main-thread functions of its own",
                       "a start of the protocol after an installation of main-thread functions ends the process with its message");
    checkProtocolError(fullSlot, "main-thread protocol: sp_main_thread_callback: the slot of the worker holds a record",
                       "a full slot ends the process with its message");

    mainPthread = pthread_self();
    sp_main_thread_start(testCall, testEnter);
    bool hasWorker = false, hasMain = false;
    hostMainThreadInstalled(&hasWorker, &hasMain);
    check(hasWorker && hasMain, "the start of the protocol installs its task entries as the main-thread functions");
    workerPthread = startThread(runWorker, NULL);
    check(!sp_main_thread_is_worker(), "the main thread is not the worker");

    thread_record callback = {0};
    sp_main_thread_callback((void *)recordThread, &callback, 0, 0);
    check(ranOn(&callback, workerPthread) && callback.worker, "a callback that the main thread enters runs on the worker");

    thread_record foreignCallback = {0};
    pthread_t foreign = startThread(callbackOnThread, &foreignCallback);
    joinThread(foreign);
    check(ranOn(&foreignCallback, foreign) && !foreignCallback.worker,
          "a callback that another thread enters runs on that thread");

    thread_record mainCall = {0};
    test_block block = {recordThread, &mainCall};
    sp_main_thread_call(&block);
    check(ranOn(&mainCall, mainPthread), "a call of the main thread runs on the main thread at once");

    forward_case forward = {0};
    hostRunOnWorker(forwardingStep, &forward);
    check(ranOn(&forward.step, workerPthread), "a task of the main thread for the worker runs on the worker as a step");
    check(ranOn(&forward.call, mainPthread), "a call of the worker in a step runs on the main thread through the slot");
    check(ranOn(&forward.nested, workerPthread) && forward.nestedBeforeCallEnded,
          "a callback that a call of the worker emits runs on the worker as a nested step before the call ends");
    check(ranOn(&forward.inlineTask, workerPthread), "a task of the worker for the worker runs at once");
    check(ranOn(&forward.mainTask, mainPthread), "a task of the worker for the main thread runs on the main thread");

    idle_case idle = {0};
    hostRunOnWorker(holdingStep, &idle);
    check(idle.attachedDuringStep && !idle.call.ran,
          "a call of another thread waits in the default main context while the main thread waits in a step");
    while (!idle.call.ran) g_main_context_iteration(NULL, TRUE);
    joinThread(idle.thread);
    check(ranOn(&idle.call, mainPthread) && !idle.ranInStep,
          "a call of another thread runs on the main thread from an idle source after the step ended");

    nested_loop_case nested = {0};
    hostRunOnWorker(nestedLoopWorkerStep, &nested);
    joinThread(nested.thread);
    check(ranOn(&nested.step, workerPthread) && ranOn(&nested.foreign, mainPthread) && ranOn(&nested.nested, workerPthread) &&
              nested.nestedInLoop,
          "a nested main loop of a call of the worker runs a call of another thread, whose callback runs as a nested step");

    runState.status = -1;
    sp_main_thread_run(testLoop, &runState, 0, NULL, testEnded);
    check(false, "the run loop does not return");
    exit(1);
}

int main(void) {
    bool hasWorker = true, hasMain = true;
    mainThreadInstalled(&hasWorker, &hasMain);
    check(!hasWorker && !hasMain, "the native library initially has neither thread dispatch function");

    installMainThread((uintptr_t)worker, 0);
    mainThreadInstalled(&hasWorker, &hasMain);
    check(hasWorker && !hasMain, "a missing main-thread function is reported independently");
    installMainThread(0, (uintptr_t)mainThread);
    mainThreadInstalled(&hasWorker, &hasMain);
    check(!hasWorker && hasMain, "a missing worker function is reported independently");

    installMainThread((uintptr_t)worker, (uintptr_t)mainThread);
    mainThreadInstalled(&hasWorker, &hasMain);
    check(hasWorker && hasMain, "both thread dispatch functions are installed through the host API");
    int value = 0;
    hostRunOnWorker(store, &value);
    check(value == 17 && workerCalls == 1 && mainCalls == 0,
          "a worker task completes through the installed worker before returning");
    hostRunOnMain(storeOther, &value);
    check(value == 23 && workerCalls == 1 && mainCalls == 1,
          "a main-thread call completes through the installed main-thread function before returning");
    checkMissing(true);
    checkMissing(false);
    checkProtocol();
}
