#pragma once

// The window composition of a gpuikit window on macOS (docs/spec/hosts.md#gpuikit-decisions, K2): the native view of the window
// (sp_window_native_view of webview_geometry.h), which holds the container of the surface hosts, the window overlays and their
// cuts, placed in the content view of the window above the view of GPUI that draws the workbench. GPUI keeps the plain content view
// of AppKit and adds its view as a subview of it, so the composition lies beside the view of GPUI, above it. The composition and the view of GPUI lie in one
// NSWindow, so the library takes that NSWindow as the window of the composition: the window number, the facts, the hit test, the
// still, the recording, the settled wait and the window operations read it as they read a mygo window. Call every function on the
// main thread.
//
// The keyboard: the first responder of the window receives the keys. AppKit makes a view that a press hits the first responder
// when it takes it, and sp_window_focus_workbench gives the keyboard to the first view below the content view that takes the first
// responder outside the container of the surface hosts, the view of GPUI. The composition takes no first responder.
//
// The window keeps its native view until it closes and releases it with itself, after the host ended the natives in it, so the
// framework closes no composition before it closes the window.

// Puts the native view of window, an NSWindow, into its content view above every other view of it, with the bounds of the content
// view and a size that follows them, marks it as lying above the view of the framework, so a point inside a window overlay or
// outside every shown surface host passes to the view below it, makes it pass every drag to the drag destination of the framework
// (the view of the framework when it registered dragged types, or else the window, on which GPUI registers them), and returns it.
// An open of a window that holds it already raises it above the views that came later and returns the same view. Returns NULL,
// leaves the window as it was and sets *error to a text that the caller frees with free when window is no NSWindow, has no content
// view, has a registered main web view, whose composition already holds the surface hosts, or has no view below its content view
// that takes the first responder (sp_window_framework_key_view), so that no view of the framework would take the keyboard of the
// workbench below the composition.
void *sp_composition_view_open(void *window, char **error);
