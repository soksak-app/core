// Package platform declares the operating system specific behavior of the native host and selects the implementation of the current operating system.
//
// The package platform/<os>/ registers the operating system specific implementation with Register in init. The host package
// imports all operating system packages, so only the implementation of the current operating system is registered.
//
// Windows are passed as Window handles and views as unsafe.Pointer handles. Call a function that receives a handle on the UI
// thread.
package platform

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"net"
	"os"
	"os/exec"
	"sync"
	"time"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/routine"
)

// Rect is a region in CSS pixels relative to the page viewport.
// ProcessEntry is the parent and the start time of a process in the process table. Started is in milliseconds since the Unix
// epoch, the form of the `started` of a process query answer (docs/spec/sidecars.md#messages).
type ProcessEntry struct {
	Parent  int
	Started int64
}

// ProcessFootprint is the physical footprint of one process (KB) with the ledgers that the system divides it into
// (docs/spec/performance-trace.md). The parts do not sum to Total exactly: the footprint also counts mapped IOKit memory and
// page tables, which the system does not report per process, and subtracts the internal memory that it also counts as mapped
// IOKit memory. Resident is the resident size of the process from the same reading.
type ProcessFootprint struct {
	Total      uint64
	Internal   uint64
	Compressed uint64
	Purgeable  uint64
	Graphics   uint64
	Media      uint64
	Network    uint64
	Neural     uint64
	Resident   uint64
}

// DocumentOptions are the creation values of a document web view: a document region or a view
// (docs/spec/native-surfaces.md#document-regions).
type DocumentOptions struct {
	// Directory is the absolute path at which the persistent data store keeps the site data.
	Directory string
	// Folder is the installed folder of the plugin whose surface owns the region; the region serves soksak://<plugin>/<path> from it.
	Folder string
	// Plugin is the id of that plugin.
	Plugin string
	// Label is the display label of the WebContent process (docs/spec/plugin-processes.md#operating-system-display-labels).
	Label string
	// Channel is empty for a document region. A view surface passes the text of the view channel script, and its configuration is
	// the only one that serves the core root and runs the script (docs/spec/native-surfaces.md#view-surfaces).
	Channel string
	// SharesProcess makes a view use the WebContent process of the open sharing views of its plugin and directory
	// (docs/spec/plugin-processes.md#view-processes). A document region does not share a process.
	SharesProcess bool
}

// WindowFactsRead is the part of the facts of a window that WindowFactsBegin read in a main-thread step: Read holds the native
// facts until WindowFactsFinish, and Order is the number of the window whose order the window server holds, 0 for a window that the
// system does not show.
type WindowFactsRead struct {
	Read  unsafe.Pointer
	Order int64
}

// Window is the handle of a native window: the address of an NSWindow on macOS and an HWND on Windows. An HWND is a value that
// the system owns and not an address, so a handle is an integer on every operating system, and only an implementation whose
// handle is an address turns it into a pointer. The zero Window is no window.
type Window uintptr

type Rect struct {
	X, Y, W, H float64
}

// DOMOverlay is the CSS pixel margin relative to the surface viewport and the display state.
type DOMOverlay struct {
	Left, Top, Right, Bottom float64
	Visible                  bool
}

// WindowOverlay is a main DOM region that must take part in the native hit ownership decision.
type WindowOverlay struct {
	X, Y, W, H float64
	Visible    bool
	// Cut tells that the container of the surface hosts leaves the rectangle out, so the main web view shows through it
	// (docs/spec/native-modals.md#toast-overlay).
	Cut bool
}

// ClipboardValue distinguishes an empty clipboard from an operation error.
type ClipboardValue struct {
	Present bool
	Type    string
	Text    string
	PNG     []byte
	URLs    []string
}

func VisibleWindowOverlayRects(overlays []WindowOverlay) []float64 {
	values := make([]float64, 0, len(overlays)*5)
	for _, overlay := range overlays {
		if !overlay.Visible {
			continue
		}
		cut := 0.0
		if overlay.Cut {
			cut = 1
		}
		values = append(values, overlay.X, overlay.Y, overlay.W, overlay.H, cut)
	}
	return values
}

// WebviewOptions are the creation values of a native web view that the app creates.
type WebviewOptions struct {
	// Identifier is the number attached to the messages that the web view sent.
	Identifier uint64
	// Name is the native view identifier that the window hit test returns. When empty, no identifier is set.
	Name string
	// Script is the script that runs when each document starts.
	Script              string
	X, Y, Width, Height float64
	Hidden, Transparent bool
	// Receive receives the messages that the document of the web view sent. It is called outside the UI thread.
	Receive func(identifier uint64, body string)
	// Committed receives that the web view started to show a new document, with its URL, which is empty for a document without one.
	// It is called outside the UI thread.
	Committed func(identifier uint64, url string)
	// Terminated receives that the WebContent process of the web view ended. It is called outside the UI thread.
	Terminated func(identifier uint64)
}

// Input is the functions that receive the input over a surface.
type Input struct {
	// Press returns whether the pressed view is a surface and, for a surface, passes that fact.
	Press func(view uintptr) bool
	// Point passes one step of a left button drag in page coordinates. phase is 0 for press, 1 for move and 2 for release.
	Point func(phase int, x, y float64)
}

// InputReference is supplied only by diagnostic platform builds. It creates an ordinary text view for comparing native keyboard input.
// Call it on the main thread. Completion runs once there: for wait and wait-document when the document is reached, the reference or
// its window closes or EndInputReferenceWait ends the wait, and at once for other actions. No limit ends a wait.
type InputReference interface {
	InputReference(window Window, action string, document *string, done func(json.RawMessage, error))
	// EndInputReferenceWait ends the pending wait of the reference of window, naming reason in its failure. Call it on the main thread.
	EndInputReferenceWait(window Window, reason string)
}

// InputSources are the keyboard input source operations. Only the platform implementation of a diagnostic build (tag diagnostics) provides them, and
// diagnostic code uses them by checking the value of Current() against this interface. Selection and key-view adoption are one main-thread operation.
// A role is one of the input source roles of diagnostics.input.source (docs/spec/endpoint.md); the platform owns the input source of each role.
type InputSources interface {
	// InputSource returns the role of the currently selected keyboard input source, "" for an input source without a role, and its platform identifier.
	InputSource() (role string, source string, err error)
	// SelectInputSource selects the input source of role and calls adopted after the active key-view context has adopted it. No limit ends the
	// wait: end ends a selection that has not completed, and adopted then reports the held source and reason. A role without an input source on
	// the platform reports an error. With no active text client, it completes after global selection. Call it and end on the main thread;
	// adopted runs on the main thread.
	SelectInputSource(role string, adopted func(error)) (end func(reason string))
	// RestoreInputSource selects the input source whose platform identifier is source, a value that InputSource returned, with the adoption and
	// the end of SelectInputSource.
	RestoreInputSource(source string, adopted func(error)) (end func(reason string))
}

// WindowObjects is the number of live objects, among the objects that the common library attached to windows and web views, whose lifetime shows the release of the window and the web view.
// When a closed window and its web views are released, the object count of that window drops.
type WindowObjects struct {
	// WindowCompositions is the number of composition views that hold the main web view inside the content view of a window.
	WindowCompositions int64
	// SurfaceHosts is the number of containers of logical surfaces and of the web views attached to the surfaces.
	SurfaceHosts int64
	// InputRegistrations is the number of registrations of the web views (main, modal, surface web views) that registered input.
	InputRegistrations int64
}

// Payload is the reply of diagnostics.native.objects.
func (o WindowObjects) Payload() map[string]int64 {
	return map[string]int64{
		"windowCompositions": o.WindowCompositions,
		"surfaceHosts":       o.SurfaceHosts,
		"inputRegistrations": o.InputRegistrations,
	}
}

// String is the notation of the counts used in error messages.
func (o WindowObjects) String() string {
	return fmt.Sprintf("windowCompositions %d, surfaceHosts %d, inputRegistrations %d",
		o.WindowCompositions, o.SurfaceHosts, o.InputRegistrations)
}

// ErrWindowObjectsEqual is the error for an invalid equal of diagnostics.native.objects.
var ErrWindowObjectsEqual = errors.New("equal must be an object of windowCompositions, surfaceHosts and inputRegistrations, each a non-negative integer")

// ParseWindowObjects reads the equal of diagnostics.native.objects. A name other than the three names, a missing name, and a value that is not an integer or
// is negative are rejected with ErrWindowObjectsEqual.
func ParseWindowObjects(raw json.RawMessage) (WindowObjects, error) {
	var fields map[string]json.RawMessage
	if err := json.Unmarshal(raw, &fields); err != nil || fields == nil || len(fields) != 3 {
		return WindowObjects{}, ErrWindowObjectsEqual
	}
	read := func(name string) (int64, bool) {
		value, ok := fields[name]
		if !ok {
			return 0, false
		}
		// json.Number also accepts a number inside quotes, so the value is read as any and checked to be a JSON number.
		decoder := json.NewDecoder(bytes.NewReader(value))
		decoder.UseNumber()
		var decoded any
		if decoder.Decode(&decoded) != nil {
			return 0, false
		}
		number, isNumber := decoded.(json.Number)
		if !isNumber {
			return 0, false
		}
		n, err := number.Int64()
		return n, err == nil && n >= 0
	}
	compositions, ok1 := read("windowCompositions")
	hosts, ok2 := read("surfaceHosts")
	registrations, ok3 := read("inputRegistrations")
	if !ok1 || !ok2 || !ok3 {
		return WindowObjects{}, ErrWindowObjectsEqual
	}
	return WindowObjects{WindowCompositions: compositions, SurfaceHosts: hosts, InputRegistrations: registrations}, nil
}

// ErrProcessID is the error for an invalid pid of diagnostics.process.exit.
var ErrProcessID = errors.New("pid must be a positive integer")

