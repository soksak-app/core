#pragma once

#include <stdbool.h>
#include <stddef.h>

// Resolves a request of the core root (docs/spec/plugin-processes.md, rule 4) of a view of plugin for the URL path path, which names a
// file of the core host. When the path is served, it returns true and sets bytes to a buffer that holds the file, length to the size
// of the file, and type to its content type that the caller releases with free; the caller owns the buffer. It returns false for a
// path that is not served. Called on the thread of the default GLib main context.
typedef bool (*sp_core_root_resolver)(void *context, const char *plugin, const char *path, void **bytes, size_t *length,
    char **type);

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
