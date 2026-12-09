#include <stdbool.h>

// Returns the state of windows and screens as a JSON string. Free the returned string with sp_facts_free.
// Call every function on the main thread, except sp_window_facts_finish. Screen coordinates are point values relative to the
// top left of the primary display with y increasing downward, and window coordinates are relative to the top left of
// the content area.

// Registers the app DOM web view of a window explicitly and makes the window composition around it. The main view is
// not guessed from the drawing order. Returns the window composition, the view that a host passes to sp_surface_create,
// to sp_window_facts and to sp_window_hit. Returns NULL when the web view is not attached to the window, is its content view,
// or another main view is already registered. A second call with the registered web view returns the same composition.
// sp_window_register_main_webview sets *failure to the reason of a NULL result, a text that the caller does not free;
// sp_window_set_main_webview writes that reason to the application log.
void *sp_window_register_main_webview(void *window, void *main, const char **failure);
void *sp_window_set_main_webview(void *window, void *main);

// Returns only the registered app DOM web view. A window that is not registered gives NULL.
void *sp_window_main_webview(void *window);

// {frame, content, scale, key, active, children, sheet, controls, webviews, nativeSurfaces, appDomWebviews, documentWebviews}
//   activationObservation {registered: boolean, count: canonical unsigned decimal string}; the process-lifetime
//             activation notification counter counts independently of event policy. registered is true only after
//             the actual observer was installed. Reading facts does not install observers or change the count.
//   frame     window frame {x, y, width, height}, screen coordinates
//   display   the index of the display that holds most of the window in the list of sp_screens, null when no display holds it
//   order     the place of the window among the windows on the screen (sp_window_order_in), null when it is not on the screen
//   content   content area {width, height}
//   controls  window buttons [{x, y, width, height, hidden}], window coordinates
//   webviews  lists the WKWebViews in the window in drawing order (the main position is not assumed)
//             [{view, x, y, width, height, hidden, focused, draws, alpha, document}], window coordinates.
//             view is the view address, draws tells whether it paints its own background, alpha is the
//             alpha of the background color under the page, document tells whether it is the web view of a document
//             region
//   sheet     the sheet attached to the window, null without one: {kind, frame, directory, name}, kind save, open (an open
//             panel), alert (the window of an NSAlert) or other, frame in screen coordinates, directory the folder that an open
//             or save panel shows and name the name in the name field of a save panel, each null for a sheet without it. A sheet
//             is not one of children.
//   nativeSurfaces logical surface containers [{view, x, y, width, height, hidden}], window coordinates.
//   documentWebviews   the web views of document regions
//   appDomWebviews     every other web view: the app DOM and one web view for each view surface
// view is the view that holds the container of the surface hosts. Returns NULL when there is no window, view is not in it or a
// read fails, and writes the reason to the application log. It is sp_window_facts_begin and sp_window_facts_finish on the
// calling thread.
char *sp_window_facts(void *window, void *view);

// The two parts of sp_window_facts, so that the main thread does not wait for the window server. sp_window_facts_begin reads on
// the main thread every fact but order and sets orderWindow to the window number whose order the window server holds, 0 when
// the platform does not show the window. sp_window_facts_finish reads order from the window server on any thread, takes the result
// of sp_window_facts_begin and returns the JSON string; a window that the window server no longer shows has the order null.
// Each part returns NULL when its read fails and sets *error to the reason, a text that the caller frees with free; on success
// it sets *error to NULL. sp_window_facts_finish of a NULL result fails.
void *sp_window_facts_begin(void *window, void *view, long *orderWindow, char **error);
char *sp_window_facts_finish(void *facts, long orderWindow, char **error);

