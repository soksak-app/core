#pragma once

// Asks the OpenURI portal of the XDG desktop portal to open a URL with the default application of the person for its scheme. The
// host checks the scheme restriction. Returns NULL when the portal accepted the request, or a UTF-8 error string that the caller
// must free() on failure. The portal answers the request later with its Response signal, which the library records: an info record
// when the portal opened the URL, and an error record with the response when it did not. Call it on the thread of the default GLib
// main context, which then runs the observation of the answer.
char *sp_link_open(const char *url);
