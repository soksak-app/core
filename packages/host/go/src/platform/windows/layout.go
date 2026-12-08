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
	"errors"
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
	settleWindow(window)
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
	settleWindow(window)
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
// at the call. done takes no failure, so a failed wait records its failure and calls done, because the caller waits for the readiness of
// the page and a wait that ended without a presentation is the end of that readiness. The trace records the request and the presentation
// under the preparation that started last. Call it on the UI thread.
func (implementation) AfterPresentation(window platform.Window, done func()) error {
	view, err := mainWebviewOf(window)
	if err != nil {
		return fmt.Errorf("native presentation: %w", err)
	}
	ticket := traceLayoutRequested()
	return view.afterPresentation(func(err error) {
		if err != nil {
			logError("native presentation", fmt.Sprintf("window %#x: %v", uintptr(window), err))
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

// presentation is a presentation that MainPresentation or FunctionPresentation made: the presentation wait of the main web view of
// window at the time that the wait runs, or with present the function that brings the content of a window without a main web view to
// the screen.
type presentation struct {
	window  platform.Window
	present func(presented func(error)) error
}

// presentations holds each presentation until the settled wait that takes it releases it, because its owner holds only its address.
var presentations = struct {
	sync.Mutex
	of map[unsafe.Pointer]*presentation
}{of: map[unsafe.Pointer]*presentation{}}

// keepPresentation holds made until a settled wait takes it and returns its address.
func keepPresentation(made *presentation) unsafe.Pointer {
	address := unsafe.Pointer(made)
	presentations.Lock()
	presentations.of[address] = made
	presentations.Unlock()
	return address
}

// MainPresentation makes the presentation of the main page of the window, which the caller owns until it passes it to AfterSettled.
// Call it on the UI thread.
func (implementation) MainPresentation(window platform.Window) (unsafe.Pointer, error) {
	if _, err := mainWebviewOf(window); err != nil {
		return nil, fmt.Errorf("native presentation: %w", err)
	}
	return keepPresentation(&presentation{window: window}), nil
}

// FunctionPresentation makes the presentation of a window without a main web view: the settled wait calls present on the UI thread
// each time that it asks for the presentation, and present answers once through its argument or returns its failure. The caller owns
// the presentation until it passes it to AfterSettled.
func (implementation) FunctionPresentation(present func(presented func(error)) error) (unsafe.Pointer, error) {
	if present == nil {
		return nil, errors.New("native presentation: a function presentation needs its function")
	}
	return keepPresentation(&presentation{present: present}), nil
}

// takePresentation removes the presentation at address and returns it, nil for an address that no presentation has.
func takePresentation(address unsafe.Pointer) *presentation {
	presentations.Lock()
	defer presentations.Unlock()
	made := presentations.of[address]
	delete(presentations.of, address)
	return made
}

// The stages of a settled wait, which the settle state names: the wait for the end of the transaction of the window, for the
// presentation, for the presentation of the shown native web views, and for the reveal of a window that waits for the first load of its
// main page.
const (
	settleTransaction  = "transaction"
	settlePresentation = "presentation"
	settleModals       = "modals"
	settleReveal       = "reveal"
)

// settledWait is a settled wait from its request to its answer.
type settledWait struct {
	window  uintptr
	present *presentation
	done    func(float64, error)
	stage   string
	started float64
}

// settling holds every settled wait that has not answered, in the order of the requests, with the stage of each, and injected tells
// that the next settled wait fails with the injected failure. The UI thread changes them, and the settle state reads them from any
// thread.
var settling struct {
	sync.Mutex
	waits    []*settledWait
	injected bool
}

// setStage records the stage of w.
func (w *settledWait) setStage(stage string) {
	settling.Lock()
	w.stage = stage
	settling.Unlock()
}

// InjectSettledFailure makes the next settled wait fail with the injected failure of the presentation, for the checks of that failure.
// Call it on the UI thread.
func (implementation) InjectSettledFailure(platform.Window) error {
	settling.Lock()
	settling.injected = true
	settling.Unlock()
	return nil
}

// AfterSettled takes the presentation present and calls done on the UI thread after the window settled and the presentation showed it:
// the wait waits while the window has an open transaction or preparations that wait for the next turn, asks the presentation, starts
// again when a transaction opened meanwhile, and waits for the reveal of a window whose reveal waits for the first load of its main
// page, because a cloaked window shows nothing. displayed is the time of the clock of the capture (ms) at the end of the presentation:
// the second animation frame of the page starts at the display refresh after the compositor took the update that the presentation
// asked for (framesCall), so its answer is the judgement that the screen shows the content. After the presentation the wait waits for
// the presentation update of each shown native web view of the window. Call it on the UI thread.
func (implementation) AfterSettled(window platform.Window, present unsafe.Pointer, done func(displayed float64, err error)) error {
	made := takePresentation(present)
	if done == nil {
		return errors.New("native presentation: the settled wait has no answer function")
	}
	settling.Lock()
	injected := settling.injected
	settling.injected = false
	settling.Unlock()
	var failure error
	switch {
	case injected:
		failure = errors.New("injected native presentation failure")
	case made == nil:
		failure = errors.New("the settled wait has no presentation")
	case !isWindow(uintptr(window)):
		failure = errors.New("the settled wait has no window")
	}
	if failure != nil {
		done(0, failure)
		return nil
	}
	wait := &settledWait{window: uintptr(window), present: made, done: done, started: layoutClock()}
	settling.Lock()
	settling.waits = append(settling.waits, wait)
	settling.Unlock()
	wait.settle()
	return nil
}

// isWindow tells whether the handle names a window.
func isWindow(window uintptr) bool {
	// default: IsWindow answers whether the handle names a window and sets no error.
	exists, _, _ := procIsWindow.Call(window)
	return exists != 0
}

// layoutIdle tells whether window has no open transaction and no preparation that waits for the next turn.
func layoutIdle(window uintptr) bool {
	layouts.Lock()
	defer layouts.Unlock()
	_, starting := layouts.starting[window]
	return layouts.open[window] == nil && !starting
}

// settle runs the wait from its first stage: it waits for the end of the transactions of the window, which settleWindow resumes, or
// asks the presentation.
func (w *settledWait) settle() {
	if !layoutIdle(w.window) {
		w.setStage(settleTransaction)
		return
	}
	w.setStage(settlePresentation)
	answered := false
	presented := func(err error) {
		if answered {
			return
		}
		answered = true
		w.presented(err)
	}
	if w.present.present != nil {
		// An answer within the call runs on the UI thread, which calls the function; a later answer may come on another thread, so the
		// wait goes on in a later step of the UI thread.
		calling := true
		defer func() { calling = false }()
		if err := w.present.present(func(err error) {
			if calling {
				presented(err)
				return
			}
			if postErr := post(func() { presented(err) }); postErr != nil {
				logError("native presentation", fmt.Sprintf("window %#x: %v", w.window, postErr))
			}
		}); err != nil {
			presented(err)
		}
		return
	}
	view, err := mainWebviewOf(w.present.window)
	if err == nil {
		err = view.afterPresentation(presented)
	}
	if err != nil {
		presented(fmt.Errorf("native presentation: %w", err))
	}
}

// presented goes on after the presentation: a failure ends the wait, a transaction that opened meanwhile is settled first and the
// presentation asked again, and the presentation update of each shown native web view of the window is waited for.
func (w *settledWait) presented(err error) {
	if err != nil {
		w.answer(0, err)
		return
	}
	if !layoutIdle(w.window) {
		w.setStage(settleTransaction)
		return
	}
	w.setStage(settleModals)
	shown := shownAddedWebviews(w.window)
	if len(shown) == 0 {
		w.reveal()
		return
	}
	remaining := len(shown)
	var failure error
	for _, view := range shown {
		ended := func(err error) {
			// A modal that closed or was hidden before it presented shows nothing, so its failure fails no wait.
			if err != nil && failure == nil && view.showing() {
				failure = fmt.Errorf("a modal web view presented nothing: %w", err)
			}
			remaining--
			if remaining == 0 {
				w.modalsPresented(failure)
			}
		}
		if err := callDevToolsOn(view.core, framesCall, ended); err != nil {
			ended(err)
		}
	}
}

// modalsPresented goes on after the presentations of the shown native web views: a failure of a modal that is still shown ends the
// wait, a transaction that opened meanwhile is settled first, and a reveal that waits is waited for.
func (w *settledWait) modalsPresented(failure error) {
	if failure != nil {
		w.answer(0, failure)
		return
	}
	if !layoutIdle(w.window) {
		w.setStage(settleTransaction)
		return
	}
	w.reveal()
}

// reveal waits for the reveal of a window that waits for the first load of its main page and answers the time of its end.
func (w *settledWait) reveal() {
	w.setStage(settleReveal)
	if afterReveal(w.window, func(err error) {
		if err != nil {
			w.answer(0, err)
			return
		}
		w.answer(layoutClock(), nil)
	}) {
		return
	}
	w.answer(layoutClock(), nil)
}

// answer ends the wait with its answer.
func (w *settledWait) answer(displayed float64, err error) {
	settling.Lock()
	settling.waits = slices.DeleteFunc(settling.waits, func(wait *settledWait) bool { return wait == w })
	settling.Unlock()
	w.done(displayed, err)
}

// settleWindow resumes the settled waits of window that wait for the end of its transactions once it has none. It runs on the UI
// thread after a transaction of the window ended and after its waiting preparations started.
func settleWindow(window uintptr) {
	if !layoutIdle(window) {
		return
	}
	settling.Lock()
	var resumed []*settledWait
	for _, wait := range settling.waits {
		if wait.window == window && wait.stage == settleTransaction {
			resumed = append(resumed, wait)
		}
	}
	settling.Unlock()
	for _, wait := range resumed {
		wait.settle()
	}
}

var procCreateDXGIFactory1 = sys.NewLazySystemDLL("dxgi.dll").NewProc("CreateDXGIFactory1")

// iidDXGIFactory1 is the interface identifier of IDXGIFactory1.
var iidDXGIFactory1 = sys.GUID{Data1: 0x770aae78, Data2: 0xf26f, Data3: 0x4dba, Data4: [8]byte{0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87}}

// The vtable slots of the DXGI interfaces that the refresh wait calls (dxgi.h), and DXGI_ERROR_NOT_FOUND, the answer of an enumeration
// after its last item.
const (
	factoryEnumAdapters  = 7  // IDXGIFactory.EnumAdapters
	adapterEnumOutputs   = 7  // IDXGIAdapter.EnumOutputs
	outputGetDesc        = 7  // IDXGIOutput.GetDesc
	outputWaitForVBlank  = 10 // IDXGIOutput.WaitForVBlank
	dxgiErrorNotFound    = 0x887A0002
	noScreenRefreshError = "the window is on no screen"
)

// outputDesc is a DXGI_OUTPUT_DESC of the system.
type outputDesc struct {
	deviceName [32]uint16
	desktop    rect
	attached   int32
	rotation   uint32
	monitor    uintptr
}

// AfterRefresh calls done once on the UI thread after the next vertical blank of the output that shows window, with the target time of
// the refresh after it (ms, the clock of the capture): the time of the blank plus the refresh period of the rate of the monitor, which
// it reads at the blank (docs/spec/native-surfaces.md#windows). The wait runs on a goroutine, because WaitForVBlank holds its thread
// until the blank. A window that is not shown, a destroyed one among them, or that is on no monitor answers that it is on no screen at
// once. Call it on the UI thread.
func (implementation) AfterRefresh(window platform.Window, done func(refreshed float64, err error)) error {
	if done == nil {
		return errors.New("display refresh wait: the wait has no answer function")
	}
	handle := uintptr(window)
	// default: IsWindowVisible answers whether the window and its ancestors are shown, 0 for a handle of no window, and sets no error.
	visible, _, _ := procIsWindowVisible.Call(handle)
	// default: MonitorFromWindow with MONITOR_DEFAULTTONULL answers 0 for a window on no monitor and sets no error.
	monitor, _, _ := procMonitorFromWindow.Call(handle, monitorDefaultToNull)
	if visible == 0 || monitor == 0 {
		done(0, errors.New(noScreenRefreshError))
		return nil
	}
	go func() {
		target, err := waitForRefresh(monitor)
		if postErr := post(func() { done(target, err) }); postErr != nil {
			logError("display refresh wait", fmt.Sprintf("window %#x: %v", handle, postErr))
		}
	}()
	return nil
}

// waitForRefresh waits for the next vertical blank of the DXGI output of monitor and returns the target time of the refresh after it on
// the clock of the capture (ms).
func waitForRefresh(monitor uintptr) (float64, error) {
	output, err := monitorOutput(monitor)
	if err != nil {
		return 0, err
	}
	defer comCall(output, slotRelease)
	if result := comCall(output, outputWaitForVBlank); failedResult(result) {
		return 0, resultError("IDXGIOutput.WaitForVBlank", result)
	}
	blank, err := (implementation{}).MonotonicNanos()
	if err != nil {
		return 0, err
	}
	rate, err := monitorRefreshRate(monitor)
	if err != nil {
		return 0, err
	}
	if rate == nil {
		return 0, fmt.Errorf("the monitor %#x reports no refresh rate", monitor)
	}
	return float64(blank)/1e6 + 1000/float64(*rate), nil
}

// monitorOutput returns the DXGI output of monitor among the outputs of every adapter, which the caller releases.
func monitorOutput(monitor uintptr) (uintptr, error) {
	var factory uintptr
	// default: CreateDXGIFactory1 reports its failure in the HRESULT that it returns, not through GetLastError.
	if result, _, _ := procCreateDXGIFactory1.Call(uintptr(unsafe.Pointer(&iidDXGIFactory1)), uintptr(unsafe.Pointer(&factory))); failedResult(result) {
		return 0, resultError("CreateDXGIFactory1", result)
	}
	defer comCall(factory, slotRelease)
	for index := uintptr(0); ; index++ {
		var adapter uintptr
		result := comCall(factory, factoryEnumAdapters, index, uintptr(unsafe.Pointer(&adapter)))
		if uint32(result) == dxgiErrorNotFound {
			return 0, fmt.Errorf("the monitor %#x has no DXGI output", monitor)
		}
		if failedResult(result) {
			return 0, resultError("IDXGIFactory.EnumAdapters", result)
		}
		output, err := adapterOutput(adapter, monitor)
		comCall(adapter, slotRelease)
		if err != nil || output != 0 {
			return output, err
		}
	}
}

// adapterOutput returns the output of adapter whose monitor is monitor, which the caller releases, or 0 when the adapter has none.
func adapterOutput(adapter, monitor uintptr) (uintptr, error) {
	for index := uintptr(0); ; index++ {
		var output uintptr
		result := comCall(adapter, adapterEnumOutputs, index, uintptr(unsafe.Pointer(&output)))
		if uint32(result) == dxgiErrorNotFound {
			return 0, nil
		}
		if failedResult(result) {
			return 0, resultError("IDXGIAdapter.EnumOutputs", result)
		}
		var desc outputDesc
		if result := comCall(output, outputGetDesc, uintptr(unsafe.Pointer(&desc))); failedResult(result) {
			comCall(output, slotRelease)
			return 0, resultError("IDXGIOutput.GetDesc", result)
		}
		if desc.monitor == monitor {
			return output, nil
		}
		comCall(output, slotRelease)
	}
}
