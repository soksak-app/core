// A fatal signal writes one `<time> error native fatal: <signal name>` record to the standard error before the process ends by that
// signal (docs/spec/diagnostics.md). Each case runs in a child process whose standard error is a file and whose core file limit is
// 0, so the end of the child leaves no core file; the wait status of the child names the signal that ended it.
#include "application_log.h"
#include <fcntl.h>
#include <glib.h>
#include <regex.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>

static void earlierHandler(int signalNumber) {
    (void)signalNumber;
    // The earlier handler runs after the fatal line; its own line shows that the fatal handler called it.
    static const char line[] = "earlier handler\n";
    ssize_t written = write(STDERR_FILENO, line, sizeof line - 1);
    (void)written;
}

typedef void (*crash_function)(void);

static void crashByAbort(void) { abort(); }

// A write through a null address faults with SIGSEGV; the volatile pointer keeps the compiler from removing the store.
static void crashBySegmentationFault(void) {
    volatile int *address = NULL;
    *address = 1;
}

static void crashAfterAnEarlierHandler(void) { abort(); }

// Runs crash in a child process with its standard error in a file; returns the written text, which the caller frees, and stores
// the wait status of the child in status. earlier installs a handler of SIGABRT before the fatal handlers.
static char *run(crash_function crash, int earlier, int *status) {
    char *path = NULL;
    GError *error = NULL;
    int file = g_file_open_tmp("soksak-application-log-fatal-XXXXXX", &path, &error);
    if (file < 0) { fprintf(stderr, "open the standard error file: %s\n", error->message); exit(1); }
    fflush(NULL);
    pid_t child = fork();
    if (child < 0) { perror("fork"); exit(1); }
    if (child == 0) {
        struct rlimit noCore = {0, 0};
        if (setrlimit(RLIMIT_CORE, &noCore) != 0) _exit(2);
        if (dup2(file, STDERR_FILENO) < 0) _exit(3);
        if (earlier) {
            struct sigaction action;
            memset(&action, 0, sizeof action);
            action.sa_handler = earlierHandler;
            sigemptyset(&action.sa_mask);
            if (sigaction(SIGABRT, &action, NULL) != 0) _exit(4);
        }
        sp_log_install_fatal_handlers();
        crash();
        _exit(5);
    }
    if (waitpid(child, status, 0) < 0) { perror("waitpid"); exit(1); }
    off_t size = lseek(file, 0, SEEK_END);
    if (size < 0 || lseek(file, 0, SEEK_SET) < 0) { perror("lseek"); exit(1); }
    char *text = calloc((size_t)size + 1, 1);
    if (!text) { perror("calloc"); exit(1); }
    for (off_t at = 0; at < size;) {
        ssize_t got = read(file, text + at, (size_t)(size - at));
        if (got <= 0) { perror("read"); exit(1); }
        at += got;
    }
    close(file);
    if (unlink(path) != 0) { perror("unlink"); exit(1); }
    g_free(path);
    return text;
}

// Whether text is exactly the lines of expected, the first of which follows a time `YYYY-MM-DDTHH:MM:SS.mmmZ `.
static int matches(const char *text, const char *expected) {
    regex_t shape;
    if (regcomp(&shape, "^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}\\.[0-9]{3}Z ", REG_EXTENDED) != 0) exit(1);
    int timed = regexec(&shape, text, 0, NULL, 0) == 0;
    regfree(&shape);
    return timed && strcmp(text + 25, expected) == 0;
}

static int check(const char *name, int passed, const char *written, int status) {
    fprintf(passed ? stdout : stderr, "%s: %s (written \"%s\", wait status %#x)\n", passed ? "PASS" : "FAIL", name, written, status);
    return passed;
}

int main(void) {
    int status = 0;
    char *written = run(crashByAbort, 0, &status);
    int ok = check("an abort writes one fatal line and ends by the signal without a core file",
        matches(written, "error native fatal: SIGABRT\n") && WIFSIGNALED(status) && WTERMSIG(status) == SIGABRT && !WCOREDUMP(status),
        written, status);
    free(written);
    written = run(crashBySegmentationFault, 0, &status);
    ok = check("a segmentation fault writes one fatal line and ends by the signal without a core file",
        matches(written, "error native fatal: SIGSEGV\n") && WIFSIGNALED(status) && WTERMSIG(status) == SIGSEGV && !WCOREDUMP(status),
        written, status) && ok;
    free(written);
    written = run(crashAfterAnEarlierHandler, 1, &status);
    ok = check("a fatal signal calls the handler that was installed before after the fatal line",
        matches(written, "error native fatal: SIGABRT\nearlier handler\n") && WIFSIGNALED(status) && WTERMSIG(status) == SIGABRT,
        written, status) && ok;
    free(written);
    return ok ? 0 : 1;
}
