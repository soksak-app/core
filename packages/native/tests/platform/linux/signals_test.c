#include "signals.h"
#include "stall_sample.h"
#include "private/javascriptcore.h"
#include "support/event_wait.h"
#include <JavaScriptCore/JavaScript.h>
#include <pthread.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

static volatile sig_atomic_t earlierHandlerCalls = 0;
static void earlierHandler(int signal) { (void)signal; earlierHandlerCalls++; }

// The recorder of the termination signals keeps the process that sent each one and passes the signal to the handler that
// was installed before it, as the hosts install theirs first.
static int checkSenderRecord(void) {
    struct sigaction earlier = {0};
    earlier.sa_handler = earlierHandler;
    if (sigaction(SIGTERM, &earlier, NULL)) return 20;
    if (sp_termination_signal_sender(SIGTERM) != 0) return 21;
    if (sp_termination_signals_record()) return 22;
    if (kill(getpid(), SIGTERM)) return 23;
    if (earlierHandlerCalls != 1) return 24;
    if (sp_termination_signal_sender(SIGTERM) != getpid()) return 25;
    if (sp_termination_signal_sender(SIGHUP) != 0) return 26;
    puts("PASS: a termination signal records the process that sent it and reaches the earlier handler");
    return 0;
}

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// Whether the mask of the calling thread holds the same signals as expected.
static bool maskIs(const sigset_t *mask, const sigset_t *expected) {
    for (int signal = 1; signal <= SIGRTMAX; signal++) {
        if (sigismember(mask, signal) != sigismember(expected, signal)) return false;
    }
    return true;
}

// Blocks the asynchronous signals with JSC_SIGNAL_FOR_GC set to value, or unset when value is NULL, writes the resulting mask of
// the thread into mask, restores the mask before and returns the result of sp_block_async_signals.
static int blockWith(const char *value, const sigset_t *before, sigset_t *mask) {
    if (value ? setenv("JSC_SIGNAL_FOR_GC", value, 1) : unsetenv("JSC_SIGNAL_FOR_GC")) abort();
    int result = sp_block_async_signals();
    if (pthread_sigmask(SIG_SETMASK, before, mask)) abort();
    if (unsetenv("JSC_SIGNAL_FOR_GC")) abort();
    return result;
}

// JavaScriptCore suspends each thread that took the lock of its virtual machine with SIGUSR1, or with the signal that
// JSC_SIGNAL_FOR_GC names (Thread::initializePlatformThreading of WTF), so the main thread keeps that signal unblocked.
static void checkSuspendSignal(const sigset_t *before) {
    sigset_t standard, named;
    bool standardKept = blockWith(NULL, before, &standard) == 0 && !sigismember(&standard, SIGUSR1) &&
        sigismember(&standard, SIGUSR2) && sigismember(&standard, SIGTERM);
    // A real-time signal that the library does not use.
    const int other = SP_STALL_SAMPLE_SIGNAL + 1;
    char otherValue[16], sample[16];
    snprintf(otherValue, sizeof otherValue, "%d", other);
    snprintf(sample, sizeof sample, "%d", SP_STALL_SAMPLE_SIGNAL);
    bool namedKept = blockWith(otherValue, before, &named) == 0 && !sigismember(&named, other) && sigismember(&named, SIGUSR1);
    check(standardKept && namedKept,
        "the main thread keeps the suspend signal of JavaScriptCore unblocked, SIGUSR1 or the number of JSC_SIGNAL_FOR_GC");
    // Not a number, a number with other text, no signal, SIGKILL, a signal that glibc reserves for its threads, a number beyond
    // the last signal, and the sample signal, whose handler is the one of the library.
    const char *invalid[] = {"", "USR1", "12x", " 12", "0", "-10", "9", "32", "65", sample};
    bool rejected = true;
    for (size_t i = 0; i < sizeof invalid / sizeof invalid[0]; i++) {
        sigset_t mask;
        if (blockWith(invalid[i], before, &mask) == -2 && maskIs(&mask, before)) continue;
        fprintf(stderr, "JSC_SIGNAL_FOR_GC=\"%s\" is accepted or changes the mask\n", invalid[i]);
        rejected = false;
    }
    check(rejected, "a JSC_SIGNAL_FOR_GC that names no signal that JavaScriptCore can use is rejected and leaves the mask unchanged");
}

static atomic_bool collected;
static bool collectionEnded(void *unused) { (void)unused; return atomic_load(&collected); }

static void *collect(void *context) {
    JSSynchronousGarbageCollectForDebugging(context);
    atomic_store(&collected, true);
    eventWake();
    return NULL;
}

// The main thread takes the lock of a virtual machine, which adds it to the threads that the collector suspends, and then blocks
// the asynchronous signals, the order of a host that starts the native library and WebKit before it blocks them. A full
// collection on another thread suspends the main thread while it waits in the GLib main context. Thread::suspend of WTF waits for
// the answer of the suspended thread without a limit, so a main thread that blocks the suspend signal stops the collection until
// the limit of the test ends it.
static void checkCollection(void) {
    JSGlobalContextRef context = JSGlobalContextCreate(NULL);
    JSStringRef script = JSStringCreateWithUTF8CString("globalThis.values = new Array(4096).fill({});");
    JSValueRef exception = NULL;
    JSEvaluateScript(context, script, NULL, NULL, 1, &exception);
    JSStringRelease(script);
    check(exception == NULL, "the main thread runs a script in the virtual machine");
    check(sp_block_async_signals() == 0, "the main thread blocks the asynchronous signals as a host does");
    pthread_t collector;
    if (pthread_create(&collector, NULL, collect, (void *)context)) abort();
    eventWait("the collection of JavaScriptCore on another thread ends", collectionEnded, NULL);
    if (pthread_join(collector, NULL)) abort();
    JSGlobalContextRelease(context);
    check(true, "a collection of JavaScriptCore on another thread suspends the main thread that blocked the asynchronous signals");
}

static void *otherThread(void *unused) {
    return (void *)(long)sp_block_async_signals();
}
int main(void) {
    int recorded = checkSenderRecord();
    if (recorded) return recorded;
    sigset_t before, after;
    if (pthread_sigmask(SIG_BLOCK, NULL, &before)) return 1;
    if (sp_block_async_signals()) return 2;
    if (pthread_sigmask(SIG_BLOCK, NULL, &after)) return 3;
    if (!sigismember(&after, SIGTERM) || !sigismember(&after, SIGPROF) || !sigismember(&after, SIGURG)) return 4;
    const int faults[] = {SIGILL, SIGTRAP, SIGABRT, SIGFPE, SIGBUS, SIGSEGV, SIGSYS};
    for (size_t i = 0; i < sizeof faults / sizeof faults[0]; i++) {
        if (sigismember(&before, faults[i]) != sigismember(&after, faults[i])) return 5;
    }
    pthread_t worker;
    void *result;
    if (pthread_create(&worker, NULL, otherThread, NULL)) return 6;
    if (pthread_join(worker, &result) || (long)result != -1) return 7;
    if (pthread_sigmask(SIG_SETMASK, &before, NULL)) return 8;
    puts("PASS: main-thread asynchronous signals are blocked without changing fault masks");
    puts("PASS: asynchronous signal setup rejects another thread");
    checkSuspendSignal(&before);
    checkCollection();
    return failures ? 1 : 0;
}
