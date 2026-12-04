//go:build windows

package windows

// The layout transactions of the windows and the presentation waits of the main page of a window on Windows
// (docs/spec/native-surfaces.md#layout-transaction), with the rules of the native library of the other systems (surface_layout.c on
// Linux). A window is its HWND. Each window owns its transaction: a preparation opens it or extends it in the turn of its request, and
// waits for its end after the page posted the drawing notice of the open preparation; the waiting preparations start in their order in
// the next turn of the message queue of the window, a message that the window posts to itself. A commit, a cancel and the destruction
// of the window end the transaction. Windows has no document view and no surface host yet (F1798-90-8-1, F1798-90-8-3), so no view
// joins a transaction, a commit ends its transaction at once, and no hold of the input of a window stands that a press or a key down
// would end. Call every function on the UI thread, which owns the windows.

import (
	"fmt"
	"math"
	"os"
	"slices"
	"sync"
	"syscall"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sys "golang.org/x/sys/windows"
)

var procRegisterWindowMessageW = user32.NewProc("RegisterWindowMessageW")

// layoutSubclass is the identifier of the subclass procedure that starts the waiting preparations of a window and cancels its
// transaction at its destruction.
const layoutSubclass = 0x736f6b6c

// The commit paths of the trace (platform.LayoutRecord.CommitPath) that the transactions of Windows take.
const (
	commitPresent = "present"
	commitCancel  = "cancel"
)

// layoutRequest is a preparation of a window that waits to start, and its answer.
type layoutRequest struct {
	ticket uint64
	ready  func(allowed bool)
}

// windowLayout is the open layout transaction of one window: its preparation, whether the page posted the drawing notice of that
// preparation, the preparations of the window that wait for the end of the transaction, and the earlier preparations that the
// transaction took over, whose changes its commit ends too.
type windowLayout struct {
	preparation uint64
	presenting  bool
	waiting     []layoutRequest
	carried     []uint64
}

// layouts holds the open transaction of each window; the preparations of each window whose transaction ended and that start in the
// next turn of the message queue of the window, in their order, a window being present from the post of its start message until that
// message runs; the observer of ObserveLayout and the functions of WatchLayoutEnds; and the layout trace with the preparation that
// started last, which a diagnostic build records (capture_diagnostics.go) and no other build starts.
var layouts = struct {
	sync.Mutex
	open            map[uintptr]*windowLayout
	starting        map[uintptr][]layoutRequest
	started, ended  func(platform.Window)
	endWatchers     []func(platform.Window)
	trace           []platform.LayoutRecord
	tracing         bool
	lastPreparation uint64
}{open: map[uintptr]*windowLayout{}, starting: map[uintptr][]layoutRequest{}}

// layoutStartMessage is the message that a window posts to itself to start its waiting preparations in the next turn of its message
// queue. The message is registered, so no message of the framework that owns the window has its number.
var layoutStartMessage = sync.OnceValues(func() (uintptr, error) {
	name, err := sys.UTF16PtrFromString("soksak-layout-start")
	if err != nil {
		return 0, err
	}
	message, _, err := procRegisterWindowMessageW.Call(uintptr(unsafe.Pointer(name)))
	if message == 0 {
		return 0, fmt.Errorf("layout start message: %w", err)
	}
	return message, nil
})

// ObserveLayout registers the observer of the layout transactions in place of the earlier one: started runs when a preparation of a
// window starts, and ended when the transaction of the window ends.
func (implementation) ObserveLayout(started, ended func(platform.Window)) error {
	layouts.Lock()
	layouts.started, layouts.ended = started, ended
	layouts.Unlock()
	return nil
}

// WatchLayoutEnds calls ended each time a layout transaction of a window ends, beside the observer of ObserveLayout.
func (implementation) WatchLayoutEnds(ended func(platform.Window)) error {
	layouts.Lock()
	layouts.endWatchers = append(layouts.endWatchers, ended)
	layouts.Unlock()
	return nil
}

// BeginLayout starts the preparation ticket of window and calls ready with whether it started: at once when the window has no
// transaction or the commit of its transaction has not begun, or after the end of the transaction when the page posted the drawing
// notice of the open preparation. A window that is no window is refused with an error.
func (implementation) BeginLayout(window platform.Window, ticket uint64, ready func(bool)) error {
	if _, err := layoutStartMessage(); err != nil {
		return err
	}
	// Each call subclasses the window again, which keeps the one subclass of layoutSubclass.
	// default: SetWindowSubclass reports its failure in its result alone and sets no error that GetLastError reads.
	if done, _, _ := procSetWindowSubclass.Call(uintptr(window), layoutProcedure(), layoutSubclass, 0); done == 0 {
		return fmt.Errorf("the window %#x was not subclassed for its layout transactions", uintptr(window))
	}
	request := layoutRequest{ticket: ticket, ready: ready}
	layouts.Lock()
	if queued, scheduled := layouts.starting[uintptr(window)]; scheduled {
		layouts.starting[uintptr(window)] = append(queued, request)
		layouts.Unlock()
		return nil
	}
	layouts.Unlock()
	beginRequest(uintptr(window), request)
	return nil
}

