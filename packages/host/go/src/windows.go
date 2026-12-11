// Project windows, the window registry, ready, close and termination handling, and the window state.

package host

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"os"
	"sync"
	"sync/atomic"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
)

// windowTitle is the title of a window that has no open project.
func windowTitle() string { return "soksak" + titleSuffix() }

// titleSuffix is the end of the title of a project window.
func titleSuffix() string { return " / " + framework.DisplayName() }

// titleSetter is the native window of a window record, which holds the title of the window. NewSurfaces sets the real window,
// and a test sets a recorder in its place.
type titleSetter interface {
	SetTitle(title string)
}

// windowFront is the native window of a window record, which a project open or an activated notification shows. NewSurfaces
// sets the real window, and a test sets a recorder in its place.
type windowFront interface {
	Show()
	Focus()
	// IsFocused reports whether the window is the key window of the application.
	IsFocused() bool
}

// setTitle changes the window title and records it as the value that windows.list returns.
func (s *Surfaces) setTitle(title string) {
	s.mu.Lock()
	s.title = title
	s.mu.Unlock()
	s.titles.SetTitle(title)
	if s.host != nil {
		routine.Go("windows-changed", s.host.windowsChanged)
	}
}

// The content size when a window is created.
const (
	startWidth  = 1200
	startHeight = 760
)

// layoutEnded ends the waits inside the presentation request of the window whose layout transaction ended. The native
// observer calls it on the worker.
func (h *Host) layoutEnded(window platform.Window) {
	h.mu.Lock()
	var ended *Surfaces
	for _, s := range h.windows {
		if s.window != nil && s.window.NativeWindow() == window {
			ended = s
			break
		}
	}
	h.mu.Unlock()
	if ended != nil {
		ended.layoutEnded()
	}
}

// Host selects the native state of the calling window. Wails binds the public methods of Host to the page.
type Host struct {
	quit *Quit
	// steps runs the recording of the steps of the main thread.
	steps *stepRecording
	// update is the command of an application update or a relaunch that the shutdown starts; h.mu guards it.
	update   *pendingStart
	removals Removals
	// activities is the record of the activities of the projects of the application (docs/spec/activity.md#activity-of-a-project);
	// a change of it happens while h.mu is held, so a publication and the release of its project do not cross.
	activities ProjectActivities
	nextWindow uint64
	workspace  *Workspace
	opening    sync.Mutex
	mu         sync.Mutex
	windows    map[uint]*Surfaces
	owners     map[string]*Surfaces
	sidecars   *Sidecars
	plugins    *Plugins
	// setups are the setup parts of the agents of the machine (docs/spec/cli.md#agents-in-the-application).
	setups *Setups
	// buttons is the value of host.buttons. It installs the watch after the application started and before endpoint.json is written.
	buttons *Buttons
	// dialogs holds the dialogs of the windows whose host.dialog a client watches (docs/spec/exposure.md#dialogs).
	dialogs *Dialogs
	// logNotices publishes the value of host.log and the host event debug-log-changed. It starts with the event log.
	logNotices *LogNotices
	configDir  string
	// debugSaving is the destination of the save of the logs folder that is being written, or ""; h.mu guards it.
	debugSaving string
	// events is the event writer of the host; Run starts it after the application log.
	events *EventLog
	// endpoint is the local endpoint and relay is the exposure requests sent to the page.
	endpoint *Endpoint
	relay    *Relay[relayTarget]
	// notifications is the permission state that the notification center announced last.
	notifications NotificationState
	// deepLinks holds the deep links that arrived before the first window was ready.
	deepLinks DeepLinkQueue
}

// errNoWindow is returned when this application has no window. Every call here lays out or reads something of that window,
// so none of them can succeed.
var errNoWindow = errors.New("the main window is gone")

// errWindowClosed is the failure of a request of the page that still runs when its window closes.
var errWindowClosed = errors.New("project window is closed")

// UseNativeWindow reads the native window of the window name with native in one step of the UI thread that invoke runs, and runs use with that window.
// The destroy of Wails closes the window on the UI thread and sets the native window to zero, so a window closed before that step
// is zero. For that window, it does not run use and returns the error 1003 of a window that does not exist. Native code does not receive a closed
// window.
func UseNativeWindow(invoke func(func()), name string, native func() platform.Window, use func(window platform.Window) error) error {
	var err error
	invoke(func() {
		window := native()
		if window == 0 {
			err = errMissingWindow(name)
			return
		}
		err = use(window)
	})
	return err
}

// useWindow runs use with the native window of this window in one step of the UI thread. A window that closed before that step gives 1003.
func (s *Surfaces) useWindow(use func(window platform.Window) error) error {
	return UseNativeWindow(mainThreadStep, s.name, s.window.NativeWindow, use)
}

// nativeError converts the error of an operation that used a native window to an error of code. The error 1003 of a closed window is left as it is.
func nativeError(code int, err error) error {
	var coded *RPCError
	if err == nil || errors.As(err, &coded) {
		return err
	}
	return rpcError(code, "%v", err)
}