// Returns {name, iccSHA256} for the window's current AppKit backing color space. Both values are null when
// the window has no backing color space; iccSHA256 is null when AppKit supplies no ICC profile data.
// This is called only for one-shot diagnostic queries. It does not change the window. On Linux, where an X server gives a window
// no colour space, the colour space is the ICC profile that a colour manager declares on the root window for the RandR monitor that
// holds most of the window, or for a window that no monitor holds the monitor nearest to its centre, name is its description, and
// both values are null for a monitor without a declared profile; a window that is not realized, a display without a monitor, a
// property that holds no ICC profile and a failed read return NULL with the reason in the application log
// (docs/spec/hosts.md#linux-state).
char *sp_window_color_space_facts(void *window);

// Hit test result {view, main, identifier, hit} at window coordinates (x, y). view is the address of the
// WKWebView that contains the point and is 0 when there is none. main tells whether the point is on the workbench: the
// registered main web view, or, in a window without one, a view that is in no web view and outside view. identifier is the identifier of the hit view. hit is {class, frame} and is null when there is
// no leaf view. frame is in window coordinates with the top left of the content area as the origin.
// view is the view that holds the container of the surface hosts. Returns NULL when there is no window or view is not in it.
// On Linux the window is a realized GtkWindow, its coordinates are those of its X window, the hit view is the deepest mapped widget
// at the point, a child drawn later before an earlier one, identifier is the name that gtk_widget_set_name gave it, empty when it
// has the name of its type, and a point that is not finite returns NULL; each NULL writes its reason to the application log. For a
// GtkWindow around a foreign GdkWindow the point and the frame are relative to the top-level window, as in sp_window_facts: the hit
// test subtracts the place of the X window of the GtkWindow in the top-level window from the point and adds it to the frame, and a
// read of that place that the X server refuses returns NULL.
char *sp_window_hit(void *window, void *view, double x, double y);

// Displays [{x, y, width, height, scale, visible}], screen coordinates; visible is the area {x, y, width, height} that the system
// leaves to windows. On Linux the displays are the monitors of GDK in the order of the display index of sp_window_facts, visible
// is the work area of the monitor, and a missing X11 display returns NULL with its reason in the application log.
char *sp_screens(void);

// Moves the top left of the window frame to screen coordinates (x, y). On Linux the window is a GtkWindow, moved with
// gtk_window_move at the rounded position, which a window manager applies to its frame, or the top-level window of a GtkWindow
// around a foreign GdkWindow, moved with XMoveWindow; a position that is not finite or that the X protocol cannot carry, and a move
// that the X server refuses, return false with the reason in the application log.
bool sp_window_move(void *window, double x, double y);

// Orders the window in front of every window of its window level, of this and of other applications, without activating the
// application and without making the window key or main (host.window.raise). Returns false, and orders nothing, when there is
// no window or the window is not ordered in (closed, minimized or never shown).
bool sp_window_raise(void *window);

// Orders the window behind every window of its window level, of this and of other applications, without changing the active
// application, the key window or the main window (host.window.lower). Returns false, and orders nothing, when there is no window
// or the window is not ordered in.
// On Linux the raise and the lower restack the X window of a mapped, not iconified GtkWindow, or the viewable top-level window of
// a GtkWindow around a foreign GdkWindow, with XReconfigureWMWindow, which a window manager receives as a request; a false result
// writes its reason to the application log.
bool sp_window_lower(void *window);

// Minimizes the window with minimized true and restores it to the screen with false (host.window.minimize); a window already in
// that state is left as it is. Returns false, and changes nothing, when there is no window. The occlusion observation of the window
// reports the change when the system applied it.
bool sp_window_minimize(void *window, bool minimized);

// Application menu (JSON array). Each submenu is {title, items: [{title, key}]}; separators are omitted.
// key is the shortcut: the modifier keys in the order ctrl, opt, shift, cmd joined with +, followed by
// the key character.
char *sp_menu_items(void);

/** Primary tag of the preferred system language. The caller's table decides which languages are supported.
 * Free it with sp_facts_free. */
char *sp_preferred_language(void);