func beginRequest(window uintptr, request layoutRequest) {
	layouts.Lock()
	if layout := layouts.open[window]; layout != nil && layout.presenting {
		layout.waiting = append(layout.waiting, request)
		layouts.Unlock()
		return
	}
	layouts.Unlock()
	startLayout(window, request)
}

func startLayout(window uintptr, request layoutRequest) {
	presenting := drawnBefore(window, request.ticket)
	layouts.Lock()
	layout := layouts.open[window]
	if layout == nil {
		layout = &windowLayout{}
		layouts.open[window] = layout
	}
	if layout.preparation != 0 && layout.preparation != request.ticket {
		layout.carried = append(layout.carried, layout.preparation)
	}
	layout.preparation = request.ticket
	layout.presenting = presenting
	layouts.lastPreparation = request.ticket
	traceLayout(request.ticket, func(record *platform.LayoutRecord) { record.Begun = layoutClock() })
	started := layouts.started
	layouts.Unlock()
	if started != nil {
		started(platform.Window(window))
	}
	request.ready(true)
}

// drawnBefore tells whether the drawing notice of ticket of the page of window arrived before a wait asked for it; false for a window
// without a web view, which receives no notice.
func drawnBefore(window uintptr, ticket uint64) bool {
	webviewsMu.Lock()
	defer webviewsMu.Unlock()
	view := webviews[window]
	return view != nil && view.drawn[ticket]
}

// layoutDrawnNoticed records the drawing notice of ticket of the main page of window: when ticket is the open preparation, its drawing
// is in the document, so a later preparation of the window waits for the end of the transaction instead of taking it over.
func layoutDrawnNoticed(window uintptr, ticket uint64) {
	layouts.Lock()
	if layout := layouts.open[window]; layout != nil && layout.preparation == ticket {
		layout.presenting = true
	}
	layouts.Unlock()
}

// finishLayout ends the open transaction of window through path: the trace records the path, the observer and the functions of
// WatchLayoutEnds learn of the end, and the preparations of the window that waited for it start in the next turn.
func finishLayout(window uintptr, path string) {
	layouts.Lock()
	layout := layouts.open[window]
	if layout == nil {
		layouts.Unlock()
		return
	}
	delete(layouts.open, window)
	if layouts.tracing {
		committed := layoutClock()
		for _, ticket := range append(layout.carried, layout.preparation) {
			traceLayout(ticket, func(record *platform.LayoutRecord) {
				record.Committed, record.CommitPath, record.OpenAtCommit = committed, path, 0
			})
		}
	}
	ended, watchers := layouts.ended, slices.Clone(layouts.endWatchers)
	layouts.Unlock()
	if ended != nil {
		ended(platform.Window(window))
	}
	for _, watch := range watchers {
		watch(platform.Window(window))
	}
	startWaiting(window, layout.waiting)
}

// startWaiting queues requests to start in the next turn of the message queue of window, behind the preparations that already wait
// for it.
func startWaiting(window uintptr, requests []layoutRequest) {
	if len(requests) == 0 {
		return
	}
	layouts.Lock()
	_, scheduled := layouts.starting[window]
	layouts.starting[window] = append(layouts.starting[window], requests...)
	layouts.Unlock()
	if scheduled {
		return
	}
	message, err := layoutStartMessage()
	if err == nil {
		if posted, _, postErr := procPostMessageW.Call(window, message, 0, 0); posted == 0 {
			err = fmt.Errorf("layout start message: %w", postErr)
		}
	}
	if err == nil {
		return
	}
	// A preparation that cannot start in a later turn is refused, as a cancel refuses it.
	fmt.Fprintf(os.Stderr, "surface layout: window %#x: %v\n", window, err)
	layouts.Lock()
	refused := layouts.starting[window]
	delete(layouts.starting, window)
	layouts.Unlock()
	for _, request := range refused {
		request.ready(false)
	}
}

// startQueuedLayouts starts the preparations of window that waited for the end of its transaction, in the turn after that end.
func startQueuedLayouts(window uintptr) {
	layouts.Lock()
	next := layouts.starting[window]
	delete(layouts.starting, window)
	layouts.Unlock()
	for _, request := range next {
		beginRequest(window, request)
	}
}