// ParseProcessID reads the pid of diagnostics.process.exit. A pid that is missing, is not a JSON integer, or is not between 1 and 2147483647 is
// rejected with ErrProcessID.
func ParseProcessID(raw json.RawMessage) (int32, error) {
	decoder := json.NewDecoder(bytes.NewReader(raw))
	decoder.UseNumber()
	var decoded any
	if len(raw) == 0 || decoder.Decode(&decoded) != nil {
		return 0, ErrProcessID
	}
	number, isNumber := decoded.(json.Number)
	if !isNumber {
		return 0, ErrProcessID
	}
	pid, err := number.Int64()
	if err != nil || pid < 1 || pid > math.MaxInt32 {
		return 0, ErrProcessID
	}
	return int32(pid), nil
}

// ProcessExitWaiter is the operation that waits for the exit of a process. Only the platform implementation of a diagnostic build (tag diagnostics) provides it, and
// diagnostic code uses it by checking the value of Current() against this interface.
type ProcessExitWaiter interface {
	// WhenProcessExited gives done true when the process pid ends. A process that no longer exists has ended. No limit ends
	// the wait: end ends a wait that has not answered, and done then gets false; end after the answer does nothing. Call it on
	// the UI thread, and done is also called on the UI thread.
	WhenProcessExited(pid int32, done func(exited bool)) (end func())
}

// WindowObjectCounter is the operation that counts WindowObjects. Only the platform implementation of a diagnostic build (tag diagnostics) provides it, and
// diagnostic code uses it by checking the value of Current() against this interface.
type WindowObjectCounter interface {
	// WindowObjectsWhen gives done the count and true when the count becomes equal to expected after the application handled one event and drained the autorelease pool of that event loop iteration.
	// When expected is nil, it gives the count after the event and true. No limit ends the wait: end ends a wait that has
	// not answered, and done then gets the count at that time and false; end after the answer does nothing. Call it on the UI
	// thread, and done is also called on the UI thread.
	WindowObjectsWhen(expected *WindowObjects, done func(counts WindowObjects, reached bool)) (end func())
}

// PageObjectCounter is the operation that counts the elements and documents of a web view. Only the platform implementation of a diagnostic build (tag diagnostics) provides it, and
// diagnostic code uses it by checking the value of Current() against this interface.
type PageObjectCounter interface {
	// CountPageObjects evaluates the element count of the main document of view and its document count (the main document and its frames) in the
	// page content world, or in the content world of document regions when document is true, and gives done the counts with a nil error, or zero
	// counts and the failure. Call it on the UI thread, and done is also called on the UI thread.
	CountPageObjects(view unsafe.Pointer, document bool, done func(elements, documents int64, err error))
}

// Capturer is the window recording operation. Only the platform implementation of a diagnostic build (tag diagnostics) provides it, and
// diagnostic code uses it by checking the value of Current() against this interface.
//
// A recording is a series of stills: each still is the image of the window that the window server composited, requested at its
// planned time. Every operation that waits for a still takes token, a number that the caller gives no earlier call and that is
// larger than the token of every earlier call. No limit ends such a wait: it ends when its still comes or when CaptureEndWait
// ends the wait of its token, and an ended wait fails with `<what did not come> before <reason>`.
type Capturer interface {
	// WindowNumbers returns the window server numbers of the window and its child windows. The number of the window itself comes first.
	WindowNumbers(window Window) ([]int, error)
	// CaptureOpen makes the window with the window server number windowNumber the recording target. With display, it records the windows of this app on the display
	// that holds the window.
	CaptureOpen(windowNumber int, display bool) error
	// CaptureStart starts the recording of the prepared window in directory and returns once still 0 is written; a failed still 0
	// fails the start and ends the recording. gap is the time in ms between the requests of two stills, or 0 for a still at each
	// frame of the window, and the length is seconds or frames, the other 0.
	CaptureStart(directory string, gap, seconds float64, frames int, token uint64) error
	// CaptureStop ends the recording and returns the number of written frames. With after above 0 (ms, on the clock of
	// CaptureClock), the recording continues until a still requested at or after after has completed; with 0 it requests no
	// later still. The stop ends the recording also when it fails.
	CaptureStop(after float64, token uint64) (int, error)
	// CaptureMissed is the number of planned stills of the recording stopped last without a written frame.
	CaptureMissed() int
	// CaptureLate is the number of stills of the recording stopped last requested more than one gap after their planned time.
	CaptureLate() int
	// CaptureLongestGap is the longest interval (ms) between the request times of two consecutive written frames of the
	// recording stopped last.
	CaptureLongestGap() float64
	// CaptureClock is the current time (ms). It is on the same clock as the request and completion times of the stills.
	CaptureClock() float64
	// DeliveredNotifications gives done the notifications of this application that the notification center still shows, as [{identifier, title, body}] JSON.
	// Call it on the UI thread, and done is also called on the UI thread.
	DeliveredNotifications(done func(json string))
	// LayoutTraceStart starts recording, for each layout transaction, the start, the app DOM display confirmation, and the commit time. Call it on the UI thread.
	LayoutTraceStart()
	// LayoutTraceStop stops the recording and returns the record of each transaction. Call it on the UI thread.
	LayoutTraceStop() ([]LayoutRecord, error)
	// LayoutTraceRequested records the time at which the presentation of the open layout transaction was requested, and returns
	// the function that records the time at which it was confirmed. Call both on the UI thread.
	LayoutTraceRequested() (presented func())
	// SettleState is the settle state of the layout transactions as JSON: whether the shared hold is open, the open transaction of
	// each window and the stage of each settled wait that has not answered. It waits for the UI thread.
	SettleState() string
	// CaptureStill takes one picture of the window with the window server number windowNumber and its child windows, the same
	// image as a still of a recording, without giving it focus, and writes it to path as PNG. It is observation material. Its
	// wait ends as the waits of the recording do, by CaptureEndWait of token.
	CaptureStill(windowNumber int, path string, token uint64) error
	// CaptureEndWait ends the wait of the operation of token with reason, from any thread; the waiting operation does not hold
	// the UI thread. An end that comes before the operation waits ends it when it waits; an end for an operation that returned
	// changes nothing and is dropped.
	CaptureEndWait(token uint64, reason string)
	// CaptureBeginWait makes token take an end before its operation starts; call it before the end of the wait can come.
	// CaptureFinishWait ends token once its operation returned, also when the operation never reached the library, so the
	// library keeps no token of an operation that returned.
	CaptureBeginWait(token uint64)
	CaptureFinishWait(token uint64)
}

// NewWindowCapturer is the recording of a new window from its first still (docs/spec/endpoint.md, diagnostics.capture.start
// newWindow). The platform holds the next show of a window that is not on screen, and the start of the recording of that window
// puts the window on screen and requests still 0 once the window server shows it, so still 0 holds the first content of the
// window.
type NewWindowCapturer interface {
	// CaptureHoldNewWindow holds the next show of a window that is not on screen. It fails while a recording runs or a hold is set.
	CaptureHoldNewWindow() error
	// CaptureWaitNewWindow waits until a show was held and returns the window server number of that window. The end of the wait
	// of token (CaptureEndWait) ends the hold, shows a held window and fails with `no new window was shown before <reason>`.
	CaptureWaitNewWindow(token uint64) (int, error)
	// CaptureReleaseNewWindow ends the hold at once, from any thread: a held window goes on screen.
	CaptureReleaseNewWindow()
}

// CoreRootResolver returns the file at urlPath of the core root of a view of plugin (docs/spec/plugin-processes.md, rule 4)
// with its content type. found is false for a path that is not served.
type CoreRootResolver func(plugin, urlPath string) (data []byte, contentType string, found bool)

// CoreRootHost registers the core root resolver of the application.
type CoreRootHost interface {
	// SetCoreRoot receives the resolver. The native scheme of each view calls it on the UI thread for each request of soksak://core/<path>,
	// and the view receives the file with the header Access-Control-Allow-Origin of its plugin when found is true.
	SetCoreRoot(resolve CoreRootResolver) error
	// SetViewImportMap sets the view import map of the application to the JSON text of the staged view-imports.json. The native view
	// handler inserts it into each view page (docs/spec/plugin-processes.md, rule 4). The application calls it once at its start.
	SetViewImportMap(text string) error
}

// WebviewHolder takes the web view of each window from the framework that made it: the platform of Windows, whose input, still
// capture and page process failures act on the WebView2 of a window. A framework adapter uses it by checking the value of Current()
// against this interface.
type WebviewHolder interface {
	// SetWebview makes the WebView2 of window, its ICoreWebView2 core and its ICoreWebView2Controller controller, the web view of
	// the window, in place of an earlier one, and holds a reference to both until EndWebview or the next SetWebview of the window.
	// ended runs on the UI thread when the page of the web view ended with the process that ran it. Call it on the UI thread.
	SetWebview(window Window, core, controller unsafe.Pointer, ended func()) error
	// EndWebview releases the web view of window. Call it on the UI thread.
	EndWebview(window Window)
}

// Platform is the behavior that differs for each operating system.
//
// A function that does not return an error receives only a handle that a creation function returning an error made.
// FullscreenResult is how a full screen change ended.
// DeepLinkStart is how ReceiveDeepLinks ended.
type DeepLinkStart int

const (
	// DeepLinksReceived: this process receives the deep links of later starts.
	DeepLinksReceived DeepLinkStart = iota
	// DeepLinksElsewhere: another process of the application identifier receives them, and this start carries no address.
	DeepLinksElsewhere
	// DeepLinkDelivered: another process of the application identifier received the address of this start, which ends.
	DeepLinkDelivered
)

type FullscreenResult int

const (
	// FullscreenDone is a transition that ended in the asked state.
	FullscreenDone FullscreenResult = iota
	// FullscreenRefused is a change that macOS did not start, as for a minimized window.
	FullscreenRefused
	// FullscreenClosed is a transition that ended by the close of its window.
	FullscreenClosed
	// FullscreenFailed is a started transition that did not end in the asked state.
	FullscreenFailed
)

