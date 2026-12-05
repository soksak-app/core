#pragma once

// Stores one record as the event `native.record.error` with the fields `where` and `text` in the ring of the process
// (docs/spec/logging.md#writers). The text is kept as it is, a line feed included. The call does not wait; the writer of the
// host pulls the ring. A full ring refuses the record and counts it.
void sp_log_error(const char *where, const char *text);

// Stores one record as the event `native.record.info`, in the same way, for a state that is not a failure.
void sp_log_info(const char *where, const char *text);

// Installs the handlers of the fatal signals of the process (SIGABRT, SIGBUS, SIGFPE, SIGILL, SIGSEGV and SIGTRAP), as the macOS
// library does. Each writes one record `<time> error native fatal: <signal name>` to the standard error with calls that a signal
// handler may make, calls the handler that was installed before it, and ends the process by the signal that it received
// (docs/spec/diagnostics.md). A second call changes nothing. A signal whose handler cannot be installed keeps its earlier action,
// and the failure is a record of sp_log_error.
void sp_log_install_fatal_handlers(void);
