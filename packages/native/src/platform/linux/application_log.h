#pragma once

// Stores one record as the event `native.record.error` with the fields `where` and `text` in the ring of the process
// (docs/spec/logging.md#writers). The text is kept as it is, a line feed included. The call does not wait; the writer of the
// host pulls the ring. A full ring refuses the record and counts it.
void sp_log_error(const char *where, const char *text);

// Stores one record as the event `native.record.info`, in the same way, for a state that is not a failure.
void sp_log_info(const char *where, const char *text);
