#pragma once

#include <stdbool.h>

// The deep links of the gpuikit framework adapter (docs/spec/hosts.md#gpuikit-host): the system sends a GURL Apple event for the
// link that launched the application and for every link that arrives while it runs, and the URL is the direct object of the event.

// Handles the GURL Apple events of the process: each event calls opened with context and its URL on the main thread, and an event
// without a URL writes an error record to the application log. A later call replaces the function and the context of an earlier
// one. A call on another thread or without a function returns false, sets *failure to the reason, a text that the caller frees
// with free, and changes nothing; a call that succeeds sets *failure to NULL.
bool sp_framework_deep_links_handle(void (*opened)(void *context, const char *url), void *context, char **failure);
