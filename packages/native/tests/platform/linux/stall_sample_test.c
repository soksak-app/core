// The sample of the threads of a stalled process on Linux (stall_sample.h): sp_stall_sample writes, for one second, which the call
// lasts, the stack of every thread that answers the sample signal and the kernel state of every thread into a file. The main thread
// blocks the asynchronous signals as a host does (sp_block_async_signals) and still answers, a thread that blocks every signal is
// reported with its kernel state, a thread that runs is sampled while it runs, the thread that samples is not sampled, and a sample
// while another sample runs fails.
#define _GNU_SOURCE
#include <fcntl.h>
#include <pthread.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <time.h>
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
// The time from the call of the sample to its return.
static unsigned long long sampleMs;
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
    struct timespec began, ended;
    clock_gettime(CLOCK_MONOTONIC, &began);
    sampled = sp_stall_sample(samplePath, &sampleError);
    clock_gettime(CLOCK_MONOTONIC, &ended);
    sampleMs = (unsigned long long)((ended.tv_sec - began.tv_sec) * 1000000000ll + (ended.tv_nsec - began.tv_nsec)) / 1000000ull;
    atomic_store(&spinning, false);
    if (write(readerPipe[1], "x", 1) != 1 || write(blockedPipe[1], "x", 1) != 1 || write(mainPipe[1], "x", 1) != 1) abort();
    return NULL;
}

// The sample whose file is a FIFO. sp_stall_sample takes the sample of the process before it opens the file, and the open of a FIFO
// for writing waits until a reader opens it, so the sample runs once the open of the FIFO for reading returns.
static char fifoPath[256];
static char *fifoError;
static bool fifoSampled;

static void *fifoSampler(void *unused) {
    (void)unused;
    fifoSampled = sp_stall_sample(fifoPath, &fifoError);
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
    unsigned long long sampleLength = 0;
    int rounds = 0;
    check(sscanf(text + strlen(head), "%llu ms: %d rounds", &sampleLength, &rounds) == 2 && sampleLength >= 1000 && rounds == 100,
        "the sample lasts one second and has 100 rounds");
    if (sampleLength < 1000 || rounds != 100) fprintf(stderr, "a sample of %llu ms with %d rounds\n", sampleLength, rounds);
    check(sampleMs >= 1000, "the call of the sample returns one second or more after it starts");
    if (sampleMs < 1000) fprintf(stderr, "the call returned after %llu ms\n", sampleMs);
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

    // The handler of the sample signal and the request that it answers are one state of the process, so one sample runs at a time.
    const char *folder = getenv("TMPDIR") ? getenv("TMPDIR") : "/tmp";
    char overlapPath[256];
    snprintf(fifoPath, sizeof fifoPath, "%s/stall-sample-test-%d.fifo", folder, getpid());
    snprintf(overlapPath, sizeof overlapPath, "%s/stall-sample-test-%d-overlap.txt", folder, getpid());
    if (mkfifo(fifoPath, 0600)) return 4;
    pthread_t fifoThread;
    if (pthread_create(&fifoThread, NULL, fifoSampler, NULL)) return 3;
    int fifo = open(fifoPath, O_RDONLY | O_CLOEXEC);
    if (fifo < 0) return 4;
    char *overlap = NULL;
    bool refused = !sp_stall_sample(overlapPath, &overlap) && overlap != NULL &&
                   strcmp(overlap, "thread sample: another sample of the threads runs") == 0 && access(overlapPath, F_OK) != 0;
    check(refused, "a sample while another sample runs fails, states the running sample and writes no file");
    if (!refused && overlap != NULL) fprintf(stderr, "%s\n", overlap);
    free(overlap);
    char drained[4096];
    ssize_t length;
    while ((length = read(fifo, drained, sizeof drained)) > 0) {
    }
    check(length == 0, "the file of the running sample is read to its end");
    close(fifo);
    pthread_join(fifoThread, NULL);
    check(fifoSampled && fifoError == NULL, "the running sample ends with its file");
    free(fifoError);
    unlink(fifoPath);
    unlink(overlapPath);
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
