// The wait for the end of a process on Linux (process_exit.h): a process that exits, a process that has already exited and a wait
// that sp_process_exit_end ends are told apart, and the host API answers through the diagnostic callback process_exit_answered. A
// child that the check has not reaped yet has ended for the wait, as a process that another process reaps.
#define _GNU_SOURCE
#include <signal.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>
#include "host_api_process_exit.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "process_exit.h"
#include "support/event_wait.h"
#include "support/records.h"

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_DIAGNOSTIC_CALLBACKS(UNUSED)

extern char **environ;

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static void directly(sp_main_thread_task task, void *context) { task(context); }

typedef struct {
    int calls;
    bool mainThread;
    bool exited;
} exitAnswer;

static void answered(void *context, bool exited) {
    exitAnswer *answer = context;
    answer->calls++;
    answer->mainThread = gettid() == getpid();
    answer->exited = exited;
}

static bool answeredOnce(void *context) { return ((exitAnswer *)context)->calls != 0; }

static pid_t spawnSleep(const char *seconds) {
    pid_t pid = 0;
    char *argv[] = {"/bin/sleep", (char *)seconds, NULL};
    int error = posix_spawn(&pid, "/bin/sleep", NULL, NULL, argv, environ);
    if (error != 0) {
        fprintf(stderr, "FAIL: /bin/sleep %s starts: %s\n", seconds, strerror(error));
        exit(1);
    }
    return pid;
}

// The answers of the host API: the context and the answer of the last callback.
static uintptr_t hostContext;
static int hostCalls;
static bool hostExited;
static void hostAnswered(uintptr_t context, bool exited) {
    hostContext = context;
    hostExited = exited;
    hostCalls++;
}

static bool hostAnsweredCount(void *count) { return hostCalls >= *(int *)count; }

int main(void) {
    check(testRecordsStoreEverything(), "the policy that stores every level of every class is accepted");
    hostInstallMainThread(directly, directly);
    sp_host_diagnostic_callbacks diagnostics = {
#define UNUSED_ENTRY(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_DIAGNOSTIC_CALLBACKS(UNUSED_ENTRY)
    };
    diagnostics.process_exit_answered = hostAnswered;
    check(sp_host_diagnostic_callbacks_install(&diagnostics) == NULL, "the diagnostic callback table installs");

    // The check reaps the child only after the answer, so the wait sees its end as a process of another parent sees it.
    pid_t ending = spawnSleep("0.3");
    exitAnswer ended = {0};
    sp_process_when_exited(ending, answered, &ended);
    eventWait("the end of the process", answeredOnce, &ended);
    check(ended.calls == 1 && ended.mainThread && ended.exited,
        "a process that ends is reported as exited once on the thread of the default main context");
    waitpid(ending, NULL, 0);

    exitAnswer gone = {0};
    sp_process_when_exited(ending, answered, &gone);
    check(gone.calls == 0, "the answer for a process that no longer exists comes in a later iteration of the main context");
    eventWait("the answer for a process that no longer exists", answeredOnce, &gone);
    check(gone.calls == 1 && gone.exited, "a process that no longer exists is reported as exited");

    pid_t running = spawnSleep("30");
    exitAnswer missed = {0};
    testRecordsClear();
    sp_process_when_exited(running, answered, &missed);
    check(missed.calls == 0, "a process that runs leaves its wait open");
    sp_process_exit_end(&missed);
    const test_record *registered = testRecordFind("native.observe.registered", "source", "process_exit");
    const test_record *endRecord = testRecordFind("native.process.exit_wait_ended", NULL, NULL);
    check(registered != NULL, "the wait registers its source through the entrance");
    check(endRecord != NULL && json_object_get_int_member(endRecord->object, "pid") == running,
        "the end of the wait is one event with the pid");
    check(missed.calls == 1 && !missed.exited, "an ended wait of a process that runs is reported as not exited at its end");
    sp_process_exit_end(&missed);
    check(missed.calls == 1, "the end of a wait that answered already gives nothing");
    kill(running, SIGTERM);
    // A wait that registers after the end of the earlier wait of the same process answers once that the process exited, and the
    // ended wait answers no more.
    exitAnswer after = {0};
    sp_process_when_exited(running, answered, &after);
    eventWait("the end of the signalled process", answeredOnce, &after);
    waitpid(running, NULL, 0);
    check(after.calls == 1 && after.exited && missed.calls == 1, "the wait of the ended process answers that it exited, once");

    // The host API answers the context of each wait with process_exit_answered on the worker.
    pid_t hostEnding = spawnSleep("0.2");
    whenExited(hostEnding, 41);
    int one = 1;
    eventWait("the answer of the host API", hostAnsweredCount, &one);
    check(hostCalls == 1 && hostContext == 41 && hostExited, "whenExited answers its context that the process exited");
    waitpid(hostEnding, NULL, 0);
    pid_t hostRunning = spawnSleep("30");
    whenExited(hostRunning, 43);
    endExitWait(43);
    check(hostCalls == 2 && hostContext == 43 && !hostExited, "endExitWait answers its context that the process did not exit");
    endExitWait(43);
    check(hostCalls == 2, "endExitWait of a wait that answered gives nothing");
    kill(hostRunning, SIGTERM);
    waitpid(hostRunning, NULL, 0);
    return failures ? 1 : 0;
}