type Platform interface {
	CoreRootHost
	// EnqueueUI runs work once as a main-thread step after the current framework event callback ends. On macOS the step runs work
	// on the worker of the framework while the main thread waits in C (docs/spec/hosts.md, main thread of the Wails host).
	EnqueueUI(work func()) error
	// PrepareWindow fits the sizes of the content view of the window and the main web view.
	PrepareWindow(window Window) error
	// Fullscreen switches the window to full screen or back and calls done once on the UI thread with the result of the change
	// and its native message. A request that arrives during a transition is handled after that transition ends.
	Fullscreen(window Window, on bool, done func(result FullscreenResult, message string)) error
	// ObserveResponder calls changed on the UI thread each time the first responder of the window changes, and returns the
	// observation. An existing observation of the window stops calling back, and its owner still ends it. Call it on the UI thread.
	ObserveResponder(window Window, changed func()) (unsafe.Pointer, error)
	// EndResponderObservation ends an observation of ObserveResponder once, so its changed is not called again. It does not use
	// the window, so it may run after the window was released. Call it on the UI thread.
	EndResponderObservation(observation unsafe.Pointer)
	// ObserveCursor calls changed on the UI thread each time the cursor that the application set for the window as the virtual
	// key window changes (docs/spec/exposure.md#virtual-key-window), and returns the observation. Call it on the UI thread.
	ObserveCursor(window Window, changed func()) (unsafe.Pointer, error)
	// EndCursorObservation ends an observation of ObserveCursor once, so its changed is not called again. It does not use the
	// window, so it may run after the window was released. Call it on the UI thread.
	EndCursorObservation(observation unsafe.Pointer)
	// ObserveSheet calls changed on the UI thread each time a sheet begins on the window or ends, after the begin attached the
	// sheet, and returns the observation. Call it on the UI thread.
	ObserveSheet(window Window, changed func()) (unsafe.Pointer, error)
	// EndSheetObservation ends an observation of ObserveSheet once, so its changed is not called again. It does not use the
	// window, so it may run after the window was released. Call it on the UI thread.
	EndSheetObservation(observation unsafe.Pointer)
	// HoldDialogs holds the dialogs of the pages of the window (docs/spec/exposure.md#dialogs): the open panel of a file input
	// and the place of a download of a page of the window show no panel and go to requested on the UI thread, as the number and
	// the JSON {kind, suggestedName, directory, multiple, directories, url} of the request, until ReleaseDialogs. Call it on the
	// UI thread.
	HoldDialogs(window Window, requested func(request uint64, json string)) (unsafe.Pointer, error)
	// ReleaseDialogs ends a hold of HoldDialogs once: each of its requests that waits is answered as cancelled. Call it on the
	// UI thread.
	ReleaseDialogs(hold unsafe.Pointer)
	// AnswerDialog answers request with paths, or cancels it, and calls answered on the UI thread with "" when the answer was
	// applied, for a download when the file was written, or with the reason it was not. A cancel of a request that waits no
	// more, which the end of its hold cancelled, is applied. Call it on the UI thread.
	AnswerDialog(request uint64, paths []string, cancel bool, answered func(failure string))

	// TitlebarHeight returns the title bar height (pt) of the window. It is 0 while the title bar is not shown, as in full screen, and
	// it returns an error when the window has no buttons. Call it on the UI thread.
	TitlebarHeight(window Window) (float64, error)
	// SetTitlebarHeight sets the title bar of the window to height (pt). AppKit places the window buttons at the vertical center of that height,
	// so the host does not move the buttons. It returns an error when the window has no buttons. A full screen window does not show the title bar, and
	// AppKit restores the height at which it entered when it leaves, so the call succeeds without changing the height. Call it on the UI thread.
	SetTitlebarHeight(window Window, height float64) error
	// WindowControls returns the region that the window buttons occupy in page coordinates.
	WindowControls(window Window) (Rect, error)
	// WindowFactsBegin reads the facts of the window but its order, as sp_window_facts_begin of packages/native/include/window_facts.h.
	// Call it in a main-thread step, and WindowFactsFinish once with its read after the step.
	WindowFactsBegin(window Window) (WindowFactsRead, error)
	// WindowFactsFinish reads the order of the window from the window server on the calling thread and returns the frame, the active
	// state, the window buttons and the web views of the window as JSON, the form of sp_window_facts of
	// packages/native/include/window_facts.h. Call it outside a main-thread step, so the main thread does not wait for the window server.
	WindowFactsFinish(read WindowFactsRead) (string, error)
	// WindowOnScreen returns whether some part of the window is visible on screen, the same as sp_window_on_screen of
	// packages/native/include/window_facts.h. Call it on the UI thread.
	WindowOnScreen(window Window) (bool, error)
	// WindowRefreshRate returns the maximum frame rate of the screen that holds the window, the refreshRate of WindowFacts, or nil
	// when the window is on no screen; the same as sp_window_refresh_rate of packages/native/include/window_facts.h, which asks the window
	// server nothing. Call it on the UI thread.
	WindowRefreshRate(window Window) (*int, error)
	// WindowContentSize returns the width and the height of the content view of the window in points, the same as
	// sp_window_content_size of packages/native/include/window_facts.h. Call it in a main-thread step. A window that is gone is an error.
	WindowContentSize(window Window) (width, height float64, err error)
	// WindowColorSpace returns the current AppKit backing color space and ICC profile fingerprint as JSON.
	// Call it on the UI thread for a one-shot diagnostic query.
	WindowColorSpace(window Window) (string, error)
	// ProcessFootprint returns the physical footprint of the process pid and its parts: the size that the system attributes to the
	// process, which counts the pages that no other process shares. The resident size counts the shared pages too. It returns an
	// error when the process cannot be read, such as a process that has ended.
	ProcessFootprint(pid int) (ProcessFootprint, error)
	// BundleOriginalPath returns the path of the application bundle that the person keeps for the bundle at path: the original
	// path when macOS runs the bundle from a copy of App Translocation, and path itself otherwise
	// (docs/spec/installation.md#application-update). It runs on the calling thread.
	BundleOriginalPath(path string) (string, error)
	// ProcessorTime returns the processor time, user and system, that this process used since it started
	// (docs/spec/performance-trace.md).
	ProcessorTime() (time.Duration, error)
	// LoginShell returns the login shell of the user of this process, as the user database (getpwuid_r) names it, and on Windows the
	// command interpreter that ComSpec names (docs/spec/cli.md#agents-in-the-application).
	LoginShell() (string, error)
	// LogonEnvironment returns the environment that a new logon of the user of this process gets, when the system holds it apart
	// from the start files of a shell; the read of the login shell environment then starts `sok setup environment` with it and
	// no shell. On Windows it is the environment block of the profile of the user (CreateEnvironmentBlock), which merges the
	// system and user variables of the registry and expands them. On Linux and macOS the start files of the login shell set the
	// environment, so held is false (docs/spec/cli.md#agents-in-the-application).
	LogonEnvironment() (environment []string, held bool, err error)
	// SecretSet writes value as the keychain generic password of service and account, replacing an earlier value
	// (docs/spec/settings.md#secret-settings). Not implemented on Windows.
	SecretSet(service, account string, value []byte) error
	// SecretGet returns the value of the keychain generic password of service and account; found is false when no item exists.
	SecretGet(service, account string) (value []byte, found bool, err error)
	// SecretDelete removes the keychain generic password of service and account; a missing item is not an error.
	SecretDelete(service, account string) error
	SetMainWebview(window Window) error
	// RevealAfterLoad keeps the window transparent and makes it opaque when the next display ends after the first load of the main web view finished.
	// The caller puts the window on the screen after this call (packages/native/src/platform/darwin/window_reveal.h). Call it on the UI thread.
	RevealAfterLoad(window Window) error
	// PlaceNewWindow centers a new window, before it shows, in the work area of the display of the frontmost window of the application,
	// or of the main screen when the application shows no other window (packages/native/src/platform/darwin/window_reveal.h). Call it on the UI thread.
	PlaceNewWindow(window Window) error
	// ShowWindow puts the window on the screen without taking the front from another application: it comes to the
	// front of an active application, and an application that is not active keeps it behind the front window
	// (packages/native/src/platform/darwin/window_reveal.h, docs/spec/hosts.md#launch-activation).
	ShowWindow(window Window) error
	// FileDrop receives, as dropped, the files that were dropped on the window of the main web view. json is {"urls":[...],"x":..,"y":..}
	// (page coordinates). Call it on the UI thread.
	FileDrop(main unsafe.Pointer, dropped func(json string)) error
	MainWebview(window Window) (unsafe.Pointer, error)
	// SampleThreads writes the stacks of the threads of this process, sampled for one second, into the file path. The watch of
	// the main thread calls it for a stall (docs/spec/logging.md, stalls).
	SampleThreads(path string) error
	// StallHeartbeat sends a heartbeat that a C function answers on the main thread, so no Go code runs on the main thread for it
	// (docs/spec/hosts.md, main thread of the Wails host). It returns the time of the call and the time of the last answer on the
	// clock of MonotonicNanos; while no heartbeat was answered, the time of the answer is the time of the first heartbeat. While the
	// main run loop waits for an event it sends nothing and returns the start of that wait as both times. The watch of the main
	// thread calls it (docs/spec/logging.md, stalls).
	StallHeartbeat() (now, answered uint64)
	// StallAwaitAwake blocks the calling goroutine and its thread while the main run loop waits for an event, and returns at once
	// while it does not. Windows reports the wait of a message loop to no other thread, so there it returns at once and the
	// heartbeat is a message that the UI thread answers. The watch of the main thread calls it (docs/spec/logging.md, stalls).
	StallAwaitAwake()
	// StallSchedule returns the scheduling priority of this process, which is 4 while the system runs it in the background, and the
	// CPU time that its threads used, in nanoseconds. The watch of the main thread records them with a stall (docs/spec/logging.md, stalls).
	StallSchedule() (priority int32, cpuNanos uint64, err error)
	// StallMainStack reads the state of the main thread at this moment as JSON {waits, turn_ms, frames}: whether its run loop
	// waits, the time since the wake that started its running turn and its frames. The watch of the main thread calls it on its own
	// thread when it finds a stall (docs/spec/logging.md, stalls).
	StallMainStack() (string, error)
	// HoldConnectionActivity holds the activity of the process that keeps the system from running it in the background while held
	// is true, and releases it while held is false; a call that requests the current state changes nothing. The endpoint holds it
	// while a connection is open (docs/spec/endpoint.md#transport). Any goroutine may call it.
	HoldConnectionActivity(held bool) error
	// CollectGarbage makes the WebContent processes of view collect JavaScript objects. The memory measurement of a diagnostic build
	// uses it. Call it on the UI thread.
	CollectGarbage(view unsafe.Pointer) error
	// ConfigureMainWindow makes the background of the main web view of the window transparent and fits the appearance of the window to dark. Call it on the UI thread.
	ConfigureMainWindow(window Window, dark bool) error
	ClipboardRead(kind string) (ClipboardValue, error)
	ClipboardWriteText(text string) error
	// OpenLink opens a URL with the default application of the user for its scheme. Call it on the UI thread.
	OpenLink(url string) error
	// DiagnosticReportsDirectory is the folder in which the operating system writes the crash reports of the current user, as the
	// system names it.
	DiagnosticReportsDirectory() (string, error)
	// StartNotifications starts using the notification center of the operating system and passes its event JSON to receive on the UI thread
	// ({"type":"state",...} and {"type":"activated","identifier":...}). Call it on the UI thread.
	StartNotifications(receive func(event string)) error
	// PostNotification posts or replaces the notification of identifier. Call it on the UI thread.
	PostNotification(identifier, title, body string) error
	// RemoveNotification removes the notification of identifier. Call it on the UI thread.
	RemoveNotification(identifier string) error
	// ReceiveDeepLinks makes this process receive through opened the deep links of the application identifier that later starts
	// deliver, and registers the program for scheme where the system starts a program for each address. address is the deep link
	// of this start, or "". Call it on the UI thread before the configuration directory is opened (docs/spec/native-host.md#deep-links).
	ReceiveDeepLinks(identifier, scheme, address string, opened func(url string)) (DeepLinkStart, error)
	// SetApplicationIdentifier names the process to the operating system by the application identifier before a window opens: on
	// Windows the identifier is the AppUserModelID of the process, under which its windows, its jump list and its toasts appear.
	// Call it once before the framework creates a window.
	SetApplicationIdentifier(identifier string) error
	// WindowHit returns the hit test result {view, main, identifier} at the window coordinates (x, y) as JSON.
	// Call it on the UI thread.
	WindowHit(window Window, x, y float64) (string, error)
	// MoveWindow moves the top left of the window frame to the screen coordinates (x, y). Call it on the UI thread.
	MoveWindow(window Window, x, y float64) error
	// RaiseWindow orders the window in front of every window of its window level, of this and of other applications, without
	// activating the application or making the window key (host.window.raise). Call it on the UI thread.
	RaiseWindow(window Window) error
	// LowerWindow orders the window behind every window of its window level, of this and of other applications, without
	// changing the active application or the key window (host.window.lower). Call it on the UI thread.
	LowerWindow(window Window) error
	// Screens returns the displays [{x, y, width, height, scale}] as JSON in screen coordinates.
	// Call it on the UI thread.
	Screens() (string, error)

	// CreateWebview adds a native web view above the main web view of the window and returns its handle.
	CreateWebview(window Window, options WebviewOptions) (unsafe.Pointer, error)
	// NavigateWebview opens url relative to the address of the main document. It returns false when url is invalid.
	NavigateWebview(view unsafe.Pointer, url string) bool
	SetWebviewBounds(view unsafe.Pointer, x, y, width, height float64)
	SetWebviewHidden(view unsafe.Pointer, hidden bool)
	// SetWebviewBackground sets the value of window.__soksakBackground of the document.
	SetWebviewBackground(view unsafe.Pointer, enabled bool)
	EvaluateScript(view unsafe.Pointer, script string)
	// CloseWebview removes the web view and releases the handle.
	CloseWebview(view unsafe.Pointer)
	// NativeView returns the native view of window, an empty view that holds the surface hosts of a window without a main web view
	// and that the framework puts in the window (docs/spec/native-surfaces.md#surface-host-container).
	NativeView(window Window) unsafe.Pointer
	// CreateSurface creates a logical SurfaceHost in the view that holds the surface hosts of window: below the main DOM web view, or
	// in the native view of a window without one.
	CreateSurface(window Window) (unsafe.Pointer, error)
	// SetSurfaceLayer gives the surface host the layer of the seat of its surface, 10, 20 or 30: the hosts of a window stand in the
	// order of their layers and the hosts of one layer in the order in which they took it, so a new layer puts the host at the top of
	// that layer (docs/spec/native-surfaces.md#surface-host-container). Call it on the main thread right after CreateSurface and at each
	// change of the layer of the surface.
	SetSurfaceLayer(surface unsafe.Pointer, layer int) error
	// RaiseSurface puts the surface host at the top of its layer, as the raise of a pressed layer does
	// (docs/spec/native-surfaces.md#surface-host-container). Call it on the main thread. A host of layer 20 has rounded corners and a
	// shadow host directly below it, which SetSurfaceLayer gives and takes.
	RaiseSurface(surface unsafe.Pointer) error
	// RetainView keeps a view alive through its close until ReleaseView, and ReleaseView ends that. Call them on the main thread.
	RetainView(view unsafe.Pointer)
	ReleaseView(view unsafe.Pointer)
	CloseSurface(surface unsafe.Pointer)
	SetSurfaceBounds(surface unsafe.Pointer, x, y, width, height float64)
	// SetSurfaceClip clips the surface host to the rectangle x, y, width, height of its own bounds, top left origin, when clipped is
	// true, and removes the clip when it is false; the views in the host draw only inside it. Call it on the main thread.
	SetSurfaceClip(surface unsafe.Pointer, clipped bool, x, y, width, height float64)
	SurfaceFrame(surface unsafe.Pointer) Rect
	SetSurfaceHiddenHandle(surface unsafe.Pointer, hidden bool)
	SetSurfaceAlphaHandle(surface unsafe.Pointer, alpha float64)
	// FocusSurface gives the keyboard of its window to the surface, and FocusWorkbench gives the keyboard of window to the
	// workbench (docs/spec/native-surfaces.md#keyboard-of-a-surface). Call them on the main thread.
	FocusSurface(surface unsafe.Pointer)
	// FocusSurfaceForRegion gives the keyboard to a surface that declared an image region, which keeps the keys until the region shows.
	FocusSurfaceForRegion(surface unsafe.Pointer)
	FocusWorkbench(window Window)
	// KeysDecided gives the keys of window that waited for the decision of the workbench, after the keyboard calls before it, and
	// KeysPageEnded gives them when the workbench of window ended (docs/spec/native-surfaces.md#keyboard-of-a-surface). Call them
	// on the main thread.
	KeysDecided(window Window)
	KeysPageEnded(window Window)
	// ModalHold lets the keys of window wait from the show of a modal web view until ModalHoldEnd, after the modal took the
	// keyboard or closed before that (docs/spec/native-modals.md#keyboard). Call them on the main thread.
	ModalHold(window Window)
	ModalHoldEnd(window Window)
	// SetWindowOverlays gives the window overlays of window to its window composition
	// (docs/spec/native-surfaces.md#surface-host-container).
	SetWindowOverlays(window Window, overlays []WindowOverlay) error
	// SetSurfaceOverlays sets the declared DOM overlays to process before the native input, and returns the refusal of overlays that
	// the platform cannot apply.
	SetSurfaceOverlays(view unsafe.Pointer, overlays []DOMOverlay) error
	// ConfigureModal sets the accessibility name and the corner radius of a modal web view.
	ConfigureModal(view unsafe.Pointer, title string, radius float64)
	// FocusModal moves the keyboard focus to the modal web view or returns it to the main web view.
	FocusModal(view unsafe.Pointer, take bool)
	// AlignRect fits a region in page coordinates inward to the display pixels, and returns the backing scale of the window whose
	// device pixels it fitted the region to.
	AlignRect(window Window, at Rect) (Rect, float64, error)

	// CreateDocument creates a hidden external document web view inside the surface web view surface, with the values of options.
	// changed receives the state JSON ({url, title, loading, progress, canGoBack, canGoForward, error, scroll}) on the UI thread.
	CreateDocument(surface unsafe.Pointer, options DocumentOptions, changed func(state string)) (unsafe.Pointer, error)
	// SetViewMessage receives {"message": value} for each message of the sok-view handler of a view, and {"error": reason} for a
	// message from another frame. It must be set before the view loads a page.
	SetViewMessage(document unsafe.Pointer, message func(value string)) error
	// SetViewEnded receives the end of the WebContent process of a view, before the host closes the view. A closed view receives no call.
	SetViewEnded(document unsafe.Pointer, ended func()) error
	// SetViewResponsiveness receives the responsiveness notices of a view: false when its WebContent process stops answering its
	// responsiveness check, and true when it answers again. A closed view receives no call (docs/spec/native-surfaces.md#view-surfaces).
	SetViewResponsiveness(document unsafe.Pointer, responsiveness func(responsive bool)) error
	// AddDocumentScript adds a user script that runs at document start in the page world, before any page script, for each load of the
	// document from now on. The host adds the theme script of a view before it loads the page (docs/spec/native-surfaces.md#view-surfaces).
	AddDocumentScript(document unsafe.Pointer, source string) error
	// TakeDocumentBinary takes the bytes that the binary store of the document keeps under id, and releases the id. It returns the error
	// text of the native layer when the document is closed or the id is not stored (docs/spec/native-surfaces.md#document-regions).
	// The caller must run this operation on the main thread.
	TakeDocumentBinary(document unsafe.Pointer, id string) ([]byte, error)
	// PutDocumentBinary stores bytes with their content type in the binary store of the document under an id that it mints, with the
	// bounds of an upload, and returns the id. It returns the error text of the native layer when the document is closed or the bytes
	// are empty or over a bound (docs/spec/native-surfaces.md#document-regions). The caller must run this operation on the main thread.
	PutDocumentBinary(document unsafe.Pointer, bytes []byte, contentType string) (string, error)
	SetDocumentEvent(document unsafe.Pointer, event func(value string)) error
	// SetDocumentStream receives {"stream": "elements" or "requests", "message": {...}} for each stream message of the document.
	SetDocumentStream(document unsafe.Pointer, stream func(value string)) error
	// SetDocumentStreamOn turns the stream elements or requests on or off. It returns false for another stream or a closed document.
	SetDocumentStreamOn(document unsafe.Pointer, stream string, on bool) bool
	// AckDocumentStream acknowledges the element snapshot seq. It returns false for a seq that native has not sent.
	AckDocumentStream(document unsafe.Pointer, seq uint64) bool
	// SetDocumentMessage receives {"message": value} for each message of a plugin document and {"error": reason}.
	SetDocumentMessage(document unsafe.Pointer, message func(value string)) error
	// PostDocument posts the JSON value json to the current plugin document; false when there is none.
	PostDocument(document unsafe.Pointer, json string) bool
	// LoadDocument opens an http, https, file or sok address; it returns false for another address.
	LoadDocument(document unsafe.Pointer, url string) bool
	// ZoomDocument sets the page zoom of the document. It returns false when the value is not a finite positive number.
	ZoomDocument(document unsafe.Pointer, zoom float64) bool
	// GoDocument runs back 0, forward 1, reload 2, stop 3, and the history entry that is offset away from the current one 4,
	// and returns whether it ran.
	GoDocument(document unsafe.Pointer, action, offset int) bool
	// QueryDocument asks the region for its media, capture and form state; reply receives the JSON reply of native once, as
	// {media, capture, form} or {error}.
	QueryDocument(document unsafe.Pointer, reply func(value string))
	// BoxDocument measures the elements of the region that match selector with the named CSS properties; reply receives the JSON reply
	// of native once, as {total, truncated, boxes} or {error}.
	BoxDocument(document unsafe.Pointer, selector, properties string, reply func(value string))
	// CaptureDocument writes the capture of the region to path as a PNG, with options the JSON object of the capture options;
	// reply receives the JSON reply of native once, as {path} or {error}. The error is the refusal of a platform that has no
	// capture, and reply then receives nothing.
	CaptureDocument(document unsafe.Pointer, options, path string, reply func(value string)) error
	// DocumentInteractionState returns the interactionState of the region as base64, empty when the web view yields none; ok
	// is false for a closed region.
	DocumentInteractionState(document unsafe.Pointer) (state string, ok bool)
	// RestoreDocument restores the base64 interactionState into a region that has loaded nothing; the error is the refusal of
	// native.
	RestoreDocument(document unsafe.Pointer, state string) error
	// PlaceDocument sets the document region with the CSS pixel margins of the surface viewport.
	PlaceDocument(document unsafe.Pointer, left, top, right, bottom float64, visible bool)
	// SetDocumentBackground dims the document while a dialog is open.
	SetDocumentBackground(document unsafe.Pointer, enabled bool)
	// SetDocumentAppearance sets the explicit theme of the document web view and its web content.
	SetDocumentAppearance(document unsafe.Pointer, dark bool)
	// CloseDocument removes the document web view. changed is not called afterward.
	CloseDocument(document unsafe.Pointer)

	// ImageTokenKind is the token kind of the images that the platform presents, or an empty string for a platform without image
	// regions (docs/spec/sidecars.md#image-envelope).
	ImageTokenKind() string
	// ChildImageSupplier opens the sidecar process pid that the host started as the supplier of the transfer images of its image
	// envelopes, for the life of the process; nil on a platform whose token does not name a handle of the supplier
	// (docs/spec/native-surfaces.md#image-frames-on-windows).
	ChildImageSupplier(pid int) (ImageSupplier, error)
	// ServiceImageSupplier opens the process of the persistent service at the other end of conn as the supplier of its transfer
	// images, for the life of the connection; nil on a platform whose token does not name a handle of the supplier.
	ServiceImageSupplier(conn net.Conn) (ImageSupplier, error)
	// TakeImageSection takes the section handle of supplier for a frame of width × height pixels as a transfer image of this
	// process, or answers the refusal of the frame (docs/spec/native-surfaces.md#image-frames-on-windows).
	TakeImageSection(supplier ImageSupplier, handle uint64, width, height int) (*os.File, *ImageRefusal)
	// ConnectService connects to the address that the endpoint of a persistent service names: a Unix domain socket, or a named pipe
	// on Windows (docs/spec/persistent-services.md#service-transport).
	ConnectService(address string) (net.Conn, error)
	// ReceiveService reads the next bytes of the persistent connection conn into buffer, with the transfer image that came with
	// them. A transport that carries no transfer image reads the bytes alone (docs/spec/native-surfaces.md#image-frames-on-linux).
	ReceiveService(conn net.Conn, buffer []byte) (int, *os.File, error)
	// CreateImage creates an external picture display region inside the surface web view surface. event receives
	// keyboard, IME and input events as a JSON string ({key, insert, compose, focus, size, error})
	// on the main thread. A non-nil released puts the region in the lease mode and receives, on a worker, the frame identity of
	// each surface that the region stops holding; a nil released keeps the copy mode.
	CreateImage(surface unsafe.Pointer, name string, event func(json string), released func(generation, raster uint64, sequence int)) (unsafe.Pointer, error)
	// SetImageBackground blurs the image region while a dialog is open.
	SetImageBackground(image unsafe.Pointer, enabled bool)
	// PlaceImage sets the image region with the CSS pixel margins of the surface viewport.
	PlaceImage(image unsafe.Pointer, left, top, right, bottom float64, visible bool)
	// RasterImage returns the device pixel size of the applied image region and the ratio of device pixels per CSS pixel.
	RasterImage(image unsafe.Pointer) (width, height int, scale float64, ok bool)
	// SurfacePlacedImage returns whether the surface of the region has a native size. A region of a surface that is not laid out yet has no raster size.
	SurfacePlacedImage(image unsafe.Pointer) bool
	// PresentImage displays an external IOSurface. token_id is the global ID of the IOSurface,
	// nonce is the 16-byte data to compare with the nonce, width and height are the size in device pixels,
	// and scale is the scale at which the image was created (used as contentsScale). generation, raster and sequence
	// identify the source transfer retained by the native snapshot and do not report physical display presentation.
	// On failure, it returns the native rejection reason (notFound, forbidden, size, unsupported and others) as an error string.
	PresentImage(image unsafe.Pointer, token_id uint32, nonce [16]byte, width, height, scale float64, generation, raster uint64, sequence int) error
	// FocusImage makes the region the first responder and sends a focus event.
	FocusImage(image unsafe.Pointer)
	// CaretImage stores the caret (input cursor) position.
	CaretImage(image unsafe.Pointer, x, y, w, h float64)
	// TextImage stores the string to show as the accessibility value.
	TextImage(image unsafe.Pointer, utf8 string)
	// FactsImage returns all information of the region as JSON.
	FactsImage(image unsafe.Pointer) (string, error)
	// CloseImage removes the image region. event is not called afterward.
	CloseImage(image unsafe.Pointer)
	// WantImageFrame asks for the next display frame of the window of the image region, which the region reports to its event as
	// {"type":"frame","refreshRate":N}, or with a null refreshRate at once for a window on no screen. A request while one waits asks
	// nothing more (docs/spec/native-surfaces.md#copy-path-frames).
	WantImageFrame(image unsafe.Pointer) error

	// BeginLayout starts a surface layout transaction. When the layout becomes possible, it calls ready on the UI thread.
	BeginLayout(window Window, ticket uint64, ready func(allowed bool)) error
	// CommitLayout fixes the layout of ticket and returns whether it fixed it.
	CommitLayout(window Window, ticket uint64) bool
	// CancelLayout cancels the layout in progress.
	CancelLayout(window Window) error
	// CancelLayoutTicket cancels only the matching owner ticket; it does not cancel a later queued ticket.
	CancelLayoutTicket(window Window, ticket uint64) error
	// JoinView joins the view webview to the open layout transaction of window with ticket, so that the commit waits until the view
	// presents. presented is called on the worker when the view presents, and ended with its reason when the join ends without a
	// presentation and without abandon: "input" when a press or key event ended the hold, "closed" when the view closed. Each join
	// calls one of them at most once, and a cancel calls neither. abandon ends the join without presentation and is nil when joined
	// is false, which means that no transaction of ticket is open (docs/spec/native-surfaces.md#layout-transaction).
	JoinView(window Window, ticket uint64, view unsafe.Pointer, presented func(), ended func(reason string)) (abandon func() error, joined bool, err error)
	// AfterViewPresentation calls presented on the worker after the view webview presented its next frame, and tells whether it
	// started that wait. A view that closes before it presents calls nothing.
	AfterViewPresentation(view unsafe.Pointer, presented func()) bool
	// StartPageTitlebar sets the title bar of the window to height (pt) when a new page starts. For a visible window, it sets it inside the start
	// transaction of ticket and commits it together with the first display of the new page (surfaceLayoutStartPage). It calls ready on the
	// UI thread after setting it or after a failure. Call it on the UI thread.
	StartPageTitlebar(window Window, ticket uint64, height float64, ready func(error)) error
	// AfterPresentation checks the display readiness of the app document before the open layout is committed.
	AfterPresentation(window Window, done func()) error
	// AfterDrawn calls done on the worker after the main page of window presented the rendering update that shows the drawing of
	// the preparation ticket, with the failure of the wait (docs/spec/native-surfaces.md#drawing-presentation). Call it on the UI
	// thread.
	AfterDrawn(window Window, ticket uint64, done func(error)) error
	// MainPresentation makes the block of the main web view of window, which reads the document and waits for the presentation
	// update after that read. The caller owns the block until it passes the block to AfterSettled.
	MainPresentation(window Window) (unsafe.Pointer, error)
	// FunctionPresentation makes the block of a window without a main web view: the settled wait calls present on the worker to bring
	// the content of the window to the screen, each time that it asks for it. present calls back through its argument, and it returns
	// an error when it cannot. The caller owns the block until it passes the block to AfterSettled. Call it on the UI thread.
	FunctionPresentation(present func(presented func(err error)) error) (unsafe.Pointer, error)
	// AfterSettled takes the block present and calls done on the UI thread after the block and the visible app document displayed
	// the screen, in a state in which the window has no open surface layout transaction. displayed is the time (ms, mach absolute
	// time) at which that screen is displayed.
	AfterSettled(window Window, present unsafe.Pointer, done func(displayed float64, err error)) error
	// AfterRefresh calls done once at the next refresh of the display of window with the target time of the refresh after it (ms,
	// mach absolute time), so a caller paces work by the display frames of the window; a window on no screen answers an error.
	AfterRefresh(window Window, done func(refreshed float64, err error)) error
	// ObserveLayout registers the observer of the layout transactions of the process, in place of the earlier one: started runs on
	// the worker when a preparation of the window starts, and ended when the transaction of the window ends. Call it on the UI thread.
	ObserveLayout(started, ended func(window Window)) error
	// WatchLayoutEnds calls ended on the worker each time a layout transaction of a window ends, beside the observer of
	// ObserveLayout, so a wait inside a presentation request ends with the transaction it belongs to. Call it on the UI thread.
	WatchLayoutEnds(ended func(window Window)) error
	// InjectSettledFailure makes the next settled wait fail in a diagnostic build.
	InjectSettledFailure(window Window) error

	// CreateShape creates a shape view that is drawn over a surface. It returns a nil handle when the window has no content view.
	CreateShape(window Window, x, y, w, h float64) (unsafe.Pointer, error)
	SetShapeFrame(shape unsafe.Pointer, x, y, w, h float64)
	// SetShapeStyle sets the corner radius, the line width, the fill color and the line color. The colors are sRGB in the range 0-1 and alpha.
	SetShapeStyle(shape unsafe.Pointer, radius, lineWidth float64, fill, line [4]float64)
	// RaiseShape raises the shape above its sibling views.
	RaiseShape(shape unsafe.Pointer)
	DestroyShape(shape unsafe.Pointer)

	// CreateTopLayer creates the native top layer of the window above its surface hosts and returns its handle, or the reason why
	// the platform has none (docs/spec/native-surfaces.md#top-layer). Call the top layer operations on the UI thread inside the
	// layout transaction of the frame.
	CreateTopLayer(window Window) (unsafe.Pointer, error)
	// SetTopLayerItems gives the layer the items of an applied request that take input, back to front: its hit region. An empty
	// list leaves the layer without a point.
	SetTopLayerItems(layer unsafe.Pointer, items []TopLayerItem)
	// TopLayerBlended answers whether the system shows the alpha of the layer.
	TopLayerBlended(layer unsafe.Pointer) bool
	// DestroyTopLayer removes the layer when its window closes.
	DestroyTopLayer(layer unsafe.Pointer)
	// DrawsPageTopLayer answers whether the platform draws the top layer of a page host in its layer web view
	// (docs/spec/native-surfaces.md#top-layer); the host states top-layer-ready to the main page only then.
	DrawsPageTopLayer() bool
	// AdoptTopLayer makes view, the transparent layer web view of the window, its top layer: above every view of the window, sized to
	// it, taking no point until SetTopLayerItems gives it items. It returns the handle of the layer, which the other operations take.
	AdoptTopLayer(window Window, view unsafe.Pointer) (unsafe.Pointer, error)

	// WatchInput watches the presses, drags and key inputs of the window and returns the watch number.
	WatchInput(window Window, input Input) (uintptr, error)
	// UnwatchInput releases the watch that WatchInput returned.
	UnwatchInput(monitor uintptr)

	// WatchButtons installs the watch of the mask of pressed mouse buttons that the operating system reports. It reports the current mask at the time of installation, and
	// after that, for every press or release of a mouse button delivered to any application, it reports the mask of that time through changed on the UI thread.
	// It also reports the same mask again. Call it once on the UI thread after the application started.
	WatchButtons(changed func(mask uint64)) error

	// ApplicationAppearanceDark reads whether the effective appearance of the application is dark. It fails when the application is not started.
	ApplicationAppearanceDark() (bool, error)
	// WatchAppearance installs the observer of the effective appearance of the application: changed receives the dark flag after each
	// change of it. The observer is installed once per process; a second installation fails.
	WatchAppearance(changed func(dark bool)) error

	// InjectPointer delivers a pointer input of the named pointer at the content area coordinates (x, y) of the window and returns the result.
	// phase is 0 for move, 1 for press, 2 for drag, 3 for release and 4 for scroll, and button is 0 for left and 1 for right.
	// Each pointer holds its own open presses (docs/spec/exposure.md#named-pointers).
	// For a press and a release, it calls done on the UI thread after the document at the coordinates received the event, or with
	// PointerUnreceived at the event that ended the wait without the receipt; no wait has a limit (docs/spec/exposure.md#methods).
	// For other phases, it calls done immediately after delivery. held is the state of the rejection when the result is PointerButtonHeld
	// or PointerHeld. view is the native web view that a delivered press or release reached, which can differ from the web view at
	// the coordinates when the call was made, because a press waits for an open layout to reach the screen; it is 0 for other input,
	// for another result and on a platform without native web views of surfaces.
	InjectPointer(window Window, pointer string, x, y float64, phase, button int, deltaX, deltaY float64, clicks int, done func(result PointerResult, held ButtonHeld, view uintptr)) error
	// ActivateWindow makes the window the key window of an application that answers as active without activating the application
	// (docs/spec/exposure.md#methods). It calls done(nil) on the UI thread after only the web view at the coordinates received the active state,
	// or calls done with an error that names the stage where it stopped at the event that ended that stage; no stage has a limit.
	// When the coordinates are a native surface, it does not wait for the web view state.
	ActivateWindow(window Window, x, y float64, done func(error)) error
	// InjectKey delivers a key input to the window and returns whether it delivered it, with the reason that the platform judged for a
	// result other than PointerDelivered. modifiers is the bit sum of 1 Shift, 2 Control, 4 Option and 8 Command.
	InjectKey(window Window, key, text string, modifiers uint, down bool) (PointerResult, string, error)
	// VirtualKeyEnd ends the virtual key window with its reason; it is idempotent and returns no result (input_virtual).
	VirtualKeyEnd(reason string) error
	// InjectText gives one step of a composition (0 mark, 1 insert, 2 unmark) to the text input client of the key responder of the
	// window, as the input method of the system does, and returns whether it delivered it. Ranges count UTF-16 code units, and
	// replacementStart -1 is no range.
	InjectText(window Window, phase int, text string, selectionStart, selectionLength, replacementStart, replacementLength int) (PointerResult, error)

	// Listen creates the listener of the local endpoint in directory. directory must be exclusive to the current user.
	// application is part of the address name.
	// When the listener is closed, the address is also removed.
	Listen(directory, application string) (net.Listener, Endpoint, error)
	// WaitServiceProcessEnd waits until the service process pid ends or stop closes, and answers whether it ended. A process
	// that does not exist has ended. The wait uses the kernel notification of the end of a process, which also reports a
	// process that stays as a zombie, so it does not poll, and no time limit ends it (docs/spec/persistent-services.md#updates).
	WaitServiceProcessEnd(pid int, stop <-chan struct{}) (bool, error)
	// NewSession makes command start in a new session. A persistent service belongs to the configuration directory and not to the application process,
	// so it does not receive the signals of the process group and the terminal of the application. Call it before starting
	// command.
	NewSession(command *exec.Cmd) error
	// NewProcessGroup makes command start as the leader of a new process group, so the processes that it starts belong to that
	// group unless they leave it (docs/spec/sidecars.md#declaration-and-startup). Call it before starting command, and call
	// JoinProcessGroup right after the start.
	NewProcessGroup(command *exec.Cmd) error
	// JoinProcessGroup completes the group of the started command of NewProcessGroup. On Windows the group is a job object, which
	// the standard library cannot name at the start, so the process starts suspended and this assigns it to its job and resumes
	// it; when that fails, it ends the process, which the caller still reaps. On Linux and macOS the start made the group, so it
	// changes nothing.
	JoinProcessGroup(command *exec.Cmd) error
	// EndProcessGroup sends the force-kill signal to the process group whose leader is pid. A group without a process has ended.
	EndProcessGroup(pid int) error
	// PeerProcess is the process that made the connection conn of the endpoint listener, read from the socket and not from a
	// value of the peer (docs/spec/sidecars.md#process-identity).
	PeerProcess(conn net.Conn) (int, error)
	// ProcessEntry reads the parent and the start time of pid from the process table; found is false when the table does not
	// list pid. It describes the processes of every user (docs/spec/sidecars.md#process-identity).
	ProcessEntry(pid int) (entry ProcessEntry, found bool, err error)
	// TerminateProcessGroup sends the terminate signal to the process group whose leader is pid, the stop of a sidecar
	// (docs/spec/sidecars.md#declaration-and-startup). A group without a process has ended.
	TerminateProcessGroup(pid int) error
	// ExitedByTermination answers whether an ended process ended by the terminate signal.
	ExitedByTermination(state *os.ProcessState) bool
	// WaitProcessExit waits until the child process pid exits, without reaping it, so its owner still reaps it.
	WaitProcessExit(pid int) error
	// ReadAvailable reads into buffer what the pipe file holds now, without waiting: it returns io.EOF when the pipe holds
	// nothing or its writers closed it. Clear the read deadline of file before calling it.
	ReadAvailable(file *os.File, buffer []byte) (int, error)
	// ExitStatus writes the exit of an ended process as `exit status <code>` or `signal <number>`. Both hosts write the exit of a
	// sidecar to the log with the same text (docs/spec/sidecars.md#declaration-and-startup).
	ExitStatus(state *os.ProcessState) (string, error)
	// SecureServiceDirectory makes the persistent service directory path accessible only to the current user.
	SecureServiceDirectory(path string) error

	// BlockAsyncSignals blocks every signal other than the synchronous faults (SIGILL, SIGTRAP, SIGABRT, SIGEMT, SIGFPE, SIGBUS,
	// SIGSEGV, SIGSYS) on the calling thread, so the kernel delivers a signal that is sent to the process to another thread and
	// the Go signal handler and its signal stack do not run on the main thread (docs/spec/hosts.md, main thread of the Wails
	// host). Call it on the main thread before the application runs; it fails on another thread. Windows delivers no asynchronous
	// signal to a thread, so there it changes no mask and only fails on another thread.
	BlockAsyncSignals() error
	// OnTermination makes quit be called with the first termination signal (SIGTERM, SIGINT, SIGHUP) that is received and the
	// process that sent it (0 when unknown). A termination signal after that ends the process with the default action.
	OnTermination(quit func(signal os.Signal, senderPid int)) error
	// OnQuitRequest makes quit be called when a termination request of the operating system (quit from the Dock, logout, restart, a quit Apple event of another program) is
	// received, with the process that sent it (0 when the request names none) and, while that process runs, its bundle identifier
	// or name (empty otherwise); that request is not answered until AnswerQuitRequests. Call it on the UI thread after the
	// application started.
	OnQuitRequest(quit func(senderPid int, sender string)) error
	// QuitEventType is the type of the event that the application handles now (NSEventType on macOS), or -1 without one; a quit
	// that the menu or a key equivalent asked for is named by it.
	QuitEventType() int
	// AnswerQuitRequests answers the received termination requests without an error. Call it on the UI thread right before the application ends after the save finished.
	AnswerQuitRequests()
	// CancelQuitRequests answers the received termination requests with userCanceledErr. Call it on the UI thread when a window protects a modified
	// tab and the application does not end.
	CancelQuitRequests()

	// OnMemoryPressure starts the one memory pressure source of the process, which observes the levels normal, warn and critical
	// (docs/spec/hosts.md#memory-pressure); report is called on the UI thread with the level and the seq of each change of level.
	// Call it once on the UI thread after the application started.
	OnMemoryPressure(report func(level string, seq uint64)) error
	// InjectMemoryPressure delivers the level normal, warn or critical as the memory pressure source delivers it; it is the fault
	// injection of the checks. Call it on the UI thread after OnMemoryPressure.
	InjectMemoryPressure(level string) error

	// RequireMainThread fails when a main-thread function that the framework adapter installs is missing, naming each missing one
	// (docs/spec/hosts.md, main thread of the Wails host). The start of the library calls it before any native call.
	RequireMainThread() error

	// SelectDisplayBackend selects the display backend of the toolkit before the framework initializes it, which the run of the
	// framework does (docs/spec/hosts.md#x11-display).
	SelectDisplayBackend() error
	// CheckDisplay checks the display that the framework opened, after it initialized the toolkit and before the host opens a
	// window (docs/spec/hosts.md#x11-display).
	CheckDisplay() error

	// InstantWindowResize makes the window zoom and the animated resize end within one screen update.
	// Call it before creating a window.
	InstantWindowResize() error

	// PullNativeEvents moves whole records of the native event ring into buffer and returns the number of bytes written;
	// 0 means the ring is empty (docs/spec/logging.md#writers).
	PullNativeEvents(buffer []byte) (int, error)

	// NativeEventWake returns the read end of the non-blocking pipe that turns readable when the native event ring holds
	// something for PullNativeEvents. The process owns the descriptor for its whole life.
	NativeEventWake() (int, error)
	// TakeNativeEventLoss returns the events and bytes that the native ring refused in a channel (0 for the main file, 1 for the
	// debug file) since the last call.
	TakeNativeEventLoss(channel uint8) (events, bytes uint64, err error)

	// SetNativeEventPolicy gives the native library the policy of the event log (docs/spec/logging.md#classes-and-policy): for each
	// class, in the order lifecycle, input, call, io, frame, the number of the least severe level that is stored (0 error, 1 warn,
	// 2 info, 3 debug, 4 trace) or -1 for none. It is an error for a value outside -1 to 4.
	SetNativeEventPolicy(levels [5]int8) error

	// MonotonicNanos reads the monotonic clock of the records in nanoseconds (`mono_ns` of docs/spec/logging.md#event): the
	// clock that the native library stamps its events with, so the layers of one process compare.
	MonotonicNanos() (uint64, error)

	// SetEventBoot gives the native library the boot identifier of the run, which its correlation identifiers carry
	// (`<boot>.<n>`). It is an error for an empty identifier and for one with a character other than letters, digits, '-' and '_'.
	SetEventBoot(boot string) error

	// ObserveActivity installs the observers that record the activity of the application and of its windows as events of
	// the native ring, or on a system without a native library through RecordNative (docs/spec/logging.md#entrances). A second
	// call installs nothing more.
	ObserveActivity() error

	// FlushNativeObservers stores the summary of every counted source of the native observers that has deliveries after its last
	// summary, so the tail of a source is in the native ring before the last pull (docs/spec/logging.md#entrances).
	FlushNativeObservers() error

	// ReplaceStandardError replaces the standard error of the process with file. Child processes started afterward also inherit that
	// descriptor (docs/spec/hosts.md#application-log).
	ReplaceStandardError(file *os.File) error

	// InstallDock registers the Dock menu of the application identifier. The new window item has the title newWindowTitle, which the
	// host takes from its menu table, and calls newWindow. On macOS the Dock menu belongs to the bundle that runs, which the system
	// knows by its identifier; on Linux the identifier names the desktop entry and the name on the session bus of the launcher actions
	// (docs/spec/hosts.md#linux-state), whose application passes the address of each deep link of the desktop to openLink on the
	// thread of the callback, in the order of arrival, and openLink returns without waiting for the link to run
	// (docs/spec/hosts.md#linux-deep-links). On macOS the framework receives the deep links.
	InstallDock(identifier, newWindowTitle string, newWindow func(), openLink func(string)) error
	// DockItems returns the titles of the Dock menu items as a JSON array. Call it on the UI thread.
	DockItems() (string, error)
	// MenuItems returns the application menu as a JSON array. Each submenu is {title, items: [{title, key}]}.
	// Call it on the UI thread.
	MenuItems() (string, error)
	// PreferredLanguage returns the main tag (for example "ko") of the system preferred language. It is used to map the initial menu language to
	// a language of the contract table. Call it on the UI thread.
	PreferredLanguage() (string, error)
	// OSVersion returns the version of the operating system: the product version of macOS, such as "26.6.2", and on Linux
	// PRETTY_NAME of os-release, such as "Ubuntu 24.04.5 LTS" (docs/spec/debug.md).
	OSVersion() (string, error)
	// ApplicationActive reports whether the application is the active application of the system (sp_application_active of the native
	// library on macOS and Linux), which the virtual key window of the application does not change. Call it on the UI thread.
	ApplicationActive() (bool, error)
	// MenuSelect runs the item with the title title in the submenu with the title menu. Call it on the UI thread.
	MenuSelect(window Window, menu, title string) error
	// MainWindow is the handle of the main window of the application. It is zero when there is none. Call it on the UI thread.
	MainWindow() (Window, error)
	// DockSelect runs the Dock menu item with the title title. Call it on the UI thread.
	DockSelect(title string) error

	// ExecutableFile reports whether the file at path, which info describes, is a regular file that the system runs as a program:
	// one with an execute bit on Unix, and one whose extension is a program extension of PATHEXT on Windows. A PATHEXT that is no
	// Unicode text is an error, because no list of extensions can be read from it.
	ExecutableFile(path string, info os.FileInfo) (bool, error)

	// DirectoryIdentity returns the string that identifies a directory.
	DirectoryIdentity(path string, info os.FileInfo) (string, error)
	// DirectoryIdentityForm names the form that DirectoryIdentity returns, for the error of a stored identity of another form.
	DirectoryIdentityForm() string
	// ValidDirectoryIdentity reports whether identity has the form that DirectoryIdentity returns.
	ValidDirectoryIdentity(identity string) bool
	// CreatePrivateDirectories creates the missing directories of path with permissions exclusive to the current user. It does not change the permissions of a directory
	// that already exists.
	CreatePrivateDirectories(path string) error
	// LinkSok makes path, the sok of a configuration directory, start target, the sok of the application
	// (docs/spec/sidecars.md#processes-of-a-surface): path becomes a symbolic link to target, replacing what path held. The link is made
	// under a temporary name in the folder of path and renamed over path, so a reader finds the earlier entry or the new link and never
	// no entry. Windows writes no link and leaves path as it is.
	LinkSok(path, target string) error
	// AppendPrivateFile opens the file at path for appending. When it does not exist, it creates a file that only the current user reads and writes. It does not change the permissions of an existing
	// file.
	AppendPrivateFile(path string) (*os.File, error)
	// CreatePrivateFile creates a new file at path that only the current user reads and writes and opens it for writing. When path already exists, the error is
	// os.ErrExist.
	CreatePrivateFile(path string) (*os.File, error)
	// OpenPrivateFile opens the existing file at path for reading and writing. A missing file is an os.ErrNotExist error, and its contents and
	// permissions are not changed.
	OpenPrivateFile(path string) (*os.File, error)
	// TryLockFile takes an exclusive advisory lock (flock LOCK_EX|LOCK_NB) on file without waiting. It reports false when another open file holds the
	// lock.
	TryLockFile(file *os.File) (bool, error)
	// IsNamedFile reports whether file is the file that path names now, which is the same device and inode. A missing path names no file.
	IsNamedFile(file *os.File, path string) (bool, error)
	// FileMode is the permission bits of the file that info describes, in the form of the Unix mode (0o7777).
	FileMode(info os.FileInfo) (uint32, error)
	// SetFileMode sets the permission bits of the file or directory at path to mode, in the form of the Unix mode (0o7777). It
	// changes an existing file or directory as well.
	SetFileMode(path string, mode uint32) error
	// WritePrivateFile replaces the content of the file at path with data. When it does not exist, it creates a file that only the current user reads and writes. It does not change the permissions of an existing
	// file.
	WritePrivateFile(path string, data []byte) error
	// PrivateDirectory creates a directory that only the current user can access, together with its parent directories. When it already exists, it checks the kind,
	// the owner and the permissions. The recording and the capture of a diagnostic build use it.
	PrivateDirectory(path string) error
	// UserDataFolder is the folder of the system for the data that applications keep for the user: ~/Library/Application Support
	// on macOS, $XDG_DATA_HOME or ~/.local/share on Linux, and %APPDATA% on Windows (docs/spec/plugins.md#account-homes).
	UserDataFolder() (string, error)
	// OtherVolume reports whether err is the refusal of a rename whose target is on another volume, which a copy replaces.
	OtherVolume(err error) bool
}

