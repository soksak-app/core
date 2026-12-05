#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>
#include <stdint.h>
#include <webkit2/webkit2.h>

#include "surface_layout.h"

// The layout transactions of the windows of the process on Linux and the presentation waits that end them
// (docs/spec/native-surfaces.md#layout-transaction, docs/spec/hosts.md#linux-state), as surface_layout.h of the macOS
// implementation. A window is its GtkWindow. The C part of surface_layout.h (surfaceLayoutCommit, surfaceLayoutIsPreparing,
// surfaceLayoutCancel, surfaceLayoutCancelTicket) has the same meaning here; the functions of this header take a C function
// with a context pointer where the macOS implementation takes a block. Call every function on the thread that runs the default
// GLib main context, which also runs every function that they call back.
//
// The presentation update of a web view on Linux is the paint of the frame clock that paints the web view (sp_widget_frame_clock
// of window_facts_linux.h) that follows the second animation frame of its page after the request: the second animation frame runs
// only after the page finished the rendering update that the first one began, so that update holds the document as it was at the
// request, and the next paint of the web view is the first one that can show it. WebKitGTK states no end of the presentation of a
// rendering update, so the wait does not guarantee that this paint shows the update: that needs the end of the next presentation
// update of a patch of the WebKit fork (F1798-20-19). A page whose window is not mapped runs no animation frame, so its wait ends
// after the window is mapped. The script runs in the document that the web view shows when it arrives; a load that commits a new
// document before the script answered ends that document, whose animation frames never run, and WebKit answers the script only
// when it collects the script objects of that document, with `Completion handler for function call is no longer reachable`. The
// wait therefore sends the script again to each document that a load commits before the script answered, and reads only the
// answer of the document that the web view shows, as the presentation update of WebKit on macOS ends at the next presentation of
// the page whatever document it shows. The first load of a new view commits its document after the view joined its transaction.

// The observer of the layout transactions of the process, as surfaceLayoutObserve of the macOS implementation. The transaction of
// a window calls sp_surface_layout_started when a preparation of the window starts, before its ready, and sp_surface_layout_ended
// when the transaction of the window ends, before the waiting preparations of the window start; each calls the observer with the
// window.
typedef void (*sp_surface_layout_observer)(GtkWindow *window);

// Registers the observer and replaces the earlier one.
void sp_surface_layout_observe(sp_surface_layout_observer started, sp_surface_layout_observer ended);

// Calls the registered observer of a started or an ended transaction of window; without an observer they call nothing.
void sp_surface_layout_started(GtkWindow *window);
void sp_surface_layout_ended(GtkWindow *window);

// Starts the preparation ticket of owner as surfaceLayoutBegin of the macOS implementation does: it opens the transaction of the
// window or extends the open one in this turn, or waits for the end of the open transaction while its commit waits for joined
// views or after the page posted the drawing notice of the open preparation. ready(true) runs when the preparation starts, and
// ready(false) once when a cancel refuses it before it starts; ready runs once.
typedef void (*sp_surface_layout_ready)(bool allowed, void *context);
void sp_surface_layout_begin(GtkWindow *owner, uint64_t ticket, sp_surface_layout_ready ready, void *context);

// Joins the web view view to the open transaction of owner with ticket, as surfaceLayoutJoinViewEnds of the macOS implementation
// does: the commit of the transaction waits until the view presents (its presentation update) or the join ends. ended(NULL) runs
// once when the view presents, ended("input") once when a press or a key down ends the transaction first, and ended("closed") once
// in the turn of the destroy of the view, which never presents out of its window; an abandon or a cancel ends the join without a
// call. Returns false when no transaction of owner with ticket is open or its commit has begun.
typedef void (*sp_surface_layout_join_ended)(const char *reason, void *context);
bool sp_surface_layout_join_view(GtkWindow *owner, uint64_t ticket, WebKitWebView *view, sp_surface_layout_join_ended ended,
    void *context);

// A press or a key down of the process ends every open transaction at once, as the end of the hold by input of the macOS
// implementation does: each join that has not presented ends with the reason input, and the transaction ends. A later commit of a
// preparation whose commit had not begun reports success once, also after a newer preparation of the window started. The event
// function of GDK (window_keyboard.c) and the injection of a press or a key down (input_inject.c) call it before the event goes
// on and before the keys that wait for the decision of the workbench go, so GTK delivers those keys and the press to the widgets
// under the layout that the end committed.
void sp_surface_layout_end_by_input(void);

