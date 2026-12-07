// A fatal signal and an uncaught exception write one `<time> error native fatal: …` record to the standard error before the process
// ends (docs/spec/diagnostics.md). Each case runs in a child process whose standard error is a file.
#import <Foundation/Foundation.h>
#include <dlfcn.h>
#include <fcntl.h>
#include <mach-o/getsect.h>
#include <mach-o/loader.h>
#include <string.h>
#include <signal.h>
#include <sys/wait.h>
#include <unistd.h>
#import "application_log.h"
#import "support/temporary_folder.h"

typedef void (^Crash)(void);

/// Runs crash in a child process with its standard error in a file; returns the written text and the terminating signal.
static NSString *run(Crash crash, int *signalNumber) {
    NSString *path = [temporaryFolder(@"soksak-application-log-fatal-") stringByAppendingPathComponent:@"stderr"];
    int file = open(path.fileSystemRepresentation, O_WRONLY | O_CREAT | O_EXCL, 0600);
    if (file < 0) { perror("open"); exit(1); }
    fflush(NULL);
    pid_t child = fork();
    if (child < 0) { perror("fork"); exit(1); }
    if (child == 0) {
        if (dup2(file, STDERR_FILENO) < 0) _exit(2);
        sp_log_install_fatal_handlers();
        crash();
        _exit(3);
    }
    int status = 0;
    if (waitpid(child, &status, 0) < 0) { perror("waitpid"); exit(1); }
    *signalNumber = WIFSIGNALED(status) ? WTERMSIG(status) : 0;
    close(file);
    return [NSString stringWithContentsOfFile:path encoding:NSUTF8StringEncoding error:nil];
}

/// The record of a line without its time: `<ISO-8601 time with milliseconds> <rest>`; nil when line has another shape.
static NSString *withoutTime(NSString *line) {
    NSRegularExpression *shape = [NSRegularExpression regularExpressionWithPattern:
        @"^\\d{4}-\\d{2}-\\d{2}T\\d{2}:\\d{2}:\\d{2}\\.\\d{3}Z (.*)$" options:0 error:nil];
    NSTextCheckingResult *match = [shape firstMatchInString:line options:0 range:NSMakeRange(0, line.length)];
    return match ? [line substringWithRange:[match rangeAtIndex:1]] : nil;
}

/// The section `__DATA,__crash_info` of the image that holds the native library, which the crash reporter of the system reads.
static const uint64_t *crashInfo;

/// Runs inside the abort of the child: writes `annotation: <message>` of the section, as the crash report would carry it.
static void writeAnnotation(int signalNumber) {
    (void)signalNumber;
    const char *message = crashInfo ? (const char *)(uintptr_t)crashInfo[1] : NULL;
    static const char prefix[] = "annotation: ";
    ssize_t written = write(STDERR_FILENO, prefix, sizeof prefix - 1);
    if (message) written = write(STDERR_FILENO, message, strlen(message));
    written = write(STDERR_FILENO, "\n", 1);
    (void)written;
}

/// Runs crash in a child that, at its abort, writes the message of the crash annotations of the image of the native library.
static NSString *annotationOf(Crash crash, int *signalNumber) {
    return run(^{
        Dl_info image;
        unsigned long size = 0;
        if (dladdr((const void *)sp_log_fatal_exception, &image) != 0) {
            crashInfo = (const uint64_t *)getsectiondata((const struct mach_header_64 *)image.dli_fbase, "__DATA", "__crash_info", &size);
        }
        if (size < 2 * sizeof(uint64_t)) crashInfo = NULL;
        // The fatal handler of the library calls the handler that was installed before it.
        signal(SIGABRT, writeAnnotation);
        sp_log_install_fatal_handlers();
        crash();
    }, signalNumber);
}

/// The message that annotationOf wrote; nil when no line names it.
static NSString *annotationLine(NSString *written) {
    for (NSString *line in [written componentsSeparatedByString:@"\n"]) {
        if ([line hasPrefix:@"annotation: "]) return [line substringFromIndex:12];
    }
    return nil;
}