func newHost(directory string, quit *Quit) (*Host, error) {
	h := &Host{quit: quit, workspace: NewWorkspace(directory), configDir: directory, windows: map[uint]*Surfaces{}, owners: map[string]*Surfaces{},
		relay: NewRelay[relayTarget]()}
	// apply applies an operation to the sidecars: a changed sidecar is replaced and a removed one stopped, so a page that
	// reloads uses the installed executables (docs/spec/installation.md#applying-a-change).
	apply := func() error {
		ApplyPluginEventClasses(h.events, directory)
		declarations, err := InstalledSidecars(directory)
		if err != nil {
			return fmt.Errorf("installed plugins: %w", err)
		}
		return h.sidecars.Declare(declarations)
	}
	// The sidecars exist after Prepare; a host without them has no persistent service.
	services := func() PluginServices {
		if h.sidecars == nil {
			return nil
		}
		return h.sidecars
	}
	plugins, err := NewPlugins(directory, services, apply, h.notifyPlugins)
	if err != nil {
		return nil, err
	}
	// The watch runs for the life of the process, so its context is not canceled (docs/spec/installation.md#plugin-operations-in-the-application).
	if err := plugins.WatchFolders(context.Background(), h.notifyFolders); err != nil {
		return nil, err
	}
	h.plugins = plugins
	return h, nil
}

// NewHostWithoutWindows returns the host of the configuration directory without a framework adapter, a window, an endpoint, sidecars
// and an event writer: those are the fields that Prepare sets, and they stay zero here. The workspace storage and the bindings of the
// host run on it, so the page-wire cases run their workspace calls through Bindings.Call (docs/spec/cases/page-wire/README.md).
func NewHostWithoutWindows(configDirectory string) (*Host, error) {
	return newHost(configDirectory, &Quit{})
}

func (h *Host) surface(ctx context.Context) (*Surfaces, error) {
	win, ok := frontendOf(ctx)
	if !ok {
		return nil, fmt.Errorf("host call has no window")
	}
	h.mu.Lock()
	defer h.mu.Unlock()
	s := h.windows[win.ID()]
	if s == nil {
		return nil, errNoWindow
	}
	return s, nil
}

type WindowGeometry struct {
	X      int32   `json:"x"`
	Y      int32   `json:"y"`
	Width  float64 `json:"width"`
	Height float64 `json:"height"`
}

func (h *Host) WindowNew() {
	h.newWindow(fmt.Sprintf("project-window-%d", atomic.AddUint64(&h.nextWindow, 1)), "/")
}

// readyWindow records that the page of the calling window reported ready and returns the window: the page is ready, and the new
// document has not asked to follow the event files (docs/spec/debug.md#files).
func (h *Host) readyWindow(ctx context.Context) (*Surfaces, error) {
	s, err := h.surface(ctx)
	if err != nil {
		return nil, err
	}
	h.mu.Lock()
	s.ready = true
	s.followsLog = false
	h.mu.Unlock()
	return s, nil
}

// announceLogNotice tells each window whose view follows the event files the host event `debug-log-changed` and the endpoint
// watchers of the host status `host.log` the notice of a change of the event log. A window that does not follow receives no notice,
// because its delivery is a step of the main thread of the window (docs/spec/debug.md#files).
func (h *Host) announceLogNotice(notice LogNotice) {
	h.mu.Lock()
	following := make([]*Surfaces, 0, len(h.windows))
	for _, s := range h.windows {
		if s.followsLog {
			following = append(following, s)
		}
	}
	h.mu.Unlock()
	for _, s := range following {
		s.Emit("debug-log-changed", notice)
	}
	h.endpoint.NotifyWatchers("host.log", notice)
}

// DebugFollow records whether the view of the calling window follows the event files ({following}); only a window that follows
// receives the host event `debug-log-changed` (docs/spec/debug.md#files).
func (h *Host) DebugFollow(ctx context.Context, requestJSON json.RawMessage) error {
	request, err := argument[struct {
		Following bool `json:"following"`
	}]("request", requestJSON)
	if err != nil {
		return err
	}
	s, err := h.surface(ctx)
	if err != nil {
		return err
	}
	h.mu.Lock()
	s.followsLog = request.Following
	h.mu.Unlock()
	return nil
}

// announceToWindows sends the host event to every window; every document of a window receives it.
func (h *Host) announceToWindows(name string, payload any) {
	h.mu.Lock()
	windows := make([]*Surfaces, 0, len(h.windows))
	for _, s := range h.windows {
		windows = append(windows, s)
	}
	h.mu.Unlock()
	for _, s := range windows {
		s.Emit(name, payload)
	}
}

// announceProjectActivity sends the record of the project activities to every window as project-activity. Two announcements may
// arrive in either order, so a window keeps the record of the highest revision (docs/spec/activity.md#activity-of-a-project).
func (h *Host) announceProjectActivity() {
	record := h.activities.Record()
	h.mu.Lock()
	windows := make([]*Surfaces, 0, len(h.windows))
	for _, s := range h.windows {
		windows = append(windows, s)
	}
	h.mu.Unlock()
	for _, s := range windows {
		s.windowEvent("project-activity", record)
	}
}