// PointerResult is the result of delivering a pointer input.
type PointerResult int

const (
	// PointerDelivered means that the input was delivered.
	PointerDelivered PointerResult = iota
	// PointerRejected means that the input was not delivered because the window, the coordinates or the phase is not valid.
	PointerRejected
	// PointerInactive means that the input is a move without a button and the window is not the key window, so it was not delivered.
	PointerInactive
	// PointerUnreceived means that a press or a release was delivered but the document did not receive it within the time limit.
	PointerUnreceived
	// PointerButtonHeld means that AppKit reported a pressed mouse button, so the synthetic press or release was not delivered.
	PointerButtonHeld
	// PointerPressOpen means that the press of that button of the pointer is still open, so the press was not delivered.
	PointerPressOpen
	// PointerHeld means that an open press of another pointer would share the state that the input changes, so it was not delivered.
	PointerHeld
	// PointerResizeEdge means that the press lies on a resize edge of the window, where AppKit tracks a press as a window resize, so it
	// was not delivered. Reason of ButtonHeld is the message of the refusal, which names the point and the edge.
	PointerResizeEdge
	// PointerInterrupted means that the press of a person ended the gesture of that pointer and button, so the drag or release was
	// not delivered. Reason of ButtonHeld is the message of the interruption, which names the press of the person and the point
	// where the gesture was released.
	PointerInterrupted
)

