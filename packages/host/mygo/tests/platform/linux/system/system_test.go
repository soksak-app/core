//go:build linux

// Package system_test holds the tests of the mygo framework adapter that hold only on Linux: they drag files to a window through GTK
// and run the application from an application folder (docs/spec/installation.md#application-forms).
package system_test

import (
	"bufio"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/url"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"
	"sync"
	"syscall"
	"testing"
	"unsafe"

	"github.com/ebitengine/purego"
	"github.com/egoist/mygo"
	"github.com/fsnotify/fsnotify"

	host "github.com/soksak-app/core/packages/host/go/src"
	adapter "github.com/soksak-app/core/packages/host/mygo/src"
	"github.com/soksak-app/core/packages/host/mygo/tests/support"
	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// systemHelper names the child process that runs the application with a workbench that acts on its window as the step of
// systemStep says; its value is the configuration directory.
const systemHelper = "SOKSAK_MYGO_SYSTEM_HELPER"

// systemStep names the step of the child process of systemHelper.
const systemStep = "SOKSAK_MYGO_SYSTEM_STEP"

// updateFolder is the environment variable of the child process that names the staged application folder of the update step.
const updateFolder = "SOKSAK_MYGO_UPDATE_FOLDER"

// steps holds what the workbench of the child process does with its first window, by the value of systemStep.
var steps = map[string]func(w *systemWorkbench, window host.Frontend){
	"notifications": func(w *systemWorkbench, window host.Frontend) {
		w.windowReady(window)
		// The event of the notification service for a click on the notification of a surface of the window.
		host.HandleNotificationEvent(w.host, `{"type":"activated","identifier":"[\"main\",\"surface\"]"}`)
	},
	"update": func(w *systemWorkbench, window host.Frontend) {
		w.windowReady(window)
		// The application takes a quit once it published its endpoint, which fsnotify reports as an entry of the configuration
		// directory.
		if err := awaitEndpoint(os.Getenv(systemHelper)); err != nil {
			fmt.Println("the endpoint did not appear:", err)
			return
		}
		context := host.WithFrontend(context.Background(), window)
		state, err := w.host.AppUpdateState(context)
		if err != nil || state.Available == nil {
			fmt.Println("no candidate:", state, err)
			return
		}
		fmt.Println("candidate", state.Available.Version)
		request, err := json.Marshal(host.AppUpdateApplyRequest{Bundle: os.Getenv(updateFolder)})
		if err == nil {
			err = w.host.AppUpdateApply(context, request)
		}
		if err != nil {
			fmt.Println("the update failed:", err)
		}
	},
}

// TestMain runs the application of the framework on the main thread and the tests in it; the child process of systemHelper runs
// runSystemHelper instead.
func TestMain(m *testing.M) {
	support.Main(m, map[string]func(){systemHelper: runSystemHelper}, func() {})
}

// runSystemHelper runs the application of the framework adapter with the workbench of the step.
func runSystemHelper() {
	assets := support.FixtureFrontend()
	mygo.App.SetActivationPolicy(mygo.ActivationPolicyProhibited)
	workbench := &systemWorkbench{step: steps[os.Getenv(systemStep)]}
	if err := adapter.Run(assets, host.Options{ConfigDir: os.Getenv(systemHelper)}, workbench); err != nil {
		fmt.Fprintln(os.Stderr, "the application failed:", err)
		os.Exit(1)
	}
}

// systemWorkbench is the fixture workbench of the child process: it runs its step once and writes each event it receives to the
// standard output.
type systemWorkbench struct {
	support.SceneWorkbench
	host    *host.Host
	step    func(w *systemWorkbench, window host.Frontend)
	stepped sync.Once
}

func (w *systemWorkbench) Prepared(h *host.Host) { w.host = h }

func (w *systemWorkbench) Shown(window host.Frontend) {
	w.stepped.Do(func() { go w.step(w, window) })
}

func (w *systemWorkbench) Emit(window host.Frontend, name string, data ...any) {
	text, err := json.Marshal(data)
	if err != nil {
		text = []byte(err.Error())
	}
	fmt.Println("event", window.Name(), name, string(text))
	// A ready workbench closes its window on the close request, and the quit waits for that.
	if name == "project-close-request" {
		go w.host.WindowClose(host.WithFrontend(context.Background(), window))
	}
}

// windowReady says that the workbench of window declared its commands.
func (w *systemWorkbench) windowReady(window host.Frontend) {
	if err := w.host.WindowReady(host.WithFrontend(context.Background(), window)); err != nil {
		fmt.Println("the window is not ready:", err)
	}
}

// awaitEndpoint returns once endpoint.json is an entry of the configuration directory config. fsnotify reports each change of an
// entry of the directory, and the watch starts before the first look, so no change between the look and the wait is lost.
func awaitEndpoint(config string) error {
	watcher, err := fsnotify.NewWatcher()
	if err != nil {
		return err
	}
	defer watcher.Close()
	if err := watcher.Add(config); err != nil {
		return err
	}
	endpoint := filepath.Join(config, "endpoint.json")
	for {
		if _, err := os.Stat(endpoint); err == nil {
			return nil
		} else if !errors.Is(err, os.ErrNotExist) {
			return err
		}
		select {
		case _, open := <-watcher.Events:
			if !open {
				return fmt.Errorf("the watch of %s ended", config)
			}
		case err := <-watcher.Errors:
			return err
		}
	}
}

// applicationFolder returns the executable of an application folder `soksak` that holds a copy of this test binary as `sok-mygo`,
// the file `version` and the sok of the setup, and the HOME entry of the environment of the child application, a folder of the test
// without an agent folder (support.InstallSetupSok).
func applicationFolder(t *testing.T) (executable, home string) {
	t.Helper()
	binary, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	folder := filepath.Join(t.TempDir(), "soksak")
	if err := os.Mkdir(folder, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(folder, "version"), []byte("0.0.0\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	executable = filepath.Join(folder, "sok-mygo")
	if err := support.CopyExecutable(binary, executable); err != nil {
		t.Fatal(err)
	}
	home = t.TempDir()
	if err := support.InstallSetupSok(folder, home); err != nil {
		t.Fatal(err)
	}
	return executable, "HOME=" + home
}

// running is a child process of systemHelper and the lines of its standard output.
type running struct {
	child  *exec.Cmd
	config string
	lines  chan string
	seen   []string
	ended  chan error
}

// startStep starts executable, the executable of an application folder of applicationFolder, with the workbench of step, the
// configuration directory config, the HOME entry home and the environment of env.
func startStep(t *testing.T, step, config, executable, home string, env ...string) *running {
	t.Helper()
	child := exec.Command(executable)
	child.Env = append(append(os.Environ(), systemHelper+"="+config, systemStep+"="+step, home), append(support.ChildTemporary(t), env...)...)
	child.Stderr = os.Stderr
	output, err := child.StdoutPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err := child.Start(); err != nil {
		t.Fatal(err)
	}
	run := &running{child: child, config: config, lines: make(chan string, 64), ended: make(chan error, 1)}
	go func() {
		for scanner := bufio.NewScanner(output); scanner.Scan(); {
			run.lines <- scanner.Text()
		}
		run.ended <- child.Wait()
		close(run.lines)
	}()
	t.Cleanup(func() { child.Process.Kill() })
	return run
}

// expect returns the first line of the standard output that holds text. The lines arrive in the order of the goroutines of the
// host, so a line that an earlier expect passed still counts.
func (r *running) expect(t *testing.T, text string) string {
	t.Helper()
	if index := slices.IndexFunc(r.seen, func(line string) bool { return strings.Contains(line, text) }); index >= 0 {
		return r.seen[index]
	}
	// An application that neither writes the line nor ends leaves the check to the limit of its runner.
	for line := range r.lines {
		r.seen = append(r.seen, line)
		if strings.Contains(line, text) {
			return line
		}
	}
	t.Fatalf("the application ended before it wrote %q, after %q\n%s", text, r.seen, support.Logged(r.config))
	return ""
}

// finished waits for the end of an application that quits by itself and returns its event log.
func (r *running) finished(t *testing.T) string {
	t.Helper()
	// An application that does not end leaves the check to the limit of its runner.
	for line := range r.lines {
		r.seen = append(r.seen, line)
	}
	if failure := <-r.ended; failure != nil {
		t.Fatalf("the application ended with %v, after %q\n%s", failure, r.seen, support.Logged(r.config))
	}
	return r.events(t)
}

// quit ends the application with a signal and returns its event log.
func (r *running) quit(t *testing.T) string {
	t.Helper()
	// The application takes a quit once it published its endpoint.
	support.Wait(t, "endpoint.json", func() bool {
		_, err := os.Stat(filepath.Join(r.config, "endpoint.json"))
		return err == nil
	}, support.Changes(t, r.config))
	if err := r.child.Process.Signal(syscall.SIGTERM); err != nil {
		t.Fatal(err)
	}
	return r.finished(t)
}

// events returns the event log of the application.
func (r *running) events(t *testing.T) string {
	t.Helper()
	records, err := filepath.Glob(filepath.Join(r.config, "logs", "host-*.jsonl"))
	if err != nil || len(records) == 0 {
		t.Fatalf("the application log has no event file: %v, %v", records, err)
	}
	var log strings.Builder
	for _, file := range records {
		data, err := os.ReadFile(file)
		if err != nil {
			t.Fatal(err)
		}
		log.Write(data)
	}
	return log.String()
}

// The GTK functions of the drag of a test. The adapter installs the handoffs of the main-thread protocol, so each function that
// RegisterFuncHandoff registers runs on the main thread, and each callback that GTK enters there runs on the worker, the main thread
// of mygo (mygo.RunOnMain).
var (
	gtkLoaded                       sync.Once
	gtkLoadFailure                  error
	gtkWindowNew                    func(kind int32) uintptr
	gtkEventBoxNew                  func() uintptr
	gtkContainerAdd                 func(container, widget uintptr)
	gtkContainerGetChildren         func(container uintptr) uintptr
	gtkContainerGetType             func() uintptr
	gtkWindowMove                   func(window uintptr, x, y int32)
	gtkWindowSetDefaultSize         func(window uintptr, width, height int32)
	gtkWidgetShowAll                func(widget uintptr)
	gtkWidgetDestroy                func(widget uintptr)
	gtkWidgetGetWindow              func(widget uintptr) uintptr
	gtkWidgetTranslateCoordinates   func(widget, destination uintptr, x, y int32, rootX, rootY *int32) bool
	gtkWidgetGetToplevel            func(widget uintptr) uintptr
	gtkDragDestGetTargetList        func(widget uintptr) uintptr
	gtkDragBeginWithCoordinates     func(widget, targets uintptr, actions, button int32, event uintptr, x, y int32) uintptr
	gtkTargetListNew                func(targets uintptr, count uint32) uintptr
	gtkTargetListAddURITargets      func(list uintptr, info uint32)
	gtkTargetListUnref              func(list uintptr)
	gtkSelectionDataSetURIs         func(data uintptr, uris **byte) bool
	gdkWindowGetOrigin              func(window uintptr, x, y *int32) int32
	gdkWindowGetDisplay             func(window uintptr) uintptr
	gdkDisplayGetDefaultSeat        func(display uintptr) uintptr
	gdkSeatGetPointer               func(seat uintptr) uintptr
	gdkEventNew                     func(kind int32) unsafe.Pointer
	gdkEventSetDevice               func(event unsafe.Pointer, device uintptr)
	gdkEventPut                     func(event unsafe.Pointer)
	gdkEventFree                    func(event unsafe.Pointer)
	gdkDragContextGetSelectedAction func(context uintptr) int32
	gListFree                       func(list uintptr)
	gListLength                     func(list uintptr) uint32
	gListNthData                    func(list uintptr, index uint32) uintptr
	gObjectRef                      func(object uintptr) uintptr
	gTypeCheckInstanceIsA           func(instance, kind uintptr) bool
	gSignalConnectData              func(instance uintptr, signal string, handler, data, destroy uintptr, flags int32) uint64
)

// The values of GTK and GDK that the drag uses.
const (
	gtkWindowToplevel = 0
	gdkActionCopy     = 1 << 1
	gdkMotionNotify   = 3
	gdkButtonRelease  = 7
	gdkButton1Mask    = 1 << 8
)

// loadGTK binds the functions of the drag.
func loadGTK() error {
	gtkLoaded.Do(func() {
		libraries := map[string]uintptr{}
		for _, name := range []string{"libgtk-3.so.0", "libgdk-3.so.0", "libgobject-2.0.so.0", "libglib-2.0.so.0"} {
			handle, err := purego.Dlopen(name, purego.RTLD_NOW|purego.RTLD_GLOBAL)
			if err != nil {
				gtkLoadFailure = fmt.Errorf("load %s: %w", name, err)
				return
			}
			libraries[name] = handle
		}
		bind := func(fptr any, library, name string) {
			address, err := purego.Dlsym(libraries[library], name)
			if err != nil {
				gtkLoadFailure = errors.Join(gtkLoadFailure, fmt.Errorf("%s: %w", name, err))
				return
			}
			purego.RegisterFuncHandoff(fptr, address)
		}
		gtk, gdk, gobject, glib := "libgtk-3.so.0", "libgdk-3.so.0", "libgobject-2.0.so.0", "libglib-2.0.so.0"
		bind(&gtkWindowNew, gtk, "gtk_window_new")
		bind(&gtkEventBoxNew, gtk, "gtk_event_box_new")
		bind(&gtkContainerAdd, gtk, "gtk_container_add")
		bind(&gtkContainerGetChildren, gtk, "gtk_container_get_children")
		bind(&gtkContainerGetType, gtk, "gtk_container_get_type")
		bind(&gtkWindowMove, gtk, "gtk_window_move")
		bind(&gtkWindowSetDefaultSize, gtk, "gtk_window_set_default_size")
		bind(&gtkWidgetShowAll, gtk, "gtk_widget_show_all")
		bind(&gtkWidgetDestroy, gtk, "gtk_widget_destroy")
		bind(&gtkWidgetGetWindow, gtk, "gtk_widget_get_window")
		bind(&gtkWidgetTranslateCoordinates, gtk, "gtk_widget_translate_coordinates")
		bind(&gtkWidgetGetToplevel, gtk, "gtk_widget_get_toplevel")
		bind(&gtkDragDestGetTargetList, gtk, "gtk_drag_dest_get_target_list")
		bind(&gtkDragBeginWithCoordinates, gtk, "gtk_drag_begin_with_coordinates")
		bind(&gtkTargetListNew, gtk, "gtk_target_list_new")
		bind(&gtkTargetListAddURITargets, gtk, "gtk_target_list_add_uri_targets")
		bind(&gtkTargetListUnref, gtk, "gtk_target_list_unref")
		bind(&gtkSelectionDataSetURIs, gtk, "gtk_selection_data_set_uris")
		bind(&gdkWindowGetOrigin, gdk, "gdk_window_get_origin")
		bind(&gdkWindowGetDisplay, gdk, "gdk_window_get_display")
		bind(&gdkDisplayGetDefaultSeat, gdk, "gdk_display_get_default_seat")
		bind(&gdkSeatGetPointer, gdk, "gdk_seat_get_pointer")
		bind(&gdkEventNew, gdk, "gdk_event_new")
		bind(&gdkEventSetDevice, gdk, "gdk_event_set_device")
		bind(&gdkEventPut, gdk, "gdk_event_put")
		bind(&gdkEventFree, gdk, "gdk_event_free")
		bind(&gdkDragContextGetSelectedAction, gdk, "gdk_drag_context_get_selected_action")
		bind(&gListFree, glib, "g_list_free")
		bind(&gListLength, glib, "g_list_length")
		bind(&gListNthData, glib, "g_list_nth_data")
		bind(&gObjectRef, gobject, "g_object_ref")
		bind(&gTypeCheckInstanceIsA, gobject, "g_type_check_instance_is_a")
		bind(&gSignalConnectData, gobject, "g_signal_connect_data")
	})
	return gtkLoadFailure
}

// dropTarget is the widget under window that takes the drags of files, the widget of the native UI of a mygo window.
func dropTarget(window uintptr) uintptr {
	if gtkDragDestGetTargetList(window) != 0 {
		return window
	}
	if !gTypeCheckInstanceIsA(window, gtkContainerGetType()) {
		return 0
	}
	children := gtkContainerGetChildren(window)
	defer gListFree(children)
	for index := range gListLength(children) {
		if found := dropTarget(gListNthData(children, index)); found != 0 {
			return found
		}
	}
	return 0
}

// The GdkEventMotion and GdkEventButton fields that the drag sets, at their offsets on the 64-bit architectures of the Linux layer:
// window at 8, time at 20, state at 48, button at 52 and the root point at 64 and 72.
func setPointerEvent(base unsafe.Pointer, window uintptr, kind int32, x, y float64) {
	*(*uintptr)(unsafe.Add(base, 8)) = gObjectRef(window)
	*(*uint32)(unsafe.Add(base, 48)) = gdkButton1Mask
	if kind == gdkButtonRelease {
		*(*uint32)(unsafe.Add(base, 52)) = 1
	}
	*(*float64)(unsafe.Add(base, 64)) = x
	*(*float64)(unsafe.Add(base, 72)) = y
}

// pointerEvent puts a pointer event at the screen point (x, y) in the event queue of GDK, as GDK puts an event that it read from the
// X server; GDK gives the events of the pointer of a drag to the drag before GTK sees them. Call it on the main thread of mygo.
func pointerEvent(source uintptr, kind int32, x, y float64) {
	surface := gtkWidgetGetWindow(source)
	event := gdkEventNew(kind)
	setPointerEvent(event, surface, kind, x, y)
	gdkEventSetDevice(event, gdkSeatGetPointer(gdkDisplayGetDefaultSeat(gdkWindowGetDisplay(surface))))
	gdkEventPut(event)
	gdkEventFree(event)
}

// dragSource is a GTK window of the test with an event box that gives the file URIs of a drag.
type dragSource struct {
	window, box uintptr
	uris        []*byte
	answered    chan struct{}
	ended       chan struct{}
}

// The callbacks of the drag source: the data of the drag, the answer of the destination and the end of the drag.
var (
	dragCallbacks                sync.Once
	dataGetCallback, endCallback uintptr
	actionCallback               uintptr
	activeSource                 *dragSource
)

// drop drags the file paths from a GTK window of the test to the point (x, y) of the widget of the native UI of window and drops them
// there, as a file manager does. It returns once the drag ended.
func drop(t *testing.T, window *adapter.Frontend, x, y int32, paths ...string) {
	t.Helper()
	if err := loadGTK(); err != nil {
		t.Fatal(err)
	}
	dragCallbacks.Do(func() {
		dataGetCallback = purego.NewCallback(func(widget, context, data uintptr, info, time uint32, user uintptr) {
			gtkSelectionDataSetURIs(data, &activeSource.uris[0])
		})
		endCallback = purego.NewCallback(func(widget, context, user uintptr) { close(activeSource.ended) })
		actionCallback = purego.NewCallback(func(context uintptr, action int32, user uintptr) {
			if action == gdkActionCopy {
				select {
				case <-activeSource.answered:
				default:
					close(activeSource.answered)
				}
			}
		})
	})
	source := &dragSource{answered: make(chan struct{}), ended: make(chan struct{})}
	for _, path := range paths {
		address := url.URL{Scheme: "file", Path: path}
		source.uris = append(source.uris, &append([]byte(address.String()), 0)[0])
	}
	source.uris = append(source.uris, nil)
	activeSource = source
	var rootX, rootY float64
	var failure error
	mygo.RunOnMain(func() {
		target := dropTarget(uintptr(window.NativeWindow()))
		if target == 0 {
			failure = errors.New("the window has no widget that takes a drag of files")
			return
		}
		toplevel := gtkWidgetGetToplevel(target)
		var inX, inY, originX, originY int32
		if !gtkWidgetTranslateCoordinates(target, toplevel, x, y, &inX, &inY) {
			failure = errors.New("the widget of the native UI is not realized in its window")
			return
		}
		gdkWindowGetOrigin(gtkWidgetGetWindow(toplevel), &originX, &originY)
		rootX, rootY = float64(originX+inX), float64(originY+inY)
		source.window = gtkWindowNew(gtkWindowToplevel)
		gtkWindowMove(source.window, 600, 0)
		gtkWindowSetDefaultSize(source.window, 100, 100)
		source.box = gtkEventBoxNew()
		gtkContainerAdd(source.window, source.box)
		gSignalConnectData(source.box, "drag-data-get", dataGetCallback, 0, 0, 0)
		gSignalConnectData(source.box, "drag-end", endCallback, 0, 0, 0)
		gtkWidgetShowAll(source.window)
		targets := gtkTargetListNew(0, 0)
		gtkTargetListAddURITargets(targets, 0)
		context := gtkDragBeginWithCoordinates(source.box, targets, gdkActionCopy, 1, 0, 650, 50)
		gtkTargetListUnref(targets)
		if context == 0 {
			failure = errors.New("GTK started no drag")
			return
		}
		gSignalConnectData(context, "action-changed", actionCallback, 0, 0, 0)
		pointerEvent(source.box, gdkMotionNotify, rootX, rootY)
	})
	if failure != nil {
		t.Fatal(failure)
	}
	t.Cleanup(func() { mygo.RunOnMain(func() { gtkWidgetDestroy(source.window) }) })
	// The window answers the motion of a drag of files with the action copy, and a drop before that answer is no drop.
	support.Wait(t, "the answer copy of the window to the drag", closed(source.answered), support.OnClosed(source.answered))
	mygo.RunOnMain(func() { pointerEvent(source.box, gdkButtonRelease, rootX, rootY) })
	support.Wait(t, "the end of the drag", closed(source.ended), support.OnClosed(source.ended))
}

// closed answers whether ended is closed, without waiting.
func closed(ended <-chan struct{}) func() bool {
	return func() bool {
		select {
		case <-ended:
			return true
		default:
			return false
		}
	}
}

// contract: mygo.system.file-drop-reaches-the-workbench
func TestAFileDroppedOnAWindowReachesItsWorkbenchAsTheTextOfTheFileDropView(t *testing.T) {
	_, workbench, window := support.Open(t, "drop")
	// XDND sends the drag only to a window that is on the screen, and the framework puts a window there only when the host shows it.
	window.Show()
	support.Wait(t, "the show", window.Window().IsVisible, window.Window().OnShow)
	// The drag finds the window once it shows its first screen.
	support.Wait(t, "the first screen", func() bool { return slices.Contains(workbench.Received(), "draw drop") }, workbench.OnRecord)
	folder, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	file := filepath.Join(folder, "a b.txt")
	if err := os.WriteFile(file, nil, 0o644); err != nil {
		t.Fatal(err)
	}
	inner := filepath.Join(folder, "inner")
	if err := os.Mkdir(inner, 0o755); err != nil {
		t.Fatal(err)
	}
	drop(t, window, 40, 30, file, inner)
	const event = "event drop files-dropped "
	var received string
	support.Wait(t, "files-dropped", func() bool {
		index := slices.IndexFunc(workbench.Received(), func(record string) bool { return strings.HasPrefix(record, event) })
		if index >= 0 {
			received = workbench.Received()[index]
		}
		return index >= 0
	}, workbench.OnRecord)
	// The port delivers the JSON text of the drop as its one value, and the workbench parses it, as the page does.
	var dropped struct {
		URLs []string `json:"urls"`
		X    float64  `json:"x"`
		Y    float64  `json:"y"`
	}
	text := strings.TrimSuffix(strings.TrimPrefix(received, event+"["), "]")
	if err := json.Unmarshal([]byte(text), &dropped); err != nil {
		t.Fatalf("the event holds %s: %v", received, err)
	}
	spaced := url.URL{Scheme: "file", Path: file}
	directory := url.URL{Scheme: "file", Path: inner + "/"}
	if !slices.Equal(dropped.URLs, []string{spaced.String(), directory.String()}) || dropped.X != 40 || dropped.Y != 30 {
		t.Fatalf("the workbench received %s", text)
	}
	if !strings.Contains(text, "a%20b.txt") {
		t.Fatalf("the URL of the file is not encoded: %s", text)
	}
}

// contract: mygo.system.file-drop-reaches-the-workbench
func TestADropOfAPathThatNoLongerResolvesIsRefused(t *testing.T) {
	missing := filepath.Join(t.TempDir(), "missing")
	if text, err := adapter.FileDropText(&mygo.FileDropEvent{Paths: []string{missing}}); err == nil || !strings.Contains(err.Error(), missing) {
		t.Fatalf("the drop gave %q, %v", text, err)
	}
}

// contract: mygo.system.notification-events-reach-the-workbench
func TestTheEventsOfTheNotificationServiceReachTheWorkbench(t *testing.T) {
	executable, home := applicationFolder(t)
	run := startStep(t, "notifications", t.TempDir(), executable, home)
	run.expect(t, "event main notification-state")
	if activated := run.expect(t, "event main notification-activated"); !strings.Contains(activated, `"surface":"surface"`) {
		t.Fatalf("the workbench received %s", activated)
	}
	run.quit(t)
}

// stagedUpdate gives the registry of config a core release for the application of the mygo host and stages its application folder
// under config. It returns the staged folder.
func stagedUpdate(t *testing.T, config string) string {
	t.Helper()
	platform, err := sok.CurrentPlatform()
	if err != nil {
		t.Fatal(err)
	}
	folder := t.TempDir()
	index := filepath.Join(folder, "index.json")
	text := fmt.Sprintf(`{"format": 4, "plugins": [], "sidecars": [], "packs": [], "revoked": {"plugins": [], "sidecars": []}, "core": {"versions": [{"version": "99.0.0", "releases": {"%s-mygo": {"url": "file:///release.tar.gz", "sha256": "%s"}}}]}}`,
		platform, strings.Repeat("0", 64))
	if err := os.WriteFile(index, []byte(text), 0o644); err != nil {
		t.Fatal(err)
	}
	if _, err := sok.UseRegistry(config, index, sok.DefaultFetcher); err != nil {
		t.Fatal(err)
	}
	staged := filepath.Join(config, "updates", "99.0.0", "soksak")
	if err := os.MkdirAll(staged, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(staged, "version"), []byte("99.0.0\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	return staged
}

// contract: mygo.system.update-replaces-the-bundle
func TestAnUpdateQuitsTheApplicationAndStartsTheCommandThatReplacesItsFolder(t *testing.T) {
	// The host holds the configuration directory and the folder with their symbolic links resolved.
	config, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	placed, home := applicationFolder(t)
	executable, err := filepath.EvalSymlinks(placed)
	if err != nil {
		t.Fatal(err)
	}
	staged := stagedUpdate(t, config)
	// The sok of the folder answers the setup of the start (applicationFolder). The update runs a copy of that sok in the updates
	// folder of the configuration directory, so the copy of the fixture program reads its control file there, and that copy writes
	// the arguments of the command that replaces the folder.
	arguments := filepath.Join(t.TempDir(), "arguments")
	if err := os.WriteFile(filepath.Join(config, "updates", "control"), []byte("record-argv "+arguments+"\nexit 0\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	run := startStep(t, "update", config, executable, home, updateFolder+"="+staged)
	run.expect(t, "candidate 99.0.0")
	log := run.finished(t)
	if !strings.Contains(log, `"cause":"update"`) {
		t.Fatalf("the application log holds no update:\n%s", log)
	}
	support.Wait(t, "the command of the update", func() bool {
		_, err := os.Stat(arguments)
		return err == nil
	}, support.Changes(t, filepath.Dir(arguments)))
	data, err := os.ReadFile(arguments)
	if err != nil {
		t.Fatal(err)
	}
	want := []string{"app", "update", "--wait", fmt.Sprint(run.child.Process.Pid), "--bundle", staged, "--target", filepath.Dir(executable)}
	if got := strings.Fields(string(data)); !slices.Equal(got, want) {
		t.Fatalf("the command got %v, expected %v", got, want)
	}
}