// endProjectActivities removes the entries of the project activities that the window s published, because its page or the window
// ended with the surfaces that gave them.
func (h *Host) endProjectActivities(s *Surfaces) {
	h.mu.Lock()
	ended := h.activities.End(s.name)
	h.mu.Unlock()
	if ended {
		h.announceProjectActivity()
	}
}

func (h *Host) notifyWorkspace() {
	h.mu.Lock()
	windows := make([]*Surfaces, 0, len(h.windows))
	for _, s := range h.windows {
		windows = append(windows, s)
	}
	h.mu.Unlock()
	for _, s := range windows {
		s.Emit("workspace-changed")
	}
}

func (h *Host) WindowState(ctx context.Context) (*WindowGeometry, error) {
	s, err := h.surface(ctx)
	if err != nil {
		return nil, err
	}
	if s.window.IsMaximized() || s.window.IsFullscreen() || s.window.IsMinimized() {
		return nil, nil
	}
	x, y := s.window.Position()
	width, height := s.window.Size()
	return &WindowGeometry{X: int32(math.Round(x)), Y: int32(math.Round(y)), Width: width, Height: height}, nil
}

func (h *Host) WindowReady(ctx context.Context) error {
	s, err := h.readyWindow(ctx)
	if err != nil {
		return err
	}
	// The ready page receives the record of the project activities, so a new window starts with the projects of the other windows.
	s.windowEvent("project-activity", h.activities.Record())
	s.first.Do(func() { s.Emit("page-ready") })
	// The page sends its top layer only to a host that draws it, so a host without the layer logs no refused call at each frame
	// (docs/spec/native-surfaces.md#top-layer).
	// A window without a main page draws its own top layer and has no page that reads the event (F2155).
	if framework.MainPage() && system.DrawsPageTopLayer() {
		s.Emit("top-layer-ready")
	}
	s.imageDetachPageReady()
	s.responderWorkbenchReady()
	s.replayRegistrations()
	routine.Go("windows-changed", h.windowsChanged)
	h.deepLinks.Ready(h.runDeepLink)
	h.endReloads(s, nil)
	routine.Go("window-rewatch", s.rewatch)
	return nil
}

func (h *Host) WindowClose(ctx context.Context) error {
	s, err := h.surface(ctx)
	if err != nil {
		return err
	}
	h.mu.Lock()
	s.ready = false
	s.closeAsked = false
	h.mu.Unlock()
	s.window.Close()
	return nil
}

// ShowWindow puts a native window on the screen without taking the front from another application, for the show of a
// framework (docs/spec/hosts.md#launch-activation). The show asks for the registered platform: a framework shows a window
// whether or not the start of the host selected one.
func ShowWindow(window platform.Window) {
	showNativeWindow(window)
	// A first show that came after the host put another window in front leaves that window in front (window_order.go).
	if front := order.shown(window); front != nil {
		front.fronts.Show()
	}
}

// showNativeWindow puts the native window on the screen through the platform; a test replaces it.
var showNativeWindow = func(window platform.Window) {
	current, err := platform.Current()
	if err != nil {
		fatalError("window show", err)
	}
	if err := current.ShowWindow(window); err != nil {
		fatalError("window show", err)
	}
}

// WindowCloseKept records that the page kept a modified tab when the window was asked to close, which ends a quit that
// asked the window (docs/spec/hosts.md#process-lifecycle).
func (h *Host) WindowCloseKept(ctx context.Context) error {
	s, err := h.surface(ctx)
	if err != nil {
		return err
	}
	h.mu.Lock()
	s.closeAsked = false
	h.mu.Unlock()
	h.quit.Cancel()
	h.cancelUpdate()
	// A request of the operating system waits for its answer; the application does not quit, so the answer is the
	// cancellation.
	mainThreadStep(system.CancelQuitRequests)
	return nil
}

// prepareWindow fits the sizes of the content and the main web view of the window. Call it on the UI thread.
func prepareWindow(win Frontend) {
	if err := system.PrepareWindow(win.NativeWindow()); err != nil {
		LogError("window prepare", err)
	}
}