// ButtonHeld is the state of a rejection: for PointerButtonHeld what AppKit reported at the time of the rejection, for PointerHeld
// the pointer whose press rejected the input and the reason, for PointerResizeEdge and PointerInterrupted the message of the
// refusal, and for PointerRejected the reason that the platform names, empty on a platform that names none.
type ButtonHeld struct {
	// Mask is the value of NSEvent.pressedMouseButtons.
	Mask uint64
	// Frontmost is the frontmost application. It is nil when AppKit does not report a frontmost application.
	Frontmost *FrontmostApplication
	// Pointer is the pointer that holds the press of a PointerHeld rejection.
	Pointer string
	// Reason is the state that the press of Pointer holds, the message of a PointerResizeEdge or PointerInterrupted refusal, or the
	// reason of a PointerRejected refusal.
	Reason string
}

// FrontmostApplication is the frontmost application. BundleIdentifier is an empty string when there is no bundle identifier.
type FrontmostApplication struct {
	BundleIdentifier string
	PID              int
}

// Endpoint is the transport and the address of the local endpoint.
type Endpoint struct {
	// Transport is unix or pipe.
	Transport string
	Address   string
}

var (
	mu      sync.Mutex
	current Platform
)

// Register registers the implementation of the current operating system. A second registration fails.
func Register(p Platform) {
	mu.Lock()
	defer mu.Unlock()
	if current != nil {
		panic("platform: implementation registered twice")
	}
	current = p
}

