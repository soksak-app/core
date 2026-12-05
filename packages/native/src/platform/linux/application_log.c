#include "application_log.h"

#include <errno.h>
#include <json-glib/json-glib.h>
#include <signal.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include "event_ring.h"

// Stores the record as the event `native.record.<level>` with the fields `where` and `text` (docs/spec/logging.md#writers). json-glib
// escapes a quote, a control character and any text. The call does not wait: the ring refuses an event that does not fit and counts
// it.
static void storeRecord(uint8_t level, const char *name, const char *where, const char *text) {
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "where");
    json_builder_add_string_value(builder, where);
    json_builder_set_member_name(builder, "text");
    json_builder_add_string_value(builder, text);
    json_builder_end_object(builder);
    JsonNode *root = json_builder_get_root(builder);
    char *fields = json_to_string(root, FALSE);
    // events: forwarded
    sp_event(SP_CLASS_LIFECYCLE, level, name, fields);
    g_free(fields);
    json_node_unref(root);
    g_object_unref(builder);
}

void sp_log_error(const char *where, const char *text) { storeRecord(SP_EVENT_ERROR, "native.record.error", where, text); }

void sp_log_info(const char *where, const char *text) { storeRecord(SP_EVENT_INFO, "native.record.info", where, text); }

// Writes the UTC time of now as `YYYY-MM-DDTHH:MM:SS.mmmZ` (24 characters and no terminator) to out. It uses clock_gettime and
// integer arithmetic only, so a signal handler may call it.
static void formatTime(char *out) {
    struct timespec now;
    clock_gettime(CLOCK_REALTIME, &now);
    long long seconds = now.tv_sec;
    long long days = seconds / 86400;
    long long secondOfDay = seconds % 86400;
    // The civil date of a day count since 1970-01-01 (the algorithm of Howard Hinnant, valid for every day of this epoch).
    days += 719468;
    long long era = (days >= 0 ? days : days - 146096) / 146097;
    long long dayOfEra = days - era * 146097;
    long long yearOfEra = (dayOfEra - dayOfEra / 1460 + dayOfEra / 36524 - dayOfEra / 146096) / 365;
    long long year = yearOfEra + era * 400;
    long long dayOfYear = dayOfEra - (365 * yearOfEra + yearOfEra / 4 - yearOfEra / 100);
    long long monthPart = (5 * dayOfYear + 2) / 153;
    long long day = dayOfYear - (153 * monthPart + 2) / 5 + 1;
    long long month = monthPart < 10 ? monthPart + 3 : monthPart - 9;
    if (month <= 2) year += 1;
    long long millis = now.tv_nsec / 1000000;
    long long fields[7] = {year, month, day, secondOfDay / 3600, (secondOfDay % 3600) / 60, secondOfDay % 60, millis};
    static const int widths[7] = {4, 2, 2, 2, 2, 2, 3};
    static const char separators[7] = {'-', '-', 'T', ':', ':', '.', 'Z'};
    size_t at = 0;
    for (int index = 0; index < 7; index++) {
        long long value = fields[index];
        for (int digit = widths[index] - 1; digit >= 0; digit--) { out[at + digit] = (char)('0' + value % 10); value /= 10; }
        at += (size_t)widths[index];
        out[at++] = separators[index];
    }
}

static const int kFatalSignals[] = {SIGABRT, SIGBUS, SIGFPE, SIGILL, SIGSEGV, SIGTRAP};
static const char *const kFatalNames[] = {"SIGABRT", "SIGBUS", "SIGFPE", "SIGILL", "SIGSEGV", "SIGTRAP"};
#define FATAL_SIGNAL_COUNT (sizeof(kFatalSignals) / sizeof(kFatalSignals[0]))
static struct sigaction previousActions[FATAL_SIGNAL_COUNT];
static bool fatalHandlersInstalled = false;

// Runs inside a fatal signal, so it calls only write and the functions that a signal handler may call: it writes the record, calls
// the action that it replaced, and ends the process by the signal with the default action.
static void fatalSignal(int signalNumber, siginfo_t *info, void *context) {
    for (size_t index = 0; index < FATAL_SIGNAL_COUNT; index++) {
        if (kFatalSignals[index] != signalNumber) continue;
        // The record `<time> error native fatal: <signal name>\n` is built in a buffer of the stack.
        char line[96];
        formatTime(line);
        static const char prefix[] = " error native fatal: ";
        memcpy(line + 24, prefix, sizeof prefix - 1);
        size_t length = 24 + sizeof prefix - 1;
        size_t nameLength = strlen(kFatalNames[index]);
        memcpy(line + length, kFatalNames[index], nameLength);
        length += nameLength;
        line[length++] = '\n';
        // The process ends after this handler, and the standard error is the only place that can take the record, so a failed
        // write has nowhere to report to.
        ssize_t written = write(STDERR_FILENO, line, length);
        (void)written;
        struct sigaction previous = previousActions[index];
        if (previous.sa_flags & SA_SIGINFO) {
            if (previous.sa_sigaction != NULL) previous.sa_sigaction(signalNumber, info, context);
        } else if (previous.sa_handler != SIG_DFL && previous.sa_handler != SIG_IGN && previous.sa_handler != NULL) {
            previous.sa_handler(signalNumber);
        }
        break;
    }
    signal(signalNumber, SIG_DFL);
    raise(signalNumber);
}

void sp_log_install_fatal_handlers(void) {
    if (fatalHandlersInstalled) return;
    fatalHandlersInstalled = true;
    for (size_t index = 0; index < FATAL_SIGNAL_COUNT; index++) {
        struct sigaction action;
        memset(&action, 0, sizeof action);
        action.sa_sigaction = fatalSignal;
        action.sa_flags = SA_SIGINFO | SA_ONSTACK;
        sigemptyset(&action.sa_mask);
        if (sigaction(kFatalSignals[index], &action, &previousActions[index]) != 0) {
            char *text = g_strdup_printf("install the handler of %s: sigaction: %s", kFatalNames[index], g_strerror(errno));
            sp_log_error("fatal signal", text);
            g_free(text);
        }
    }
}