// An app DOM reload replaces all plugin documents but does not end the sessions.
func (s *Surfaces) reloadSurfaceDocuments() ([]imageDetachTarget, error) {
	// The new main document registers its own sidecar receivers, and its views subscribe again.
	s.sidecarRoutes.clear()
	if s.invoke != nil {
		s.invoke(func() {
			if err := s.presentation.cancelAll(); err != nil {
				LogError("surface layout cancel", err)
			}
		})
	} else if err := s.presentation.cancelAll(); err != nil {
		LogError("surface layout cancel", err)
	}
	cancelLayout := s.reloadCancelLayout
	if cancelLayout == nil {
		cancelLayout = func() error { return system.CancelLayout(s.window.NativeWindow()) }
	}
	cancelErr := cancelLayout()
	// The workbench that owed the decision about the keyboard ended with its page, so the keys that wait for it go here, also
	// when the cancel failed (docs/spec/native-surfaces.md#keyboard-of-a-surface).
	keysPageEnded := s.reloadKeysPageEnded
	if keysPageEnded == nil {
		keysPageEnded = func() { system.KeysPageEnded(s.window.NativeWindow()) }
	}
	keysPageEnded()
	if cancelErr != nil {
		LogError("surface layout cancel", cancelErr)
		return nil, cancelErr
	}
	hideSurface := s.reloadHideSurface
	if hideSurface == nil {
		hideSurface = system.SetSurfaceHiddenHandle
	}
	closeImage := s.reloadCloseImage
	if closeImage == nil {
		closeImage = system.CloseImage
	}
	ids := make([]string, 0, len(s.views))
	var detachments []imageDetachTarget
	for id, view := range s.views {
		hideSurface(view.handle, true)
		// An element retains the view page, which would keep its process past the page.
		if s.elements.drawn {
			s.publishElement(id, SurfaceElement{})
		}
		// The record names the view that the reload ends, with its plugin and the URL of its committed document; the close clears the URL.
		fields := map[string]any{"surface": id, "plugin": "", "url": ""}
		if spec := s.viewRecords().specs[id]; spec != nil {
			fields["plugin"], fields["url"] = spec.plugin, spec.committedURL
		}
		EmitHost(LevelInfo, "host.view.reloaded", fields)
		// The reload ends the view, so the runs of its programs end with the reason process-ended, as at the end of the view process; the
		// view that the reloaded page creates runs its programs again (docs/spec/native-surfaces.md#program-runs).
		s.programs.end(id, ProgramProcessEnded)
		s.closeSurfaceDocuments(id, "documents-reloaded")
		detachments = append(detachments, s.reloadSurfaceImages(id, closeImage)...)
		ids = append(ids, id)
	}
	s.mu.Lock()
	clear(s.compositionRevisions)
	clear(s.compositions)
	clear(s.surfacePlugins)
	clear(s.surfacePrograms)
	s.mu.Unlock()
	s.surfacesClosed(ids)
	s.windowChanged()
	return detachments, nil
}

// reloadSurfaceImages captures the current supplier and image generation before closing native image regions and advancing the surface generation.
func (s *Surfaces) reloadSurfaceImages(surface string, closeImage func(unsafe.Pointer)) []imageDetachTarget {
	targets := s.images.detachments(surface)
	s.images.CloseSurface(surface, closeImage)
	s.images.BeginGeneration(surface)
	return targets
}

