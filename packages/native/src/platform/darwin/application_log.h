// Stores one record as the event `native.record.error` with the fields `where` and `text` in the ring of the process
// (docs/spec/logging.md#writers). The text is kept as it is, a line feed included. The call does not wait; the writer of the
// host pulls the ring. A full ring refuses the record and counts it.
void sp_log_error(const char *where, const char *text);

// Stores one record as the event `native.record.info`, in the same way, for a state that is not a failure:
// each callback of the input method, each report to the page and the state of the document at that time.
void sp_log_info(const char *where, const char *text);

#ifdef __OBJC__
@class NSString;
// The frames that called the caller of this function, as `<image> <symbol>` joined by ` < `, at most count of them after the
// first skip frames above that caller. A record that names who caused a state change carries it, so the cause is read from the
// record and not searched for.
NSString *sp_log_callers(unsigned long skip, unsigned long count);
#endif

// Installs the handlers of the fatal signals and of the uncaught exception of the process. Each writes one record
// `<time> error native fatal: <signal name>` or `<time> error native fatal: uncaught exception <name>: <reason>` to the standard error, and the
// process then ends by the signal that it had received or by the abort that follows the exception
// (docs/spec/diagnostics.md). A handler that was installed before is called after the line.
void sp_log_install_fatal_handlers(void);

// Ends the process for an Objective-C exception that the Rust host caught where a thread, a main-thread step or a blocking task of
// it starts, as an uncaught exception ends it: one record `<time> error native fatal: uncaught exception <name>: <reason>` to the
// standard error, then the abort, which adds no second record. Rust stops such an exception at the start of its thread with an
// abort whose record names only `SIGABRT`, and the uncaught exception handler never runs, so the host catches it there
// (docs/spec/diagnostics.md). exception is an `NSException`, another object that was thrown, or NULL for `@throw nil`.
void sp_log_fatal_exception(void *exception) __attribute__((noreturn));

// Runs body with context and ends the process through sp_log_fatal_exception when an Objective-C exception leaves body. The Rust
// host runs each start of a thread, a main-thread step or a blocking task through it, because Rust has no catch of an Objective-C
// exception. Another exception, such as a Rust panic, passes through unchanged, so body and this function are unwinding functions
// for the caller (`extern "C-unwind"` in Rust).
void sp_log_end_on_exception(void (*body)(void *context), void *context);
