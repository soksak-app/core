// A host API function that the Linux implementation does not implement ends the process and names its operation, so a binding
// that calls it is stopped at that call. The test calls the Dock menu, an interface of macOS that Linux has no counterpart for, so
// the operation stays unimplemented while the other operations gain their Linux implementations.
#include "host_api.h"
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

int main(void) {
    int output[2];
    if (pipe(output) != 0) { perror("pipe"); return 2; }
    fflush(NULL);
    pid_t child = fork();
    if (child < 0) { perror("fork"); return 2; }
    if (child == 0) {
        close(output[0]);
        if (dup2(output[1], STDERR_FILENO) < 0) _exit(2);
        close(output[1]);
        installDockMenu();
        _exit(3);
    }
    close(output[1]);
    int status = 0;
    if (waitpid(child, &status, 0) != child) { perror("waitpid"); return 2; }
    char message[1024];
    ssize_t count = read(output[0], message, sizeof(message) - 1);
    if (count < 0) { perror("read"); return 2; }
    message[count] = '\0';
    close(output[0]);
    if (!WIFSIGNALED(status) || WTERMSIG(status) != SIGABRT
        || strcmp(message, "installDockMenu is not implemented on linux\n") != 0) {
        fprintf(stderr, "FAIL: an operation that Linux does not implement ends the process and names it: status %d, stderr %s\n",
                status, message);
        return 1;
    }
    puts("PASS: an operation that Linux does not implement ends the process and names it");
    return 0;
}
