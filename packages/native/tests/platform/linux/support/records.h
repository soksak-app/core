// The records of the ring of the process for the native checks (docs/spec/logging.md#writers). testRecordsDrain moves the records
// of the ring into a list of the check, and testRecordFind searches that list. A record is decoded from the layout of sp_event_drain:
// the wall clock (8 bytes), the monotonic clock (8), the level (1), the class (1), the length of the name (1), the length of the
// cids (2), the name, the cids and the fields. A record that is not well formed stops the check with a message that names it.
#pragma once

#include <glib.h>
#include <json-glib/json-glib.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "event_ring.h"

typedef struct {
    uint64_t wall;
    uint64_t mono;
    uint8_t level;
    uint8_t eventClass;
    char *name;
    char *cids;
    char *fields;
    JsonObject *object;
} test_record;

static GPtrArray *testRecords;

static inline void testRecordFree(gpointer data) {
    test_record *record = data;
    g_free(record->name);
    g_free(record->cids);
    g_free(record->fields);
    if (record->object) json_object_unref(record->object);
    g_free(record);
}

// Decodes one record of length bytes; body follows the 4-byte length.
static inline test_record *testRecordDecode(const uint8_t *body, uint32_t length) {
    if (length < SP_EVENT_HEADER_BYTES) {
        fprintf(stderr, "FAIL: a record of %u bytes is shorter than its header\n", length);
        exit(1);
    }
    test_record *record = g_new0(test_record, 1);
    memcpy(&record->wall, body, 8);
    memcpy(&record->mono, body + 8, 8);
    record->level = body[16];
    record->eventClass = body[17];
    uint8_t nameLength = body[18];
    uint16_t cidsLength;
    memcpy(&cidsLength, body + 19, 2);
    if ((uint32_t)SP_EVENT_HEADER_BYTES + nameLength + cidsLength > length) {
        fprintf(stderr, "FAIL: a record of %u bytes names %u bytes of name and %u of cids\n", length, nameLength, cidsLength);
        exit(1);
    }
    const char *at = (const char *)body + SP_EVENT_HEADER_BYTES;
    record->name = g_strndup(at, nameLength);
    record->cids = g_strndup(at + nameLength, cidsLength);
    record->fields = g_strndup(at + nameLength + cidsLength, length - SP_EVENT_HEADER_BYTES - nameLength - cidsLength);
    JsonParser *parser = json_parser_new();
    GError *error = NULL;
    if (!json_parser_load_from_data(parser, record->fields, -1, &error) || !JSON_NODE_HOLDS_OBJECT(json_parser_get_root(parser))) {
        fprintf(stderr, "FAIL: the fields of the record %s are no JSON object: %s\n", record->name, record->fields);
        exit(1);
    }
    record->object = json_object_ref(json_node_get_object(json_parser_get_root(parser)));
    g_object_unref(parser);
    return record;
}

// Moves the records of the ring of the process into the list of the check.
static inline void testRecordsDrain(void) {
    if (!testRecords) testRecords = g_ptr_array_new_with_free_func(testRecordFree);
    static uint8_t buffer[1 << 16];
    size_t used;
    while ((used = sp_event_drain(buffer, sizeof buffer)) > 0) {
        for (size_t offset = 0; offset < used;) {
            uint32_t length;
            memcpy(&length, buffer + offset, sizeof length);
            g_ptr_array_add(testRecords, testRecordDecode(buffer + offset + 4, length));
            offset += 4 + length;
        }
    }
}

// Removes the records of the list of the check.
static inline void testRecordsClear(void) {
    testRecordsDrain();
    g_ptr_array_set_size(testRecords, 0);
}

// The string member of the fields of a record, or NULL.
static inline const char *testRecordString(const test_record *record, const char *member) {
    if (!json_object_has_member(record->object, member)) return NULL;
    JsonNode *node = json_object_get_member(record->object, member);
    return JSON_NODE_HOLDS_VALUE(node) && json_node_get_value_type(node) == G_TYPE_STRING ? json_node_get_string(node) : NULL;
}

// The first record of the list named name whose string member has value (NULL matches any), after a drain of the ring; NULL when
// there is none.
static inline const test_record *testRecordFind(const char *name, const char *member, const char *value) {
    testRecordsDrain();
    for (guint index = 0; index < testRecords->len; index++) {
        const test_record *record = g_ptr_array_index(testRecords, index);
        if (strcmp(record->name, name) != 0) continue;
        if (!member) return record;
        const char *found = testRecordString(record, member);
        if (found && strcmp(found, value) == 0) return record;
    }
    return NULL;
}

// Sets the policy that stores every level of every class, so a check reads every record of the library.
static inline bool testRecordsStoreEverything(void) {
    const int8_t everything[SP_CLASS_COUNT] = {SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE};
    return sp_event_set_policy(everything);
}