// Current returns the registered implementation. It returns an error when no implementation is registered.
func Current() (Platform, error) {
	mu.Lock()
	defer mu.Unlock()
	if current == nil {
		return nil, errors.New("no platform implementation is registered")
	}
	return current, nil
}

// Substitute makes p the registered implementation and returns the function that registers the previous one again. A test of a
// package that imports the operating system packages observes through it the calls that reach the registered implementation;
// nil leaves no implementation registered.
func Substitute(p Platform) (restore func()) {
	mu.Lock()
	defer mu.Unlock()
	previous := current
	current = p
	return func() {
		mu.Lock()
		defer mu.Unlock()
		current = previous
	}
}

// RecordNative stores an event of the layer `native` with its level, its name and its fields. A system without a native
// library (Windows) records its observations through it in the host event log, with the names, classes and fields that the
// native library of the other systems stores (docs/spec/logging.md#writers). The host sets it in its initialization; until then
// a record is reported on the standard error.
var RecordNative = func(level, event string, fields map[string]any) {
	fmt.Fprintf(os.Stderr, "native event %s: the host has not set the recorder of the native events\n", event)
}

// Dispatcher passes the document commits and the messages that a web view announced on the UI thread to a handler outside the UI thread. A receiver can wait for the main
// thread, so the dispatcher returns to WebKit before it calls the handler.
//
// WebKit announces the commit of a web view and the messages of the later document in the order received. The handlers run in their own goroutines, so
// for the same web view, the message handler is called after the handling of the commit received before the message finished, and commits are also handled in the
// order received. This keeps the first request of a new document from running before the cleanup of the previous document. Another web view
// is not waited for.
type Dispatcher struct {
	// Receive receives the messages that the document of the web view sent.
	Receive func(identifier uint64, body string)
	// Committed receives that the web view started to show a new document, with its URL, which is empty for a document without one.
	Committed func(identifier uint64, url string)
	// Held is called with the web view number when a message starts to wait for the handling of an earlier commit of the same web view. It is the point at which a check observes
	// the hold, and it is not called when nil.
	Held func(identifier uint64)

	mu sync.Mutex
	// views is the order of the web views that have a commit in progress. It is cleared when every received commit is handled.
	views map[uint64]*documentOrder
}

