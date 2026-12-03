#pragma once

#include <stdbool.h>
#include <stddef.h>

// Resolves a request of the core root (docs/spec/plugin-processes.md, rule 4) of a view of plugin for the URL path path, which names a
// file of the core host. When the path is served, it returns true and sets bytes to a buffer of sp_core_root_buffer_create that holds
// the file, length to the size of the file, and type to its content type that the caller releases with free; the caller owns the
// buffer. It returns false for a path that is not served, and a resolver that created a buffer and then fails releases it with
// sp_core_root_buffer_release first. Called on the thread of the default GLib main context.
typedef bool (*sp_core_root_resolver)(void *context, const char *plugin, const char *path, void **bytes, size_t *length,
    char **type);

// Creates the buffer of a core root file of length bytes as an anonymous mapping of its own, of whole pages and one page for an
// empty file, so the scheme of the views can release the pages of the file that it has sent while it sends the rest
// (docs/spec/native-surfaces.md#document-regions). It returns NULL when the memory is not mapped and writes the reason to the
// application log. Any thread may call it.
void *sp_core_root_buffer_create(size_t length);

// Releases a buffer of sp_core_root_buffer_create of length bytes. A failure is a defect of the owner of the buffer and is written
// to the application log. Any thread may call it.
void sp_core_root_buffer_release(void *buffer, size_t length);

// Sets the core root resolver of the application. NULL serves no core file. The caller keeps context while the application runs.
// Called on the thread of the default GLib main context.
void sp_core_root_set_resolver(sp_core_root_resolver resolver, void *context);

// Resolves a request of the core root with the resolver of the application, as sp_core_root_resolver states. Returns false when no
// resolver is set. Called on the thread of the default GLib main context by the scheme of the views.
bool sp_core_root_resolve(const char *plugin, const char *path, void **bytes, size_t *length, char **type);

// Sets the view import map of the application to the JSON text map (docs/spec/plugin-processes.md, rule 4). The text is copied. NULL
// clears it, and a view page is then refused. Called on the thread of the default GLib main context.
void sp_view_import_map_set(const char *map);

// Inserts the import map text map directly after the doctype of the view page html (docs/spec/plugin-processes.md, rule 4). It returns
// true and sets output to the page after the insertion, or it returns false and sets error to the reason of the refusal. Each of
// output and error is a copy that the caller releases with free.
bool sp_view_page_insert(const char *html, const char *map, char **output, char **error);

// Inserts the view import map of the application (sp_view_import_map_set) into the view page html, as sp_view_page_insert does with
// that map. Called on the thread of the default GLib main context by the scheme of the views.
bool sp_view_page_serve(const char *html, char **output, char **error);
