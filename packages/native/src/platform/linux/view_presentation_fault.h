#pragma once

// The fault point SOKSAK_FAULT_VIEW_PRESENTATION=hold of the presentation waits of web views (nativeWebviewAfterPresentation,
// host_api_layout.c; docs/operations/examples.md#test-kinds), as on macOS: the callback of a wait is delivered only after the real
// presentation of the web view and a release that came after the wait began, so a first paint that the system does not delay on
// demand arrives when the check releases it, and a release that comes before the presentation is not lost.
//
// Releases the held callbacks: each callback that the point holds is delivered, and a wait that begins after the call is held again
// while the point is set. Call it on the thread that runs the default GLib main context. On Linux the release is a function of the
// library, which the test library links; macOS releases through a Darwin notification, because its test library does not link the
// static library of the application.
void sp_view_presentation_fault_release(void);