// Whether the application is the active application (NSApplication isActive). Showing or making a window key does not
// activate the application.
bool sp_application_active(void);

// Dispatches in the requested window. NULL is success; errors are process-lifetime static literals.
const char *sp_menu_select(void *window, const char *menu, const char *title);

// Main window of the application. When there is no main window (an application that was never activated),
// it is the frontmost visible window, and NULL when there is none.
void *sp_app_main_window(void);

// Titles of the Dock menu items (JSON array).
char *sp_dock_items(void);

// Runs the Dock menu item titled title. Returns false when there is no such item.
bool sp_dock_select(const char *title);

void sp_facts_free(char *text);

// Returns the maximum frame rate of the screen that holds the window, the refreshRate of sp_window_facts, or 0 when the window is
// on no screen or there is no window. It asks the window server nothing, so a read on the main thread waits for no other process:
// the step of a drag reads it at every step (docs/spec/endpoint.md). Call it on the main thread. On Linux the screen is the
// monitor that holds most of the window at the call, with the rate that GDK keeps from the mode of its CRTC, and a window that is
// not realized is no window. A monitor whose mode reports no rate, as the mode of Xvfb, also gives 0 and writes that reason to the
// application log, as does a read that fails. The X server is asked only for a GtkWindow around a foreign GdkWindow, whose
// top-level window GDK does not follow.
long sp_window_refresh_rate(void *window);

// Returns whether some part of the window is visible on screen: AppKit reports neither a window that other windows
// cover completely nor a minimized or hidden window as visible (NSWindowOcclusionStateVisible). An image region draws
// only while this is true (docs/spec/native-surfaces.md#image-regions). Returns false when there is no window.
bool sp_window_on_screen(void *window);

// Writes the width and the height of the content view of the window, in points, to out[0] and out[1]: the content size that a
// resize event of the window records (docs/spec/logging.md#entrances). Returns false, and writes nothing, when there is no window
// or it has no content view. On Linux the content is the X window of a realized GtkWindow, or the top-level window of a GtkWindow
// around a foreign GdkWindow, in the units of GDK; a read of the X server that fails returns false and writes its reason to the
// application log.
bool sp_window_content_size(void *window, double *out);

// Calls changed on the main thread each time the occlusion state of the window changes
// (NSWindowDidChangeOcclusionStateNotification). The observation ends when the window is released. An
// existing observation of the window is replaced. Returns false when there is no window.
#ifdef __BLOCKS__
bool sp_window_observe_occlusion(void *window, void (^changed)(bool onScreen));
#endif

// Calls changed on the main thread each time the first responder of the window changes, observed with key-value
// observing of firstResponder, which AppKit declares key-value observing compliant. Returns the observation, which the caller
// ends once with sp_window_end_responder_observation, or NULL when there is no window or no callback. The observation refers
// to the window weakly and ends without a callback when the window is released. A later observation of the window ends an
// existing one, which the caller still passes to the end.
#ifdef __BLOCKS__
void *sp_window_observe_responder(void *window, void (^changed)(void));
#endif

// Ends the observation that sp_window_observe_responder returned and releases it, so its callback is not called again. It
// does not use the window, so it may run after AppKit released the window.
void sp_window_end_responder_observation(void *observation);

// Calls changed on the main thread each time a sheet begins on the window (NSWindowWillBeginSheetNotification) or ends
// (NSWindowDidEndSheetNotification). The change of a begin comes after AppKit attached the sheet, so the facts that it reads hold
// the sheet. Returns the observation, which the caller ends once with sp_window_end_sheet_observation, or NULL when there is no
// window or no callback.
#ifdef __BLOCKS__
void *sp_window_observe_sheet(void *window, void (^changed)(void));
#endif

// Ends the observation that sp_window_observe_sheet returned and releases it, so its callback is not called again. It does not
// use the window, so it may run after AppKit released the window.
void sp_window_end_sheet_observation(void *observation);