// newWindow runs the window creation on the UI thread in a state in which the window registry lock is released.
func (h *Host) newWindow(name, url string) *Surfaces {
	// The window is shown after the first screen is displayed (docs/spec/native-host.md#page-start). When the preparation ends, reveal shows it.
	start := h.readWindowStart()
	win := framework.NewWindow(WindowOptions{Name: name, Title: windowTitle(), URL: url, Width: startWidth, Height: startHeight, Background: start.background})
	s := NewSurfaces(win, h.sidecars)
	s.host, s.name, s.title = h, name, windowTitle()
	s.firstStart = &start
	if frames := win.Frames(); frames != nil {
		// The status of the window changes with a frame, as whether it is occluded does with the screen. A frame runs here, so
		// a window that nobody watches pays for no reading.
		frames.OnSettled(func() {
			if h.endpoint != nil && h.endpoint.Watching(s.name, "host.window") {
				s.windowChanged()
			}
		})
	}
	h.mu.Lock()
	h.windows[win.ID()] = s
	h.mu.Unlock()
	order.open(s, win.NativeWindow())
	PerformanceWindowAdd(name, s.performanceProcesses)
	routine.Go("windows-changed", h.windowsChanged)
	// The native view is placed over the DOM, so the page handles a dropped file based on the DOM element at that point.
	var dropOnce sync.Once
	place := func() {
		if !framework.MainPage() {
			return
		}
		mainThreadStep(func() {
			// A window that closed still reports a resize, as one that leaves full screen while a quit closes it does. Its
			// main web view has left the window, and a placement would fail and end the process before the quit finishes.
			if s.closed {
				return
			}
			if err := system.SetMainWebview(win.NativeWindow()); err != nil {
				fatalError("main webview identity", err)
			}
			if err := system.ConfigureMainWindow(win.NativeWindow(), s.Theme().Scheme == "dark"); err != nil {
				fatalError("main window configuration", err)
			}
			prepareWindow(win)
			// The drop view enters the window composition view, and the composition view has the size of the main web view at the time it was created. It is registered after the main web view
			// is fitted to the content area.
			dropOnce.Do(func() {
				main, err := system.MainWebview(win.NativeWindow())
				if err == nil {
					// The page interprets the content and reports errors (core.drop).
					err = system.FileDrop(main, func(payload string) {
						s.Emit("files-dropped", payload)
					})
				}
				if err != nil {
					fatalError("file drop", err)
				}
			})
		})
	}
	win.OnWindowEvent(WindowResize, place)
	// The preparation places the main web view before the first show of the window, and each resize places it again. WindowShow
	// reports only that the occlusion state of the window changed to visible, which changes neither the window nor its main web
	// view, and it does not arrive for a window that was opened while completely covered by the window of another application, so
	// when a native window exists, it is prepared right after it is created. The first window created before the application runs
	// is prepared when the application starts.
	// The window is put on the screen transparent and made opaque when the first screen is displayed. Call Show outside the UI thread.
	var revealed sync.Once
	s.elements.drawn = !framework.MainPage()
	s.prepareNative = func() {
		place()
		revealed.Do(func() {
			// The title bar keeps its initial height until the page requests the first row height. It is set before the window is visible.
			var titled error
			mainThreadStep(func() { titled = setTitlebarHeight(win, initialTitlebarHeight) })
			if titled != nil {
				LogError("window title bar", titled)
			}
			// The workbench combines the first responder with the focus of its documents in core.focus.
			var observed error
			mainThreadStep(func() {
				s.responderObservation, observed = system.ObserveResponder(win.NativeWindow(), s.responderChanged)
			})
			if observed != nil {
				fatalError("window responder", observed)
			}
			// The cursor that the application sets for the virtual key window is a value of host.window.
			mainThreadStep(func() {
				s.cursorObservation, observed = system.ObserveCursor(win.NativeWindow(), s.windowChanged)
			})
			if observed != nil {
				fatalError("window cursor", observed)
			}
			// The sheet that a panel or an alert attaches to the window is a value of host.window, so a check knows that it opened.
			mainThreadStep(func() {
				s.sheetObservation, observed = system.ObserveSheet(win.NativeWindow(), s.windowChanged)
			})
			if observed != nil {
				fatalError("window sheet", observed)
			}
			// A framework places a new window on the display of the key window of the active application, which for an application
			// that is not active is a display of another application, so the window goes to the display of the frontmost window of
			// this application before it shows (packages/native/src/platform/darwin/window_reveal.h).
			var placed error
			mainThreadStep(func() { placed = system.PlaceNewWindow(win.NativeWindow()) })
			if placed != nil {
				fatalError("window placement", placed)
			}
			if framework.MainPage() {
				var failed error
				mainThreadStep(func() { failed = system.RevealAfterLoad(win.NativeWindow()) })
				if failed != nil {
					fatalError("window reveal", failed)
				}
			}
			win.Show()
		})
	}
	if win.NativeWindow() != 0 {
		s.prepareNative()
	}
	// Tells the connections that watch host.window about changes of the window position, size, key state and occlusion state. A framework adapter reports the
	// occlusion state change as WindowShow (visible) and WindowHide (completely covered). read runs in the main-thread step of the
	// change, where the window state can be read, before the step reads the on-screen state.
	changed := func(read func()) {
		// An occluded or minimized window draws no image region (docs/spec/native-surfaces.md#image-regions).
		mainThreadStep(func() {
			read()
			// A window that closes still reports changes, and it has no state left to read.
			if win.NativeWindow() != 0 {
				if err := s.readOnScreen(); err != nil {
					LogError("window on screen", err)
				}
			}
		})
		routine.Go("image-drawing", func() {
			if err := s.sendImageDrawing(); err != nil {
				LogError("image drawing", err)
			}
		})
		s.windowChanged()
		routine.Go("windows-changed", h.windowsChanged)
	}
	for event, kind := range map[WindowEvent]string{
		WindowResize: "resize", WindowMove: "move", WindowFocus: "focus",
		WindowFocusLost: "lost_focus", WindowShow: "show", WindowHide: "hide",
	} {
		win.OnWindowEvent(event, func() {
			if kind != "resize" {
				RecordWindowEvent(s.name, kind)
				changed(func() {})
				return
			}
			// The listener runs outside the main thread, so the resize is recorded in the main-thread step of the change, which reads
			// the content size of the window. A window that closed has no content and records no size.
			changed(func() {
				width, height, err := system.WindowContentSize(win.NativeWindow())
				RecordWindowResize(s.name, width, height, err == nil)
			})
		})
	}
	// The page reads state that no event announces, such as the registry index, when its window becomes active
	// (docs/spec/installation.md).
	win.OnWindowEvent(WindowFocus, func() {
		RecordWindowEvent(s.name, "window-active")
		s.Emit("window-active")
	})
	// A frame of the earlier backing scale is refused, so each supplier draws at the new raster when the window changes display.
	win.OnWindowEvent(WindowScaleChanged, func() {
		RecordWindowEvent(s.name, "scale_factor_changed")
		routine.Go("image-rasters", func() {
			if err := s.refreshImageRasters(); err != nil {
				LogError("image rasters", err)
			}
		})
	})
	// The framework loads the page again after the WebContent process ends; the host writes the end as an error line
	// (docs/spec/diagnostics.md).
	win.OnWindowEvent(WindowWorkbenchEnded, func() {
		RecordWindowEvent(s.name, "web_process_ended")
		if place, text, reported := PageProcessEnded(s.name, h.quit.Active()); reported {
			LogError(place, text)
		}
		// The workbench ended with the process of its page, so what the page owed ends now (endPage), and so do the waits for
		// that page: a reload that waits for its ready report and a presented wait.
		h.endPage(s, pageEndedEnd)
		s.pageProcessEnded()
	})
	win.OnWindowEvent(WindowWorkbenchCommitted, func() {
		RecordWindowEvent(s.name, "navigation_committed")
	})
	win.OnClosing(func() bool {
		h.mu.Lock()
		ready := s.ready
		quit := false
		if ready {
			s.closeAsked = true
		} else {
			quit = h.removeWindowRecords(s, win.ID())
		}
		h.mu.Unlock()
		if ready {
			RecordWindowEvent(s.name, "close_requested")
			s.Emit("project-close-request")
			return true
		}
		RecordWindowEvent(s.name, "closed")
		s.close()
		s.endWindow()
		// endWindow ends a reload that waits for the new page, with the host calls that it waited for.
		h.relay.Abandon(func(t relayTarget) bool { return t.owner == s })
		h.notifyWorkspace()
		routine.Go("windows-changed", h.windowsChanged)
		if quit {
			QuitWithCause("last-window-closed", HostQuitSource("last-window-closed"), func() { routine.Go("quit", framework.Quit) })
		}
		return false
	})
	return s
}

