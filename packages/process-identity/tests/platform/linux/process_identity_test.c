#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>
#include "soksak_process_identity.h"

// The variable that marks the run of this executable that the main run starts with a one-byte argument area.
#define CHILD_VARIABLE "SOKSAK_PROCESS_IDENTITY_TEST_CHILD"

static int failures;

static void check(int condition, const char *message, const char *detail) {
    fprintf(condition ? stdout : stderr, "%s: %s%s%s\n", condition ? "PASS" : "FAIL", message, detail ? ": " : "", detail ? detail : "");
    if (!condition) failures++;
}

// The fault point SOKSAK_FAULT_PROCESS_IDENTITY of the diagnostics build replaces the result of one step after the real step ran;
// each case sets it for a failure that the real process does not produce on demand.
static void setFault(const char *fault) {
    if (fault) setenv("SOKSAK_FAULT_PROCESS_IDENTITY", fault, 1);
    else unsetenv("SOKSAK_FAULT_PROCESS_IDENTITY");
}

// Reads /proc/self/cmdline into buffer and returns its length in bytes, or -1.
static ssize_t readCommandLine(char *buffer, size_t capacity) {
    int fd = open("/proc/self/cmdline", O_RDONLY | O_CLOEXEC);
    if (fd < 0) return -1;
    size_t total = 0;
    for (;;) {
        ssize_t count = read(fd, buffer + total, capacity - total);
        if (count < 0 && errno == EINTR) continue;
        if (count <= 0) break;
        total += (size_t)count;
        if (total == capacity) break;
    }
    close(fd);
    return (ssize_t)total;
}

// Whether /proc/self/cmdline holds exactly name and its terminating NUL.
static int commandLineIs(const char *name) {
    char buffer[8192];
    ssize_t length = readCommandLine(buffer, sizeof(buffer));
    size_t expected = strlen(name) + 1;
    return length == (ssize_t)expected && memcmp(buffer, name, expected) == 0;
}

// The run with a one-byte argument area: the display name does not fit the argument strings, so the title also takes the area of
// the environment strings, which the call moves first.
static int child(void) {
    char error[512] = {0};
    const char *name = "soksak://sidecar/agentprobe";
    check(soksak_process_set_display_name(name, error, sizeof(error)) == 0, "a display name longer than the argument strings is set", error);
    check(commandLineIs(name), "the process title holds the display name that extends into the environment area", NULL);
    const char *kept = getenv("SOKSAK_PROCESS_IDENTITY_TEST_KEPT");
    check(kept != NULL && strcmp(kept, "kept") == 0, "the environment keeps its values after the title takes their area", kept);
    check(strcmp(program_invocation_name, "t") == 0, "the program name keeps its value after the title replaces it", program_invocation_name);
    return failures ? 1 : 0;
}

int main(int argc, char **argv) {
    (void)argc;
    if (getenv(CHILD_VARIABLE) != NULL) return child();
    char error[512] = {0};

    // A fault that follows the failing step is never reached, so an error that names the failing step shows that the later steps
    // did not run.
    setFault("stat:5,readback:string:soksak://sidecar/other");
    check(soksak_process_set_display_name("soksak://sidecar/Probe", error, sizeof(error)) == EINVAL &&
        strstr(error, "invalid process display name") != NULL,
        "an invalid display name fails before the process title is read", error);
    check(soksak_process_set_display_name("soksak://sidecar/probe", error, sizeof(error)) == 5 &&
        strstr(error, "process stat read failed with status 5") != NULL,
        "a failed read of the process stat is returned with its operation and status, before the title is written", error);
    check(strcmp(argv[0], "soksak://sidecar/probe") != 0, "a failed read of the process stat leaves the arguments unchanged", argv[0]);
    setFault("readback:string:soksak://sidecar/other");
    check(soksak_process_set_display_name("soksak://sidecar/probe", error, sizeof(error)) == EIO &&
        strstr(error, "process title readback found \"soksak://sidecar/other\", expected \"soksak://sidecar/probe\"") != NULL,
        "a mismatched process title readback fails and names the value it found", error);
    setFault(NULL);

    // The name is longer than the argument and environment strings of this process together.
    size_t longLength = 4u << 20;
    char *longName = malloc(longLength + 1);
    if (longName == NULL) return 1;
    memcpy(longName, "soksak://sidecar/", 17);
    memset(longName + 17, 'a', longLength - 17);
    longName[longLength] = '\0';
    check(soksak_process_set_display_name(longName, error, sizeof(error)) == ENOSPC &&
        strstr(error, "hold no display name of 4194304 bytes and its NUL") != NULL,
        "a display name larger than the argument and environment strings fails with the sizes", error);
    free(longName);

    memset(error, 0, sizeof(error));
    check(soksak_process_set_display_name("soksak://sidecar/probe", error, sizeof(error)) == 0,
        "the process accepts the production display name", error);
    check(commandLineIs("soksak://sidecar/probe"), "/proc/self/cmdline holds the exact display name that the call set", NULL);
    check(soksak_process_set_display_name("soksak://sidecar/second", error, sizeof(error)) == 0 && commandLineIs("soksak://sidecar/second"),
        "a second call replaces the display name with its own", error);
    char executable[4096];
    ssize_t length = readlink("/proc/self/exe", executable, sizeof(executable) - 1);
    if (length > 0) executable[length] = '\0';
    check(length > 0 && strstr(executable, "process_identity_test") != NULL, "the process keeps its executable path", length > 0 ? executable : NULL);
    check(soksak_process_set_display_name("soksak://sidecar/Bad", error, sizeof(error)) != 0 &&
        strstr(error, "invalid process display name") != NULL,
        "the public API rejects an invalid display name with an explicit error", error);

    // The child runs with the one-byte argument "t", so its title extends into the area of its environment strings.
    pid_t pid = fork();
    if (pid == 0) {
        char *childArgv[] = {"t", NULL};
        char *childEnv[] = {CHILD_VARIABLE "=1", "SOKSAK_PROCESS_IDENTITY_TEST_KEPT=kept", NULL};
        execve("/proc/self/exe", childArgv, childEnv);
        _exit(127);
    }
    int status = 0;
    check(pid > 0 && waitpid(pid, &status, 0) == pid && WIFEXITED(status) && WEXITSTATUS(status) == 0,
        "the run with a one-byte argument area passes", NULL);
    return failures ? 1 : 0;
}