// Ends each open join of the web view view with the reason closed, as its destroy does, because a view out of its window never
// presents. The close of a document view calls it in the turn of the close, also when the page of the view stays until the loads of
// the views of its process end (document_view.h).
void sp_surface_layout_view_closed(WebKitWebView *view);

// Ends the join of the web view view in the open transaction of owner without a presentation; the join calls nothing afterward.
// Returns false when the view has no open join of owner.
bool surfaceLayoutAbandonView(void *owner, void *view);

// The number of views that the open transaction of owner waits for.
size_t surfaceLayoutViewJoinCount(void *owner);

// done(NULL) runs once after the presentation update of view (above), or done(failure) when the page answers no script, such as
// a page without a running web content process.
typedef void (*sp_surface_layout_done)(const char *failure, void *context);
void sp_surface_layout_after_presentation(WebKitWebView *view, sp_surface_layout_done done, void *context);

// The presentation update of view as sp_surface_layout_after_presentation, which records nothing in the layout trace: a wait that
// belongs to no layout transaction, such as the wait of an injected scroll (input_inject.c), uses it.
void sp_surface_layout_after_view_presentation(WebKitWebView *view, sp_surface_layout_done done, void *context);

// Registers main as the main page of window for the drawing presentation of its preparations
// (docs/spec/native-surfaces.md#drawing-presentation): the user content manager of the page takes the script message handler
// surfaceDrawn, through which the page names each preparation whose drawing a rendering update shows. Returns NULL, or the reason
// that the registration failed. A second registration of the same pair does nothing. The destroy of the window removes the
// registration.
const char *sp_surface_layout_watch_drawn(GtkWindow *window, WebKitWebView *main);

// done(NULL) runs once after the main page of window presented the rendering update that shows the drawing of the preparation
// ticket, or done(failure). The drawing notice runs in the animation frame of that rendering update, so the wait is the paint of
// the window that follows the next animation frame of the page after the notice; it guarantees what the presentation update above
// guarantees.
void sp_surface_layout_after_drawn(GtkWindow *window, uint64_t ticket, sp_surface_layout_done done, void *context);

// A presentation that a settled wait asks, possibly more than once, to bring the content of a window to the screen in its current
// state: the main page of a window, or a function of the host. The settled wait that takes it releases it.
typedef struct sp_surface_presentation sp_surface_presentation;

// The presentation of the main page main: its presentation update (above). Returns NULL when main is no web view.
sp_surface_presentation *sp_surface_layout_main_presentation(WebKitWebView *main);

// The presentation of a function of the host: present(presented, context) brings the content to the screen and calls
// presented(failure, presentedContext) once; ended(context) runs once when the presentation is released.
typedef void (*sp_surface_presentation_function)(sp_surface_layout_done presented, void *presentedContext, void *context);
sp_surface_presentation *sp_surface_layout_function_presentation(sp_surface_presentation_function present,
    void (*ended)(void *context), void *context);

// done(time, NULL) runs once when present has brought the content of window to the screen while no layout transaction of the
// window is open: present is asked again when a transaction of the window opened meanwhile. time is the end of the paint of the
// next frame of the window after that presentation (ms, CLOCK_MONOTONIC), or the time of the answer for a window that is not
// mapped. done(0, failure) runs when the presentation fails. The wait takes present and releases it.
typedef void (*sp_surface_layout_timed)(double time, const char *failure, void *context);
void sp_surface_layout_after_settled(GtkWindow *window, sp_surface_presentation *present, sp_surface_layout_timed done,
    void *context);

// done(time, NULL) runs once at the next frame of the frame clock that paints window (sp_widget_frame_clock of
// window_facts_linux.h), with the frame time of that frame plus the refresh period of the monitor that holds the window at that
// frame (gdk_monitor_get_refresh_rate, ms, CLOCK_MONOTONIC), so a caller paces work by the frames of the window and assumes no
// refresh rate. done(0, failure) runs at that frame when the X server reports no rate of the monitor, and the failure names the
// monitor. A window that is not mapped has no frame: done(0, failure) runs at once.
void sp_surface_layout_after_refresh(GtkWindow *window, sp_surface_layout_timed done, void *context);

// The number of traced commits whose paint the layout trace waits for: each is released at the paint that shows it, or when the
// frame clock of its window ends first.
size_t sp_surface_layout_trace_paints(void);

// Makes the next settled wait fail once with an injected failure.
void surfaceLayoutInjectSettledFailure(void);