// windowOpen tells whether a window of the name is open: its records stand until it closes (docs/spec/plugins.md#services).
func (h *Host) windowOpen(name string) bool {
	h.mu.Lock()
	defer h.mu.Unlock()
	for _, s := range h.windows {
		if s.name == name {
			return true
		}
	}
	return false
}

// removeWindowRecords removes the records of the window id of s that closes and reports whether the application quits: it quits when
// the closed window was the last one, so the application never stays without a window (docs/spec/hosts.md#process-lifecycle). A window
// that its page kept (windowCloseKept) does not close and is not removed. The caller holds h.mu.
func (h *Host) removeWindowRecords(s *Surfaces, id uint) bool {
	delete(h.windows, id)
	order.closed(s)
	PerformanceWindowRemove(s.name)
	for project := range s.projects {
		delete(h.owners, project)
	}
	return len(h.windows) == 0
}

// quitEventType is the type of the event that the application handles now, which names a quit of the menu or a key
// equivalent; -1 when the platform cannot be read. A framework runs the item of a menu on a goroutine of its own (the click of a Wails
// menu item), and the current event is read only on the main thread, so the read is a step of the main thread.
func quitEventType() int {
	current, err := platform.Current()
	if err != nil {
		fmt.Fprintf(os.Stderr, "exit request: the current event cannot be read: %v\n", err)
		return -1
	}
	kind := -1
	mainThreadStep(func() { kind = current.QuitEventType() })
	return kind
}

// shouldQuit answers the quit request of the framework. A quit that no ready window holds begins the quit stop of the sidecars
// and is refused until that stop ends; the host then asks for the quit again, which the ended stop accepts without a second
// record, and a request while the stop runs is the second quit of the stop (docs/spec/hosts.md#process-lifecycle).
func (h *Host) shouldQuit() bool {
	if h.sidecars.QuitStopEnded() {
		return true
	}
	RecordAppEvent("exit_requested")
	h.mu.Lock()
	windows := make([]*Surfaces, 0, len(h.windows))
	unready := make([]*Surfaces, 0)
	for _, s := range h.windows {
		if s.ready {
			s.closeAsked = true
			windows = append(windows, s)
		} else {
			unready = append(unready, s)
		}
	}
	held, ready := len(h.windows), len(windows)
	quitNow := h.quit.BeginRequest(len(windows))
	h.mu.Unlock()
	EmitExitRequest(held, ready, quitEventType)
	for _, s := range windows {
		s.Emit("project-close-request")
	}
	if len(windows) > 0 {
		for _, s := range unready {
			s.window.Close()
		}
	}
	if !quitNow {
		return false
	}
	// The quit keeps each persistent service and its sessions for the application that starts next
	// (docs/spec/persistent-services.md#service-transport).
	return h.sidecars.QuitStop(func() { routine.Go("quit", framework.Quit) })
}

// Chrome is the window values that the page uses to draw the first row. Controls is the region that the window buttons occupy and
// Row is the title bar height (pt). When there is no title bar, as in full screen, Row is 0.
type Chrome struct {
	Controls Rect    `json:"controls"`
	Row      float64 `json:"row"`
}

// WindowChrome returns the window button region and the title bar height. The page leaves room for the buttons in the first row and,
// when the title bar differs from the row, prepares a layout that contains the row (docs/spec/native-surfaces.md#title-bar-height).
func (s *Surfaces) WindowChrome() (Chrome, error) {
	controls, err := s.WindowControls()
	if err != nil {
		return Chrome{}, err
	}
	win, ok := s.window, s.window != nil
	if !ok {
		return Chrome{}, errNoWindow
	}
	var row float64
	var rowErr error
	mainThreadStep(func() { row, rowErr = titlebarHeight(win) })
	if rowErr != nil {
		return Chrome{}, rowErr
	}
	return Chrome{Controls: controls, Row: row}, nil
}

