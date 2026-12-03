#include "application_log.h"

#include <json-glib/json-glib.h>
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
