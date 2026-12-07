#define _GNU_SOURCE
#include "signals.h"
#include "stall_sample.h"
#include <pthread.h>
#include <signal.h>
#include <stddef.h>
#include <errno.h>
#include <stdlib.h>
#include <unistd.h>

// The signal with which JavaScriptCore suspends a thread for a collection. Thread::initializePlatformThreading of WTF
// (Source/WTF/wtf/posix/ThreadingPOSIX.cpp) takes SIGUSR1, or the number that the environment variable JSC_SIGNAL_FOR_GC holds
// when sscanf reads one with %d, and installs its handler for that signal. WTF takes SIGUSR1 for a value that holds no number and
// keeps the number at the start of a value with other text, so a value that is not a whole decimal number of a signal is refused
// here instead of read as WTF reads it. A number whose handler sigaction refuses (SIGKILL, SIGSTOP and the signals that glibc
// reserves for its threads, which sigaddset refuses) ends WebKit in a RELEASE_ASSERT, and the handler of the sample signal is the
// one of the library, so both are refused. Returns the signal, or 0 for a refused value.
static int webKitSuspendSignal(void) {
    const char *value = getenv("JSC_SIGNAL_FOR_GC");
    if (value == NULL) return SIGUSR1;
    if (*value < '0' || *value > '9') return 0;
    char *end;
    errno = 0;
    long number = strtol(value, &end, 10);
    if (errno || *end != 0 || number < 1 || number > SIGRTMAX) return 0;
    sigset_t set;
    sigemptyset(&set);
    if (number == SIGKILL || number == SIGSTOP || number == SP_STALL_SAMPLE_SIGNAL || sigaddset(&set, (int)number)) return 0;
    return (int)number;
}

// The main thread of a Linux process is the thread whose identifier is the process identifier. Linux has no SIGEMT, so the
// synchronous faults are the other seven of the list of docs/spec/hosts.md#main-thread-of-the-wails-host. The sample signal of a
// stall stays unblocked, so a sample of the threads reads the stack of the main thread; its handler is the C handler of the library,
// which is installed before, so no Go code runs on the main thread for it (docs/spec/hosts.md#linux-thread-sample). The suspend
// signal of JavaScriptCore stays unblocked, because the main thread takes the lock of the virtual machines of WebKit and a
// collection waits without a limit until each such thread runs the handler of that signal.
int sp_block_async_signals(void) {
    if (gettid() != getpid()) return -1;
    int suspend = webKitSuspendSignal();
    if (suspend == 0) return -2;
    int installed = sp_stall_sample_install();
    if (installed) return installed;
    sigset_t set;
    sigfillset(&set);
    const int faults[] = {SIGILL, SIGTRAP, SIGABRT, SIGFPE, SIGBUS, SIGSEGV, SIGSYS};
    for (size_t i = 0; i < sizeof faults / sizeof faults[0]; i++) sigdelset(&set, faults[i]);
    sigdelset(&set, SP_STALL_SAMPLE_SIGNAL);
    sigdelset(&set, suspend);
    return pthread_sigmask(SIG_BLOCK, &set, NULL);
}

static const int kTerminationSignals[] = {SIGTERM, SIGINT, SIGHUP};
#define TERMINATION_SIGNAL_COUNT (sizeof kTerminationSignals / sizeof kTerminationSignals[0])
static struct sigaction earlierTermination[TERMINATION_SIGNAL_COUNT];
static volatile sig_atomic_t terminationSenders[TERMINATION_SIGNAL_COUNT];

// Runs inside the signal, so it only stores a number and calls the earlier handler.
static void recordTermination(int signal, siginfo_t *info, void *context) {
    for (size_t index = 0; index < TERMINATION_SIGNAL_COUNT; index++) {
        if (kTerminationSignals[index] != signal) continue;
        terminationSenders[index] = info ? info->si_pid : 0;
        struct sigaction earlier = earlierTermination[index];
        if (earlier.sa_flags & SA_SIGINFO) {
            if (earlier.sa_sigaction != NULL) earlier.sa_sigaction(signal, info, context);
        } else if (earlier.sa_handler == SIG_DFL) {
            // The earlier action ends the process: it is restored and the signal raised again, so the default action runs.
            sigaction(signal, &earlier, NULL);
            raise(signal);
        } else if (earlier.sa_handler != SIG_IGN && earlier.sa_handler != NULL) {
            earlier.sa_handler(signal);
        }
        return;
    }
}

int sp_termination_signals_record(void) {
    for (size_t index = 0; index < TERMINATION_SIGNAL_COUNT; index++) {
        struct sigaction action = {0};
        action.sa_sigaction = recordTermination;
        action.sa_flags = SA_SIGINFO | SA_ONSTACK | SA_RESTART;
        sigemptyset(&action.sa_mask);
        if (sigaction(kTerminationSignals[index], &action, &earlierTermination[index])) return errno;
    }
    return 0;
}

int sp_termination_signal_sender(int signal) {
    for (size_t index = 0; index < TERMINATION_SIGNAL_COUNT; index++) {
        if (kTerminationSignals[index] == signal) return terminationSenders[index];
    }
    return 0;
}