// initialTitlebarHeight is the title bar height (pt) set when a window is created. It is the declared chrome metric chrome-h, the height
// of the first row at frame text scale 1 (packages/workbench/workbench.json).
var initialTitlebarHeight = declaredChromeMetric("chrome-h")

// titlebarRowHeight is the declared chrome metric chrome-row-h (pt): the first row grows from it with the frame text scale.
var titlebarRowHeight = declaredChromeMetric("chrome-row-h")

// ValidateTitlebarHeight checks the title bar height (pt) that a surface preparation carries. The first row is between 38pt and 108pt at frame text scale 3.
// AppKit uses a value of 0 or less to mean that there is no custom height, so such a value is also outside this range.
func ValidateTitlebarHeight(height float64) error {
	if math.IsNaN(height) || height < 32 || height > 200 {
		return errors.New("title bar height must be a finite number from 32 through 200 points")
	}
	return nil
}

// titlebarChrome sets the title bar of the window to height (pt) and returns the window button region and title bar height after that and the function that restores the previous height.
// A surface preparation calls it on the UI thread inside the layout transaction of the window, so the new height goes to the screen together with the commit of that transaction.
// A full screen window does not change the height, returns Row 0, and has nothing to restore.
func titlebarChrome(window Frontend, height float64) (Chrome, func() error, error) {
	previous, err := titlebarHeight(window)
	if err != nil {
		return Chrome{}, nil, err
	}
	restore := func() error {
		if previous <= 0 {
			return nil
		}
		return setTitlebarHeight(window, previous)
	}
	if err := setTitlebarHeight(window, height); err != nil {
		return Chrome{}, nil, err
	}
	controls, err := windowControls(window)
	if err != nil {
		return Chrome{}, restore, err
	}
	row, err := titlebarHeight(window)
	if err != nil {
		return Chrome{}, restore, err
	}
	return Chrome{Controls: controls, Row: row}, restore, nil
}

// The title bar of a window is the title bar of its framework when the framework draws the window buttons itself, and the title bar of
// the operating system layer otherwise, which leaves the buttons to the system (docs/spec/hosts.md#window-buttons). Each runs on the UI
// thread.

// titlebarHeight returns the title bar height (pt) of window.
func titlebarHeight(window Frontend) (float64, error) {
	if buttons := framework.WindowButtons(); buttons != nil {
		return buttons.TitlebarHeight(window), nil
	}
	return system.TitlebarHeight(window.NativeWindow())
}

// setTitlebarHeight sets the title bar of window to height (pt). A framework that draws the buttons takes only a height that the
// operating system layer would take, so both refuse the same heights.
func setTitlebarHeight(window Frontend, height float64) error {
	if buttons := framework.WindowButtons(); buttons != nil {
		if err := ValidateTitlebarHeight(height); err != nil {
			return err
		}
		buttons.SetTitlebarHeight(window, height)
		return nil
	}
	return system.SetTitlebarHeight(window.NativeWindow(), height)
}

// windowControls returns the region that the window buttons of window occupy in page coordinates.
func windowControls(window Frontend) (Rect, error) {
	if buttons := framework.WindowButtons(); buttons != nil {
		return buttons.WindowControls(window), nil
	}
	controls, err := system.WindowControls(window.NativeWindow())
	return Rect(controls), err
}

// StartTitlebarHeight is the height (pt) of the first row that the first draw of the page will show. It is round(max(chrome-h, chrome-row-h ×
// textSize)) for the common setting textSize, and chrome-h when the setting is missing (docs/spec/native-surfaces.md#title-bar-height). textSize is exclusive to the common settings, so
// the page draws the first row with the same value.
func StartTitlebarHeight(common Record) (float64, error) {
	value, has := common["textSize"]
	if !has {
		return initialTitlebarHeight, nil
	}
	factor, ok := value.(float64)
	if !ok {
		return 0, fmt.Errorf("common setting textSize must be a number, not %s", jsonKind(value))
	}
	if factor < 0.5 || factor > 3 {
		return 0, errors.New("common setting textSize must be from 0.5 through 3")
	}
	return math.Round(math.Max(initialTitlebarHeight, titlebarRowHeight*factor)), nil
}

// startTitlebar sets the title bar of the window to the first row height of the common settings before it answers the start document. A new window that is not visible yet
// is set immediately, and a window that shows the previous page is set inside the start transaction of the new ticket and committed together with the first display of the new page
// (docs/spec/native-surfaces.md#title-bar-height). A full screen window does not change the height.
func (s *Surfaces) startTitlebar(common Record) error {
	height, err := StartTitlebarHeight(common)
	if err != nil {
		return err
	}
	win, ok := s.window, s.window != nil
	if !ok {
		return errNoWindow
	}
	// A window without a main page has no first row to wait for: a window that shows no frame yet takes the row at once
	// (startWorkbenchTitlebar), and the workbench gives each later row with its layout. A quit closes the last window while its start
	// runs, and the close ends the window on the main thread, so the step of a start that comes after it leaves the native window
	// alone and names no window.
	if s.elements.drawn {
		var set error
		mainThreadStep(func() {
			if s.closed {
				set = ErrNoStartWindow
				return
			}
			set = setTitlebarHeight(win, height)
		})
		return set
	}
	done := make(chan error, 1)
	mainThreadStep(func() {
		if s.closed {
			done <- ErrNoStartWindow
			return
		}
		s.lastPreparation++
		if began := system.StartPageTitlebar(win.NativeWindow(), s.lastPreparation, height, func(failure error) { done <- failure }); began != nil {
			done <- began
		}
	})
	return <-done
}

