#include <stdio.h>
#include <stdlib.h>

#include "main_thread_linux.h"

static sp_main_thread_function installedWorker;
static sp_main_thread_function installedMain;

void hostInstallMainThread(sp_main_thread_function worker, sp_main_thread_function main) {
    installedWorker = worker;
    installedMain = main;
}

// A call before the installation is a programming error of the binding: the process ends with the name of the missing function
// instead of running the task on the calling thread.
static void hostAbortMissing(const char *name) {
    fprintf(stderr, "main-thread function %s is not installed: the framework adapter installs it through installMainThread "
                    "before the start of the library, and a test installs a test function before its first call\n", name);
    abort();
}

void hostRunOnWorker(sp_main_thread_task task, void *context) {
    if (installedWorker == NULL) hostAbortMissing("hostRunOnWorker");
    installedWorker(task, context);
}

void hostRunOnMain(sp_main_thread_task task, void *context) {
    if (installedMain == NULL) hostAbortMissing("hostRunOnMain");
    installedMain(task, context);
}

void hostMainThreadInstalled(bool *worker, bool *main) {
    *worker = installedWorker != NULL;
    *main = installedMain != NULL;
}