// refuseLayouts refuses the preparations of window that wait for the next turn and those that wait for the end of its transaction;
// with exact, only the ones of ticket.
func refuseLayouts(window uintptr, exact bool, ticket uint64) {
	named := func(request layoutRequest) bool { return !exact || request.ticket == ticket }
	var refused []layoutRequest
	keep := func(requests []layoutRequest) []layoutRequest {
		var kept []layoutRequest
		for _, request := range requests {
			if named(request) {
				refused = append(refused, request)
			} else {
				kept = append(kept, request)
			}
		}
		return kept
	}
	layouts.Lock()
	if queued, scheduled := layouts.starting[window]; scheduled {
		layouts.starting[window] = keep(queued)
	}
	if layout := layouts.open[window]; layout != nil {
		layout.waiting = keep(layout.waiting)
	}
	layouts.Unlock()
	for _, request := range refused {
		request.ready(false)
	}
}

// openPreparation tells whether ticket is the preparation of the open transaction of window.
func openPreparation(window uintptr, ticket uint64) bool {
	layouts.Lock()
	defer layouts.Unlock()
	layout := layouts.open[window]
	return layout != nil && layout.preparation == ticket
}

// CommitLayout commits the transaction of window when ticket is its preparation and returns whether it did. No view joins a
// transaction on Windows, so the commit ends the transaction at once.
func (implementation) CommitLayout(window platform.Window, ticket uint64) bool {
	if !openPreparation(uintptr(window), ticket) {
		return false
	}
	finishLayout(uintptr(window), commitPresent)
	return true
}

// CancelLayout cancels the transaction of window and refuses its waiting preparations. A window without a transaction has nothing to
// cancel.
func (implementation) CancelLayout(window platform.Window) error {
	cancelLayouts(uintptr(window))
	return nil
}

func cancelLayouts(window uintptr) {
	refuseLayouts(window, false, 0)
	finishLayout(window, commitCancel)
}

// CancelLayoutTicket cancels only the waiting or open preparation ticket of window.
func (implementation) CancelLayoutTicket(window platform.Window, ticket uint64) error {
	refuseLayouts(uintptr(window), true, ticket)
	if openPreparation(uintptr(window), ticket) {
		finishLayout(uintptr(window), commitCancel)
	}
	return nil
}

// JoinView joins view to the open transaction of window with ticket. joined is false when no transaction of ticket is open, as on the
// other systems; a view of an open transaction is refused, because Windows has no document view whose presentation the commit waits
// for (F1798-90-8-3).
func (implementation) JoinView(window platform.Window, ticket uint64, _ unsafe.Pointer, _ func(), _ func(string)) (func() error, bool, error) {
	if !openPreparation(uintptr(window), ticket) {
		return nil, false, nil
	}
	return nil, false, unsupported("view presentation wait")
}

// layoutProcedure is the subclass procedure of a window with a layout state: the start message starts its waiting preparations, and
// its destruction cancels its transaction and refuses its waiting preparations, so a window that closes leaves no transaction behind.
var layoutProcedure = sync.OnceValue(func() uintptr {
	var procedure uintptr
	procedure = syscall.NewCallback(func(window, message, wParam, lParam, _, _ uintptr) uintptr {
		if start, err := layoutStartMessage(); err == nil && message == start {
			startQueuedLayouts(window)
			return 0
		}
		if message == wmDestroy {
			cancelLayouts(window)
			// default: the removal of a subclass that the system already removed fails, and the window leaves either way.
			procRemoveWindowSubclass.Call(window, procedure, layoutSubclass)
		}
		// default: DefSubclassProc answers the message, and its value is the whole answer.
		result, _, _ := procDefSubclassProc.Call(window, message, wParam, lParam)
		return result
	})
	return procedure
})

// layoutClock is the time of the clock of the capture in ms, or NaN with the failure written to standard error.
func layoutClock() float64 {
	now, err := (implementation{}).MonotonicNanos()
	if err != nil {
		fmt.Fprintf(os.Stderr, "surface layout trace: %v\n", err)
		return math.NaN()
	}
	return float64(now) / 1e6
}

// traceLayout changes the record of ticket while a trace runs, which it adds with no stage when the trace has none. Call it with
// layouts locked. Windows holds no Core Animation transaction and observes no paint after a commit, so open at commit is 0 and
// flushed, displayed and refreshed stay NaN.
func traceLayout(ticket uint64, change func(record *platform.LayoutRecord)) {
	if !layouts.tracing {
		return
	}
	for at := len(layouts.trace) - 1; at >= 0; at-- {
		if layouts.trace[at].Ticket == ticket {
			change(&layouts.trace[at])
			return
		}
	}
	nan := math.NaN()
	layouts.trace = append(layouts.trace, platform.LayoutRecord{Ticket: ticket, Begun: nan, Requested: nan, Presented: nan,
		Committed: nan, OpenAtCommit: nan, Flushed: nan, Displayed: nan, Refreshed: nan})
	change(&layouts.trace[len(layouts.trace)-1])
}

