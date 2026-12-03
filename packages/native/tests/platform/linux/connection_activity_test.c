// The activity that the host holds while a connection of its endpoint is open (docs/spec/endpoint.md#transport): a hold begins
// one activity, a repeated hold keeps it, and a release ends it. Each begin and each end of the activity leaves one record, and a
// hold or a release that changes nothing leaves none.
#define _GNU_SOURCE
#include <stdio.h>
#include <string.h>
#include "connection_activity.h"
#include "support/records.h"

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

int main(void) {
    check(!sp_connection_activity_held(), "no activity is held before the first connection");
    sp_connection_activity_hold(true);
    check(sp_connection_activity_held(), "the hold begins the activity");
    sp_connection_activity_hold(true);
    check(sp_connection_activity_held(), "a repeated hold keeps the activity");
    sp_connection_activity_hold(false);
    check(!sp_connection_activity_held(), "the release ends the activity");
    sp_connection_activity_hold(false);
    check(!sp_connection_activity_held(), "a repeated release changes nothing");

    // The record of the activity is a lifecycle event at info, which the default policy refuses (docs/spec/logging.md#policy).
    check(testRecordsStoreEverything(), "the policy that stores every level of every class is accepted");
    testRecordsClear();
    sp_connection_activity_hold(true);
    sp_connection_activity_hold(true);
    sp_connection_activity_hold(false);
    sp_connection_activity_hold(false);
    testRecordsDrain();
    GString *changes = g_string_new(NULL);
    for (guint index = 0; index < testRecords->len; index++) {
        const test_record *record = g_ptr_array_index(testRecords, index);
        if (strcmp(record->name, "native.connection.activity") != 0) continue;
        g_string_append(changes, json_object_get_boolean_member(record->object, "held") ? "held," : "released,");
    }
    bool same = strcmp(changes->str, "held,released,") == 0;
    if (!same) fprintf(stderr, "the records are %s\n", changes->str);
    check(same, "the begin and the end of the activity leave one record each, and the repeated calls none");
    g_string_free(changes, TRUE);
    return failures ? 1 : 0;
}
