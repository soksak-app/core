// The native library owns the main-thread protocol of the purego build on macOS (main_thread_darwin.h). These checks run it with
// C threads in place of the Go worker and with test functions in place of crosscall2 and syscallX. The checks of a protocol error
// and of the run loop run in child processes, the run loop and the start errors in children that fork before the parent starts.
#import <Foundation/Foundation.h>
#include <pthread.h>
#include <pthread/qos.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

#include "main_thread.h"
#include "main_thread_darwin.h"

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// The stand-ins of purego: testEnter enters a callback as crosscall2 does, by calling the function with the frame, and testCall
// makes the call that a block describes, as syscallX does.
typedef struct {
    void (*function)(void *);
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

// A thread record: the thread that ran a function, whether the protocol counted it as the worker and its class.
typedef struct {
    bool ran;
    pthread_t thread;
    bool worker;
    qos_class_t qos;
} thread_record;

static void recordThread(void *context) {
    thread_record *record = context;
    record->ran = true;
    record->thread = pthread_self();
    record->worker = sp_main_thread_is_worker();
    record->qos = qos_class_self();
}

static bool ranOn(const thread_record *record, pthread_t thread) { return record->ran && pthread_equal(record->thread, thread); }

static void *runWorker(void *unused) {
    (void)unused;
    sp_main_thread_worker_loop();
    return NULL;
}

static pthread_t startThread(void *(*function)(void *), void *argument) {
    pthread_t thread;
    if (pthread_create(&thread, NULL, function, argument) != 0) {
        perror("pthread_create");
        exit(2);
    }
    return thread;
}

static void joinThread(pthread_t thread) {
    if (pthread_join(thread, NULL) != 0) {
        perror("pthread_join");
        exit(2);
    }
}

static void *callbackOnThread(void *context) {
    sp_main_thread_callback((void *)recordThread, context, 0, 0);
    return NULL;
}

// A call of the worker in a step and the callback that it emits on the main thread, which runs as a nested step.
typedef struct {
    thread_record step, call, nested;
} forward_case;

static void nestedStep(void *context) { recordThread(&((forward_case *)context)->nested); }

static void callOnMain(void *context) {
    forward_case *forward = context;
    recordThread(&forward->call);
    sp_main_thread_callback((void *)nestedStep, forward, 0, 0);
}

static void forwardingStep(void *context) {
    forward_case *forward = context;
    recordThread(&forward->step);
    test_block block = {callOnMain, forward};
    sp_main_thread_call(&block);
}

// An object whose release the step of the worker observes: the worker drains an autorelease pool around each step.
static atomic_bool probeReleased;

@interface MainThreadProtocolProbe : NSObject
@end

@implementation MainThreadProtocolProbe
- (void)dealloc {
    atomic_store(&probeReleased, true);
    [super dealloc];
}
@end

static void autoreleaseInStep(void *context) {
    (void)context;
    [[[MainThreadProtocolProbe alloc] init] autorelease];
}

// The tasks of the main-thread functions: the worker task of the main thread runs on the worker, and the main task of a step
// runs on the waiting main thread.
typedef struct {
    thread_record worker, main;
} task_case;

static void mainTaskInStep(void *context) {
    task_case *tasks = context;
    hostRunOnMain(^{ recordThread(&tasks->main); });
}

static void *tasksOnThread(void *context) {
    task_case *tasks = context;
    hostRunOnWorker(^{ recordThread(&tasks->worker); });
    hostRunOnMain(^{ recordThread(&tasks->main); });
    return NULL;
}

// Each protocol error runs in a child process, which must end with SIGABRT and write the message to the standard error.
static void checkProtocolError(void (*start)(void), const char *message, const char *name) {
    int output[2];
    if (pipe(output) != 0) {
        perror("pipe");
        exit(2);
    }
    fflush(NULL);
    pid_t child = fork();
    if (child < 0) {
        perror("fork");
        exit(2);
    }
    if (child == 0) {
        close(output[0]);
        if (dup2(output[1], STDERR_FILENO) < 0) _exit(2);
        close(output[1]);
        start();
        _exit(3);
    }
    close(output[1]);
    int status = 0;
    if (waitpid(child, &status, 0) != child) {
        perror("waitpid");
        exit(2);
    }
    char text[1024];
    ssize_t count = read(output[0], text, sizeof(text) - 1);
    close(output[0]);
    text[count < 0 ? 0 : count] = '\0';
    check(WIFSIGNALED(status) && WTERMSIG(status) == SIGABRT && strstr(text, message) != NULL, name);
}

static void nothing(void *context) { (void)context; }

static void hookBeforeStart(void) { sp_main_thread_callback((void *)nothing, NULL, 0, 0); }

static void *startFromThread(void *unused) {
    (void)unused;
    sp_main_thread_start(testCall, testEnter);
    return NULL;
}

static void startOffMain(void) { joinThread(startThread(startFromThread, NULL)); }

static void installedWorker(void (^task)(void)) { task(); }
static void installedMain(void (^task)(void)) { task(); }

static void startAfterInstall(void) {
    hostInstallMainThread(installedWorker, installedMain);
    sp_main_thread_start(testCall, testEnter);
}

static void secondStart(void) { sp_main_thread_start(testCall, testEnter); }

static void installAfterStart(void) { hostInstallMainThread(installedWorker, installedMain); }

static void workerLoopOnMain(void) { sp_main_thread_worker_loop(); }

static void secondWorkerLoop(void) { joinThread(startThread(runWorker, NULL)); }

// The run loop: the application of the check answers run at once, and the end of the loop enters its callback through the
// callback hook, as the callback stub of purego does, so it runs on the worker. The child ends from the worker with 0 when the end
// ran on the worker with the status 0 while the main thread waited in the run loop.
@interface MainThreadProtocolApplication : NSObject
- (void)run;
@end

@implementation MainThreadProtocolApplication
- (void)run {
}
@end

static void endedStep(void *context) {
    int status = *(int *)context;
    _exit(sp_main_thread_is_worker() && !pthread_main_np() && status == 0 ? 0 : 4);
}

static void ended(int status) { sp_main_thread_callback((void *)endedStep, &status, 0, 0); }

static void checkRunLoop(void) {
    fflush(NULL);
    pid_t child = fork();
    if (child < 0) {
        perror("fork");
        exit(2);
    }
    if (child == 0) {
        sp_main_thread_start(testCall, testEnter);
        startThread(runWorker, NULL);
        MainThreadProtocolApplication *application = [[MainThreadProtocolApplication alloc] init];
        sp_main_thread_run((void *)application, ended);
        _exit(5);
    }
    int status = 0;
    if (waitpid(child, &status, 0) != child) {
        perror("waitpid");
        exit(2);
    }
    check(WIFEXITED(status) && WEXITSTATUS(status) == 0,
          "the run loop runs the application and hands its end with the status 0 to the worker");
}

int main(void) {
    checkProtocolError(hookBeforeStart, "main-thread protocol: sp_main_thread_callback: the protocol is not started",
                       "a hook before the start is a protocol error");
    checkProtocolError(startOffMain, "main-thread protocol: sp_main_thread_start: the calling thread is not the main thread",
                       "a start on another thread is a protocol error");
    checkProtocolError(startAfterInstall,
                       "main-thread protocol: sp_main_thread_start: a host installed main-thread functions of its own",
                       "a start after an installation is a protocol error");
    checkRunLoop();

    mainPthread = pthread_self();
    sp_main_thread_start(testCall, testEnter);
    bool hasWorker = false, hasMain = false;
    hostMainThreadInstalled(&hasWorker, &hasMain);
    check(hasWorker && hasMain, "the start installs the task entries of the protocol as the main-thread functions");
    check(!sp_main_thread_is_worker(), "the main thread is not the worker");
    workerPthread = startThread(runWorker, NULL);

    thread_record step = {0};
    sp_main_thread_callback((void *)recordThread, &step, 0, 0);
    check(ranOn(&step, workerPthread) && step.worker, "a callback of the main thread runs on the worker as a step");
    check(step.qos == QOS_CLASS_USER_INTERACTIVE, "the worker runs a step at the user-interactive class");

    atomic_store(&probeReleased, false);
    sp_main_thread_callback((void *)autoreleaseInStep, NULL, 0, 0);
    check(atomic_load(&probeReleased), "the worker drains an autorelease pool around each step");

    thread_record other = {0};
    pthread_t otherThread = startThread(callbackOnThread, &other);
    joinThread(otherThread);
    check(ranOn(&other, otherThread) && !other.worker, "a callback of another thread runs on that thread");

    forward_case forward = {0};
    sp_main_thread_callback((void *)forwardingStep, &forward, 0, 0);
    check(ranOn(&forward.step, workerPthread), "the step that forwards a call runs on the worker");
    check(ranOn(&forward.call, mainPthread), "a call of the worker in a step runs on the waiting main thread");
    check(ranOn(&forward.nested, workerPthread), "a callback of a forwarded call runs as a nested step of the waiting worker");

    thread_record direct = {0};
    test_block block = {recordThread, &direct};
    sp_main_thread_call(&block);
    check(ranOn(&direct, mainPthread), "a call of the main thread runs at once");

    task_case mainTasks = {0};
    hostRunOnWorker(^{ recordThread(&mainTasks.worker); });
    sp_main_thread_callback((void *)mainTaskInStep, &mainTasks, 0, 0);
    check(ranOn(&mainTasks.worker, workerPthread), "a worker task of the main thread runs on the worker");
    check(ranOn(&mainTasks.main, mainPthread), "a main task of the worker runs on the waiting main thread");
    int value = ON_WORKER(int, 31) + ON_MAIN(int, 16);
    check(value == 47, "the task entries return the value of each expression");

    task_case otherTasks = {0};
    pthread_t taskThread = startThread(tasksOnThread, &otherTasks);
    joinThread(taskThread);
    check(ranOn(&otherTasks.worker, taskThread) && ranOn(&otherTasks.main, taskThread),
          "both tasks of another thread run on that thread");

    checkProtocolError(secondStart, "main-thread protocol: sp_main_thread_start: the protocol is already started",
                       "a second start is a protocol error");
    checkProtocolError(installAfterStart, "main-thread protocol: hostInstallMainThread: the protocol is started",
                       "an installation after the start is a protocol error");
    checkProtocolError(workerLoopOnMain,
                       "main-thread protocol: sp_main_thread_worker_loop: the calling thread is the main thread",
                       "a worker loop on the main thread is a protocol error");
    checkProtocolError(secondWorkerLoop, "main-thread protocol: sp_main_thread_worker_loop: the worker is already started",
                       "a second worker loop is a protocol error");
    return failures ? 1 : 0;
}