// traceLayoutPresented records the presentation of ticket; when a transaction checks the presentation several times, the last check
// is kept.
func traceLayoutPresented(ticket uint64) {
	layouts.Lock()
	defer layouts.Unlock()
	if layouts.tracing {
		traceLayout(ticket, func(record *platform.LayoutRecord) { record.Presented = layoutClock() })
	}
}

// traceLayoutRequested records the request of a presentation check under the preparation that started last and returns that
// preparation.
func traceLayoutRequested() uint64 {
	layouts.Lock()
	defer layouts.Unlock()
	ticket := layouts.lastPreparation
	if layouts.tracing {
		traceLayout(ticket, func(record *platform.LayoutRecord) { record.Requested = layoutClock() })
	}
	return ticket
}

// framesCall asks the page for the start of its second animation frame after the call. The rendering update of the first frame shows
// the state of the document at the call; the second frame starts at the display refresh after the compositor took that update, so its
// start is the judgement that the window presented the update, by the frames that the display of the window delivered and at any
// refresh rate. A page whose window shows nothing, minimized or hidden, runs no animation frame, so the wait ends when it shows again.
var framesCall = newCall("Runtime.evaluate", map[string]any{
	"expression":   "new Promise((presented) => requestAnimationFrame(() => requestAnimationFrame(() => presented())))",
	"awaitPromise": true,
})

// afterPresentation calls done on the UI thread after the page of the web view presented the rendering update that shows the state of
// its document at the call, or with the failure of the wait, such as the navigation that replaced the document.
func (v *nativeWebview) afterPresentation(done func(error)) error {
	return v.callDevTools(framesCall, func(err error) {
		if err != nil {
			done(fmt.Errorf("presentation wait: %w", err))
			return
		}
		done(nil)
	})
}

// AfterPresentation calls done on the UI thread after the main page of the window presented the rendering update that shows its document
// at the call. done takes no failure, so a failed wait writes its failure to standard error and calls done, because the caller waits for
// the readiness of the page and a wait that ended without a presentation is the end of that readiness. The trace records the request
// and the presentation under the preparation that started last. Call it on the UI thread.
func (implementation) AfterPresentation(window platform.Window, done func()) error {
	view, err := mainWebviewOf(window)
	if err != nil {
		return fmt.Errorf("native presentation: %w", err)
	}
	ticket := traceLayoutRequested()
	return view.afterPresentation(func(err error) {
		if err != nil {
			fmt.Fprintf(os.Stderr, "native presentation: window %#x: %v\n", uintptr(window), err)
		} else {
			traceLayoutPresented(ticket)
		}
		done()
	})
}

// AfterDrawn calls done on the UI thread after the main page of the window presented the rendering update that shows the drawing of the
// preparation ticket, or with the failure of the wait: the presentation that follows the drawing notice of the ticket, which the page
// posts as a web message (drawing_notice.go). A window that closes first ends the wait with its failure. The trace records the
// presentation of ticket. Call it on the UI thread.
func (implementation) AfterDrawn(window platform.Window, ticket uint64, done func(error)) error {
	view, err := mainWebviewOf(window)
	if err != nil {
		return fmt.Errorf("drawing presentation: %w", err)
	}
	view.afterDrawn(ticket, func(err error) {
		if err == nil {
			traceLayoutPresented(ticket)
		}
		done(err)
	})
	return nil
}

// presentation is the presentation of the main page of a window that MainPresentation made: its wait is the presentation wait of the
// main web view of the window at the time that the wait runs.
type presentation struct{ window platform.Window }

// presentations holds each presentation until the settled wait that takes it releases it, because its owner holds only its address.
var presentations = struct {
	sync.Mutex
	of map[unsafe.Pointer]*presentation
}{of: map[unsafe.Pointer]*presentation{}}

// MainPresentation makes the presentation of the main page of the window, which the caller owns until it passes it to AfterSettled.
// Call it on the UI thread.
func (implementation) MainPresentation(window platform.Window) (unsafe.Pointer, error) {
	if _, err := mainWebviewOf(window); err != nil {
		return nil, fmt.Errorf("native presentation: %w", err)
	}
	made := &presentation{window: window}
	address := unsafe.Pointer(made)
	presentations.Lock()
	presentations.of[address] = made
	presentations.Unlock()
	return address, nil
}

// AfterSettled takes the presentation present, which MainPresentation made, and releases it: the platform has no settled wait yet.
func (implementation) AfterSettled(_ platform.Window, present unsafe.Pointer, _ func(float64, error)) error {
	releasePresentation(present)
	return unsupported("native presentation")
}

// releasePresentation releases the presentation at address.
func releasePresentation(address unsafe.Pointer) {
	presentations.Lock()
	delete(presentations.of, address)
	presentations.Unlock()
}