// documentOrder is the number of commits received and the number of commits whose handling finished for one web view. changed is closed and recreated
// each time a handling finishes.
type documentOrder struct {
	received, handled uint64
	changed           chan struct{}
}

// wait waits until the number of commits of order whose handling finished is count.
func (d *Dispatcher) wait(order *documentOrder, count uint64) {
	for {
		d.mu.Lock()
		if order.handled >= count {
			d.mu.Unlock()
			return
		}
		changed := order.changed
		d.mu.Unlock()
		<-changed
	}
}

// Handle changes the receiver function. It is called on the UI thread when a web view is created, and Commit and Message on other threads read it inside the same
// lock.
func (d *Dispatcher) Handle(receive func(identifier uint64, body string), committed func(identifier uint64, url string)) {
	d.mu.Lock()
	d.Receive, d.Committed = receive, committed
	d.mu.Unlock()
}

// Commit passes a commit received on the UI thread to handler. It is called after the handling of the earlier commit of the same web view finished.
func (d *Dispatcher) Commit(identifier uint64, url string) {
	d.mu.Lock()
	handler := d.Committed
	if handler == nil {
		d.mu.Unlock()
		return
	}
	if d.views == nil {
		d.views = map[uint64]*documentOrder{}
	}
	order := d.views[identifier]
	if order == nil {
		order = &documentOrder{changed: make(chan struct{})}
		d.views[identifier] = order
	}
	order.received++
	count := order.received
	d.mu.Unlock()
	routine.Go("dispatcher-commit", func() {
		d.wait(order, count-1)
		handler(identifier, url)
		d.mu.Lock()
		order.handled = count
		close(order.changed)
		order.changed = make(chan struct{})
		if order.handled == order.received && d.views[identifier] == order {
			delete(d.views, identifier)
		}
		d.mu.Unlock()
	})
}