static BOOL check(const char *name, BOOL passed, NSString *written, int signalNumber) {
    fprintf(passed ? stdout : stderr, "%s: %s (written %s, signal %d)\n", passed ? "PASS" : "FAIL", name,
        written.UTF8String ?: "nothing", signalNumber);
    return passed;
}

int main(void) { @autoreleasepool {
    int signalNumber = 0;
    NSString *written = run(^{ abort(); }, &signalNumber);
    BOOL ok = check("an abort writes one fatal line and ends by the signal",
        [withoutTime([written stringByTrimmingCharactersInSet:NSCharacterSet.newlineCharacterSet]) isEqualToString:@"error native fatal: SIGABRT"] && [written componentsSeparatedByString:@"\n"].count == 2 && signalNumber == SIGABRT, written, signalNumber);
    written = run(^{ raise(SIGSEGV); }, &signalNumber);
    ok = check("a segmentation fault writes one fatal line and ends by the signal",
        [withoutTime([written stringByTrimmingCharactersInSet:NSCharacterSet.newlineCharacterSet]) isEqualToString:@"error native fatal: SIGSEGV"] && [written componentsSeparatedByString:@"\n"].count == 2 && signalNumber == SIGSEGV, written, signalNumber) && ok;
    written = run(^{ @throw [NSException exceptionWithName:@"TestException" reason:@"boom" userInfo:nil]; }, &signalNumber);
    // The system writes its own report of the exception to the same standard error; the check counts the fatal lines.
    NSMutableArray *fatal = [NSMutableArray array];
    for (NSString *line in [written componentsSeparatedByString:@"\n"]) {
        NSString *record = withoutTime(line);
        if ([record hasPrefix:@"error native fatal:"]) [fatal addObject:record];
    }
    ok = check("an uncaught exception writes one fatal line",
        [fatal isEqualToArray:@[@"error native fatal: uncaught exception TestException: boom"]], written, signalNumber) && ok;
    // The Rust host catches an exception where its thread starts and hands it on, because Rust ends the thread with an abort
    // that names no exception.
    written = run(^{
        @try {
            @throw [NSException exceptionWithName:@"CaughtException" reason:@"line one\nline two" userInfo:nil];
        } @catch (NSException *exception) {
            sp_log_fatal_exception(exception);
        }
    }, &signalNumber);
    ok = check("an exception handed to the fatal end writes one fatal line and ends by the abort",
        [withoutTime([written stringByTrimmingCharactersInSet:NSCharacterSet.newlineCharacterSet]) isEqualToString:@"error native fatal: uncaught exception CaughtException: line one\\nline two"] && [written componentsSeparatedByString:@"\n"].count == 2 && signalNumber == SIGABRT, written, signalNumber) && ok;
    written = run(^{ sp_log_fatal_exception(NULL); }, &signalNumber);
    ok = check("a nil exception handed to the fatal end writes one fatal line and ends by the abort",
        [withoutTime([written stringByTrimmingCharactersInSet:NSCharacterSet.newlineCharacterSet]) isEqualToString:@"error native fatal: uncaught exception nil: nil"] && [written componentsSeparatedByString:@"\n"].count == 2 && signalNumber == SIGABRT, written, signalNumber) && ok;
    // The crash report of the system carries the message of the section __DATA,__crash_info of each image as its Application
    // Specific Information, so the report itself names the exception.
    written = annotationOf(^{
        @try {
            @throw [NSException exceptionWithName:@"CaughtException" reason:@"line one\nline two" userInfo:nil];
        } @catch (NSException *exception) {
            sp_log_fatal_exception(exception);
        }
    }, &signalNumber);
    ok = check("an exception handed to the fatal end is the crash annotation of the image of the library",
        [annotationLine(written) isEqualToString:@"uncaught exception CaughtException: line one\\nline two"] && signalNumber == SIGABRT, written, signalNumber) && ok;
    written = annotationOf(^{ @throw [NSException exceptionWithName:@"TestException" reason:@"boom" userInfo:nil]; }, &signalNumber);
    ok = check("an uncaught exception is the crash annotation of the image of the library",
        [annotationLine(written) isEqualToString:@"uncaught exception TestException: boom"] && signalNumber == SIGABRT, written, signalNumber) && ok;
    return ok ? 0 : 1;
}}
