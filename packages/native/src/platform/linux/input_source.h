// Reads and changes the selected keyboard input source on Linux through IBus (docs/spec/hosts.md#linux-state), with the roles and
// the selection wait of the functions of the same names of the macOS input_source.h.
//
// An input source is an engine of the IBus daemon, named by its engine name, such as `xkb:us::eng` or `hangul`. The daemon serves
// its interface org.freedesktop.IBus on a bus of its own, not on the session bus: the module connects to the address of
// IBUS_ADDRESS, or to the address that the daemon writes for the display of the process in the file
// `<user config folder>/ibus/bus/<machine id>-<host>-<display>` (IBUS_ADDRESS_FILE names another file). IBus 1.5 gives every input
// context the one global engine and sets it on the focused input context, or on the context of the daemon when no context has the
// focus, before it emits GlobalEngineChanged, so the global engine is the engine of the active text context.
#pragma once

#include <stdbool.h>

// The input source roles of diagnostics.input.source (docs/spec/endpoint.md): `latin` types Latin letters without composition,
// `korean` composes Hangul with the 2-set layout and `japanese` composes kana from romaji. This table is the only place that names
// the IBus engine of a role. Both functions are pure and may run on any thread.

// Returns the IBus engine name of `role` as a static string, or NULL when `role` is not an input source role.
const char *sp_input_source_role_identifier(const char *role);

// Returns the role whose input source has the engine name `identifier` as a static string, or NULL when the engine has no role.
const char *sp_input_source_identifier_role(const char *identifier);

// Returns the engine name of the global engine of IBus as a malloc-allocated string, which the caller frees. Returns NULL and sets
// *error to a malloc-allocated reason that names IBus, when IBus is not running, has no global engine or answers in another form.
// Call it on the main thread, the thread of the default GLib main context.
char *sp_input_source_current(char **error);

// Receives the end of a selection: error is NULL when IBus adopted the engine, or the borrowed reason of the failure.
typedef void (*sp_input_source_adopted)(void *context, const char *error);

// Selects the IBus engine identifier as the global engine and calls adopted once on the main thread. A selection of the engine that
// is already the global engine completes at once. Otherwise the selection completes after both the answer of SetGlobalEngine and
// the signal GlobalEngineChanged that names the engine arrived, and fails with the reason of a refused selection, of an engine that
// the daemon does not know, or of a connection to the daemon that closed first. No limit ends the wait: sp_input_source_selection_end
// ends the pending selection of key, and a NULL key has no end. Call it on the main thread.
void sp_input_source_select_and_await(const char *identifier, const void *key, sp_input_source_adopted adopted, void *context);

// Ends the pending selection of key, if any: its adopted gets `the key view's text input context holds <source>, not <identifier>,
// before <reason>`. Call it on the main thread.
void sp_input_source_selection_end(const void *key, const char *reason);