// Message passes a message received on the UI thread to handler. It is called after the handling of the commit of the same web view received before it finished.
func (d *Dispatcher) Message(identifier uint64, body string) {
	d.mu.Lock()
	handler := d.Receive
	if handler == nil {
		d.mu.Unlock()
		return
	}
	order := d.views[identifier]
	var count uint64
	if order != nil {
		count = order.received
	}
	d.mu.Unlock()
	routine.Go("dispatcher-message", func() {
		if order != nil {
			if d.Held != nil {
				d.Held(identifier)
			}
			d.wait(order, count)
		}
		handler(identifier, body)
	})
}

// LayoutRecord is the record of one layout transaction in a layout trace. The times are ms on the same clock as the display
// time of the recorded frames, and a stage that did not happen is NaN.
type LayoutRecord struct {
	Ticket                                 uint64
	Begun, Requested, Presented, Committed float64
	// CommitPath names what committed the transaction: "present" (the presentation of the host), "start" (the start
	// transaction of a new page), "view-join" (the presentation of the last joined view), "view-abandon" (the abandon of the
	// last joined view) or "cancel". It is empty when the transaction did not commit.
	CommitPath string
	// OpenAtCommit is the number of the other CATransaction pairs of the native code that were open at the commit. It is NaN
	// when the transaction did not commit.
	OpenAtCommit float64
	// Flushed is the time at which the outermost Core Animation transaction of the thread that carried the commit had been
	// sent to the render server: not later than Committed when the commit closed the outermost transaction, later when it
	// was nested in another open one. It is NaN when the transaction did not commit or the send was not observed.
	Flushed float64
	// Displayed is the display refresh that carried the commit to the screen: the refresh that follows Refreshed. It is NaN when
	// the transaction did not commit, its window was on no screen, or the trace ended before the first refresh callback of the
	// display of the window after Flushed.
	Displayed float64
	// Refreshed is the first display refresh at or after Flushed, on the refresh grid of that first callback (CADisplayLink
	// timestamp plus whole periods), whenever the callback was delivered, so Flushed against it tells how close to that refresh
	// the commit was sent. It is NaN when Displayed is.
	Refreshed float64
}

// ImageSupplier is the process of a supplier of transfer images that the host holds for the life of its transport
// (docs/spec/native-surfaces.md#image-frames-on-windows).
type ImageSupplier interface {
	Close() error
}

// ImageRefusal is the refusal of a transfer image: Reason is the answer of the image envelope, and Text names what the platform
// found (docs/spec/sidecars.md#image-envelope).
type ImageRefusal struct {
	Reason string
	Text   string
}

// ErrTransportViolation is the error of a receive whose bytes or descriptors violate the persistent transport, which ends the
// connection as a protocol violation (docs/spec/native-surfaces.md#image-frames-on-linux).
type ErrTransportViolation string

func (e ErrTransportViolation) Error() string { return string(e) }

// TopLayerItem is an item of the top layer of a window: its rectangle in the coordinates of the surface rectangles and its corner
// radius in points.
type TopLayerItem struct {
	X, Y, W, H, Radius float64
}

// ErrNoTopLayer is the refusal of a platform whose native top layer does not exist yet.
var ErrNoTopLayer = errors.New("the platform draws no native top layer")