// startWorkbenchTitlebar is the title bar step of the start of a workbench without a main page. A window that shows no frame yet takes
// the row of the common settings at once (startTitlebar). A window that shows the last frame of its previous workbench (shown) keeps
// the title bar of that frame, which it holds until the first screen of the new workbench: the row of that screen goes to the window
// with its layout, as each later row does, since the frame held may show another row than the settings, as when another window
// changed them and the previous workbench did not draw that change. The setting is checked either way.
func (s *Surfaces) startWorkbenchTitlebar(common Record, shown bool) error {
	if !shown {
		return s.startTitlebar(common)
	}
	_, err := StartTitlebarHeight(common)
	return err
}

// WindowControls returns the region that the window buttons occupy in page coordinates. The page leaves
// that much room in the first row. An empty region means that the window does not draw buttons.
func (s *Surfaces) WindowControls() (Rect, error) {
	win, ok := s.window, s.window != nil
	if !ok {
		return Rect{}, errNoWindow
	}
	var at Rect
	var err error
	mainThreadStep(func() {
		at, err = windowControls(win)
	})
	return at, err
}

// close cleans up the native views, the input watch and the sidecar surfaces of a window when the window closes.
func (s *Surfaces) close() {
	// A window that ends keeps no tab, so a removal that asked it is allowed.
	s.host.removals.Abandon(s.name)
	s.host.endProjectActivities(s)
	// The runs of the programs of the window end with the reason window-closed (docs/spec/native-surfaces.md#program-runs).
	s.programs.endAll(ProgramWindowClosed)
	// The file watches of the window end with it (docs/spec/native-surfaces.md#file-watches).
	s.files.endAll()
	mainThreadStep(func() {
		s.closed = true
		// The close cancels the layouts of the window in its own step, while the framework still holds the window: a work queued for a
		// later turn would name a window that the framework may have released, and the address of that window can then belong to a
		// later window, whose transaction the work would cancel (docs/spec/native-surfaces.md#layout-transaction).
		if err := s.cancelAllLayoutPresentations(s.window.NativeWindow()); err != nil {
			LogError("surface layout cancel", err)
		}
		// The close ends the observation and not the window: the framework closes and releases the window after this step.
		system.EndResponderObservation(s.responderObservation)
		s.responderObservation = nil
		system.EndCursorObservation(s.cursorObservation)
		s.cursorObservation = nil
		system.EndSheetObservation(s.sheetObservation)
		s.sheetObservation = nil
		if s.dialogHold != nil {
			system.ReleaseDialogs(s.dialogHold)
			s.dialogHold = nil
		}
		if s.monitor != 0 {
			system.UnwatchInput(s.monitor)
		}
		for _, view := range nativeViews {
			if view.owner == s {
				view.Close()
			}
		}
		// A logical surface is in s.views and not in nativeViews. A surface holds the main web view, so unless it is closed, the main
		// web view and its web content process remain.
		handles := make(map[string]unsafe.Pointer, len(s.views))
		views := make(map[unsafe.Pointer]*nativeWebview, len(s.views))
		for id, view := range s.views {
			handles[id] = view.handle
			views[view.handle] = view
			// A view of the surface ends with its window (docs/spec/logging.md#principles).
			s.viewRecords().recordEnd(id, "window-closed")
			// An element retains the surface host and the web view of the view page, so it leaves before they close and hands
			// them back after the frame that the closed window can no longer present.
			if s.elements.drawn {
				s.publishElement(id, SurfaceElement{})
			}
		}
		err := CloseWindowSurfaces(handles, s.documents, s.streams, s.images, func(native WindowNative) error {
			switch native.Kind {
			case WindowNativeDocument:
				system.CloseDocument(native.Handle)
			case WindowNativeImage:
				system.CloseImage(native.Handle)
			default:
				views[native.Handle].Close()
			}
			return nil
		})
		if err != nil {
			LogError("window close", err)
		}
		clear(s.views)
		clear(s.named)
		for _, shape := range s.shapes {
			shape.destroy()
		}
		s.closeTopLayer()
		s.closePageLayer()
	})
	routine.Go("sidecars-close-owner", func() { s.sidecars.CloseOwner(s) })
	// The window closed, so the producer of every watch of it ended (docs/spec/exposure.md#methods), and the dialogs that it
	// asked for end as cancelled.
	if s.host.endpoint != nil {
		s.host.endpoint.ProducerEnded(s.name, "", "window-closed")
	}
	if s.host.dialogs != nil {
		s.host.dialogs.Watched(s.name, false)
	}
}
