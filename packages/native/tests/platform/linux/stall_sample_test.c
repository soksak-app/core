// The sample of the threads of a stalled process on Linux (stall_sample.h): sp_stall_sample writes, for one second, the stack of
// every thread that answers the sample signal and the kernel state of every thread into a file. The main thread blocks the
// asynchronous signals as a host does (sp_block_async_signals) and still answers, a thread that blocks every signal is reported
// with its kernel state, a thread that runs is sampled while it runs, and the thread that samples is not sampled.
#define _GNU_SOURCE
#include <pthread.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <unistd.h>
#include "signals.h"
#include "stall_sample.h"

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// Each waiting thread reads one byte of its pipe; the end of the sample writes the bytes.
static int mainPipe[2], readerPipe[2], blockedPipe[2];
static atomic_bool spinning = true;
static char samplePath[256];
static char *sampleError;
static bool sampled;
static pid_t samplerThread, spinnerThread, readerThread, blockedThread;

// The frames that the sample names. noipa keeps each one a frame of its own, and the barrier after the read keeps the call from
// being a tail call.
__attribute__((noinline, noipa)) static void sampledMainWaits(void) {
    char byte;
    if (read(mainPipe[0], &byte, 1) != 1) abort();
    __asm__ volatile("" ::: "memory");
}

__attribute__((noinline, noipa)) static void sampledReaderWaits(void) {
    char byte;
    if (read(readerPipe[0], &byte, 1) != 1) abort();
    __asm__ volatile("" ::: "memory");
}

__attribute__((noinline, noipa)) static void sampledSpinnerRuns(void) {
    while (atomic_load_explicit(&spinning, memory_order_relaxed)) {
    }
    __asm__ volatile("" ::: "memory");
}

static void *reader(void *unused) {
    (void)unused;
    readerThread = gettid();
    sampledReaderWaits();
    return NULL;
}

static void *spinner(void *unused) {
    (void)unused;
    spinnerThread = gettid();
    sampledSpinnerRuns();
    return NULL;
}

static void *blocked(void *unused) {
    (void)unused;
    sigset_t all;
    sigfillset(&all);
    pthread_sigmask(SIG_BLOCK, &all, NULL);
    blockedThread = gettid();
    char byte;
    if (read(blockedPipe[0], &byte, 1) != 1) abort();
    return NULL;
}

static void *sampler(void *unused) {
    (void)unused;
    samplerThread = gettid();
    // The threads of the check have started and wait or run before the sample starts.
    usleep(100000);
    sampled = sp_stall_sample(samplePath, &sampleError);
    atomic_store(&spinning, false);
    if (write(readerPipe[1], "x", 1) != 1 || write(blockedPipe[1], "x", 1) != 1 || write(mainPipe[1], "x", 1) != 1) abort();
    return NULL;
}

// The section of the thread tid: from its line "Thread <tid> " to the next empty line.
static char *section(const char *text, pid_t tid) {
    char head[64];
    snprintf(head, sizeof head, "\nThread %d ", tid);
    const char *start = strstr(text, head);
    if (start == NULL) return strdup("");
    start++;
    const char *end = strstr(start, "\n\n");
    return strndup(start, end ? (size_t)(end - start) : strlen(start));
}

static char *readAll(const char *path) {
    FILE *file = fopen(path, "r");
    if (file == NULL) return strdup("");
    static char buffer[1 << 20];
    size_t length = fread(buffer, 1, sizeof buffer - 1, file);
    fclose(file);
    buffer[length] = 0;
    return strdup(buffer);
}

int main(void) {
    if (pipe(mainPipe) || pipe(readerPipe) || pipe(blockedPipe)) return 2;
    snprintf(samplePath, sizeof samplePath, "%s/stall-sample-test-%d.txt", getenv("TMPDIR") ? getenv("TMPDIR") : "/tmp", getpid());
    check(sp_block_async_signals() == 0, "the main thread blocks the asynchronous signals as a host does");
    sigset_t mask;
    pthread_sigmask(SIG_BLOCK, NULL, &mask);
    check(!sigismember(&mask, SP_STALL_SAMPLE_SIGNAL) && sigismember(&mask, SIGTERM),
        "the main thread keeps the sample signal unblocked and blocks the other asynchronous signals");
    pthread_t threads[4];
    if (pthread_create(&threads[0], NULL, reader, NULL) || pthread_create(&threads[1], NULL, spinner, NULL) ||
        pthread_create(&threads[2], NULL, blocked, NULL) || pthread_create(&threads[3], NULL, sampler, NULL)) {
        return 3;
    }
    sampledMainWaits();
    for (int index = 0; index < 4; index++) pthread_join(threads[index], NULL);

    check(sampled && sampleError == NULL, "the sample of the threads succeeds");
    if (sampleError) fprintf(stderr, "sample error: %s\n", sampleError);
    char *text = readAll(samplePath);
    char head[96];
    snprintf(head, sizeof head, "Sample of process %d for ", getpid());
    check(strncmp(text, head, strlen(head)) == 0, "the file starts with the process and the length of the sample");
    snprintf(head, sizeof head, "The sampling thread %d is not sampled.", samplerThread);
    check(strstr(text, head) != NULL, "the file names the sampling thread, which it does not sample");
    char *own = section(text, samplerThread);
    check(own[0] == 0, "the sampling thread has no section");
    char *main = section(text, getpid());
    check(strstr(main, "sampledMainWaits") != NULL && strstr(main, "\n  Stack in ") != NULL,
        "the main thread, which blocks the asynchronous signals, answers with a stack that names its waiting function");
    if (strstr(main, "sampledMainWaits") == NULL) fprintf(stderr, "%s\n", main);
    char readCall[32];
    snprintf(readCall, sizeof readCall, "system call %d,", SYS_read);
    check(strstr(main, readCall) != NULL, "the kernel state of the main thread names its read system call");
    char *waiting = section(text, readerThread);
    check(strstr(waiting, "sampledReaderWaits") != NULL, "a thread that waits in a read answers with its stack");
    char *running = section(text, spinnerThread);
    check(strstr(running, "sampledSpinnerRuns") != NULL && strstr(running, "R ") != NULL,
        "a thread that runs is sampled in its running function and counted as running");
    if (strstr(running, "sampledSpinnerRuns") == NULL) fprintf(stderr, "%s\n", running);
    char *refusing = section(text, blockedThread);
    check(strstr(refusing, "blocks the sample signal") != NULL && strstr(refusing, "Kernel: ") != NULL &&
              strstr(refusing, "Stack in ") == NULL,
        "a thread that blocks the sample signal is reported with its kernel state and without a stack");
    if (strstr(refusing, "blocks the sample signal") == NULL) fprintf(stderr, "%s\n", refusing);

    char *refusal = NULL;
    check(!sp_stall_sample("/proc/stall-sample-test/missing.txt", &refusal) && refusal != NULL &&
              strstr(refusal, "/proc/stall-sample-test/missing.txt") != NULL,
        "a file that cannot be written fails the sample with an error that names the file");
    free(refusal);
    free(text);
    free(own);
    free(main);
    free(waiting);
    free(running);
    free(refusing);
    free(sampleError);
    unlink(samplePath);
    return failures ? 1 : 0;
}
