//go:build linux

package linux

// The layout transactions of the windows, their presentation waits and the start of a page of a window through the native
// library (host_api_layout.h, docs/spec/native-surfaces.md#layout-transaction). A window is the address of its `GtkWindow`. Each
// wait hands the library the handle of its function, which the host callback of the wait deletes on the thread that runs the
// default GLib main context: native_layout_ready, native_presentation_done, native_drawn_done and native_settled_done once each,
// and native_join_ended once for a join that presents or that ends by itself. A join that an abandon or a cancel ends gets no
// callback, so its handle is deleted by the abandon or by the end of the transaction of its window, which the library reports
// after every join of the transaction ended.

import (
	"errors"
	"sync"
	"unsafe"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var (
	nativeLayoutObserve                   func()
	nativeWindowStartPage                 func(window uintptr, ticket uint64, height float64, callback uintptr)
	nativeWindowLayoutBegin               func(window uintptr, ticket uint64, callback uintptr)
	mainSurfaceLayoutCommit               func(window uintptr, ticket uint64) bool
	mainSurfaceLayoutCancel               func(window uintptr)
	mainSurfaceLayoutCancelTicket         func(window uintptr, ticket uint64)
	nativeWindowJoinView                  func(window uintptr, ticket uint64, view unsafe.Pointer, callback uintptr) bool
	mainSurfaceLayoutAbandonView          func(window uintptr, view unsafe.Pointer) bool
	nativeWebviewAfterPresentation        func(view unsafe.Pointer, callback uintptr) bool
	nativeWindowAfterPresentation         func(window, callback uintptr) bool
	nativeWindowAfterDrawn                func(window uintptr, ticket uint64, callback uintptr) bool
	nativeWindowMainPresentation          func(window uintptr) unsafe.Pointer
	nativeWindowAfterSettled              func(window uintptr, present unsafe.Pointer, callback uintptr)
	nativeWindowAfterRefresh              func(window, callback uintptr)
	nativeFunctionPresentation            func(present uintptr) unsafe.Pointer
	mainSpHostPresentationComplete        func(completion unsafe.Pointer, failure *byte)
	mainSurfaceLayoutInjectSettledFailure func()
)

func init() {
	bind("nativeLayoutObserve", &nativeLayoutObserve)
	bind("nativeWindowStartPage", &nativeWindowStartPage)
	bind("nativeWindowLayoutBegin", &nativeWindowLayoutBegin)
	bind("main_surfaceLayoutCommit", &mainSurfaceLayoutCommit)
	bind("main_surfaceLayoutCancel", &mainSurfaceLayoutCancel)
	bind("main_surfaceLayoutCancelTicket", &mainSurfaceLayoutCancelTicket)
	bind("nativeWindowJoinView", &nativeWindowJoinView)
	bind("main_surfaceLayoutAbandonView", &mainSurfaceLayoutAbandonView)
	bind("nativeWebviewAfterPresentation", &nativeWebviewAfterPresentation)
	bind("nativeWindowAfterPresentation", &nativeWindowAfterPresentation)
	bind("nativeWindowAfterDrawn", &nativeWindowAfterDrawn)
	bind("nativeWindowMainPresentation", &nativeWindowMainPresentation)
	bind("nativeWindowAfterSettled", &nativeWindowAfterSettled)
	bind("nativeWindowAfterRefresh", &nativeWindowAfterRefresh)
	bind("nativeFunctionPresentation", &nativeFunctionPresentation)
	bind("main_sp_host_presentation_complete", &mainSpHostPresentationComplete)
	bind("main_surfaceLayoutInjectSettledFailure", &mainSurfaceLayoutInjectSettledFailure)
}

func (implementation) BeginLayout(window platform.Window, ticket uint64, ready func(bool)) error {
	nativeWindowLayoutBegin(uintptr(window), ticket, uintptr(handles.NewHandle(ready)))
	return nil
}

// layoutReady is the callback native_layout_ready.
func layoutReady(context uintptr, allowed bool) {
	handle := handles.Handle(context)
	ready := handle.Value().(func(bool))
	handle.Delete()
	ready(allowed)
}

func (implementation) CommitLayout(window platform.Window, ticket uint64) bool {
	return mainSurfaceLayoutCommit(uintptr(window), ticket)
}

func (implementation) CancelLayout(window platform.Window) error {
	mainSurfaceLayoutCancel(uintptr(window))
	return nil
}

func (implementation) CancelLayoutTicket(window platform.Window, ticket uint64) error {
	mainSurfaceLayoutCancelTicket(uintptr(window), ticket)
	return nil
}

// joins holds the window of the handle of each join that has not ended.
var joins = struct {
	sync.Mutex
	windows map[handles.Handle]uintptr
}{windows: map[handles.Handle]uintptr{}}

// takeJoin removes the handle of a join from the joins that have not ended and reports whether it had not ended.
func takeJoin(handle handles.Handle) bool {
	joins.Lock()
	defer joins.Unlock()
	if _, open := joins.windows[handle]; !open {
		return false
	}
	delete(joins.windows, handle)
	return true
}

// takeJoins removes the handles of the joins of window, which the end of its transaction ended without a callback.
func takeJoins(window uintptr) []handles.Handle {
	joins.Lock()
	defer joins.Unlock()
	var ended []handles.Handle
	for handle, owner := range joins.windows {
		if owner == window {
			ended = append(ended, handle)
			delete(joins.windows, handle)
		}
	}
	return ended
}

// JoinView joins view to the open transaction of window with ticket. presented runs when the view presents, and endedBy with the
// reason of an end that the host did not ask for. The returned abandon ends the join without a presentation; joined is false when
// no transaction of ticket is open or its commit has begun.
func (implementation) JoinView(window platform.Window, ticket uint64, view unsafe.Pointer, presented func(), endedBy func(reason string)) (func() error, bool, error) {
	handle := handles.NewHandle(func(reason string) {
		if reason == "" {
			presented()
			return
		}
		endedBy(reason)
	})
	joins.Lock()
	joins.windows[handle] = uintptr(window)
	joins.Unlock()
	if !nativeWindowJoinView(uintptr(window), ticket, view, uintptr(handle)) {
		takeJoin(handle)
		handle.Delete()
		return nil, false, nil
	}
	abandon := func() error {
		// A join whose view presented or whose transaction ended has nothing to abandon.
		if !takeJoin(handle) {
			return nil
		}
		handle.Delete()
		if !mainSurfaceLayoutAbandonView(uintptr(window), view) {
			return errors.New("the native layout transaction has no open join of the view")
		}
		return nil
	}
	return abandon, true, nil
}

// joinEnded is the callback native_join_ended: it runs the function of the join with no reason for its presentation, or with
// the reason of an end of its own, once.
func joinEnded(context uintptr, reason *byte) {
	handle := handles.Handle(context)
	if !takeJoin(handle) {
		panic("native callback native_join_ended arrived for a join that already ended or was never made")
	}
	ended := handle.Value().(func(string))
	handle.Delete()
	ended(goString(reason))
}

// AfterViewPresentation calls presented after the presentation update of the web view view.
func (implementation) AfterViewPresentation(view unsafe.Pointer, presented func()) bool {
	handle := handles.NewHandle(presented)
	if !nativeWebviewAfterPresentation(view, uintptr(handle)) {
		handle.Delete()
		return false
	}
	return true
}

// AfterPresentation calls done after the next presentation update of the main web view of window.
func (implementation) AfterPresentation(window platform.Window, done func()) error {
	handle := handles.NewHandle(done)
	if !nativeWindowAfterPresentation(uintptr(window), uintptr(handle)) {
		handle.Delete()
		return errors.New("native presentation is unavailable")
	}
	return nil
}

// presentationDone is the callback native_presentation_done.
func presentationDone(context uintptr) {
	handle := handles.Handle(context)
	done := handle.Value().(func())
	handle.Delete()
	done()
}

func (implementation) StartPageTitlebar(window platform.Window, ticket uint64, height float64, ready func(error)) error {
	nativeWindowStartPage(uintptr(window), ticket, height, uintptr(handles.NewHandle(ready)))
	return nil
}

// failureOf is the error of a borrowed failure text of the library, nil for no text.
func failureOf(failure *byte) error {
	if failure == nil {
		return nil
	}
	return errors.New(goString(failure))
}

// startPageReady is the callback native_start_page_ready.
func startPageReady(context uintptr, failure *byte) {
	handle := handles.Handle(context)
	ready := handle.Value().(func(error))
	handle.Delete()
	ready(failureOf(failure))
}

// AfterDrawn calls done after the main page of window presented the rendering update that shows the drawing of the preparation
// ticket, or with the failure of the wait.
func (implementation) AfterDrawn(window platform.Window, ticket uint64, done func(error)) error {
	handle := handles.NewHandle(done)
	if !nativeWindowAfterDrawn(uintptr(window), ticket, uintptr(handle)) {
		handle.Delete()
		return errors.New("the window has no registered main page")
	}
	return nil
}

// drawnDone is the callback native_drawn_done.
func drawnDone(context uintptr, failure *byte) {
	handle := handles.Handle(context)
	done := handle.Value().(func(error))
	handle.Delete()
	done(failureOf(failure))
}

func (implementation) MainPresentation(window platform.Window) (unsafe.Pointer, error) {
	present := nativeWindowMainPresentation(uintptr(window))
	if present == nil {
		return nil, errors.New("the window has no main presentation")
	}
	return present, nil
}

// AfterSettled takes the presentation present and calls done after it brought the window to the screen while no transaction of
// the window is open, with the time of the paint of the next frame (ms, CLOCK_MONOTONIC).
func (implementation) AfterSettled(window platform.Window, present unsafe.Pointer, done func(displayed float64, err error)) error {
	nativeWindowAfterSettled(uintptr(window), present, uintptr(handles.NewHandle(done)))
	return nil
}

// AfterRefresh calls done at the next frame of window with the time of the refresh after it (ms, CLOCK_MONOTONIC), or with the
// error of a window that is not mapped. It answers through the callback of the settled wait.
func (implementation) AfterRefresh(window platform.Window, done func(refreshed float64, err error)) error {
	nativeWindowAfterRefresh(uintptr(window), uintptr(handles.NewHandle(done)))
	return nil
}

// settledDone is the callback native_settled_done: it answers the wait of the context and frees the message that the library
// passed.
func settledDone(context uintptr, displayed float64, message *byte) {
	handle := handles.Handle(context)
	done := handle.Value().(func(float64, error))
	handle.Delete()
	if message == nil {
		done(displayed, nil)
		return
	}
	done(0, errors.New(ownedText(message)))
}

// FunctionPresentation makes the presentation of a window without a main web view, which the settled wait brings to the screen
// by calling present through native_settled_present.
func (implementation) FunctionPresentation(present func(func(error)) error) (unsafe.Pointer, error) {
	presentation := nativeFunctionPresentation(uintptr(handles.NewHandle(present)))
	if presentation == nil {
		return nil, errors.New("the native library made no function presentation")
	}
	return presentation, nil
}

// settledPresent is the callback native_settled_present: it calls the function of the presentation, whose answer completes the
// presentation once.
func settledPresent(context uintptr, presented unsafe.Pointer) {
	present := handles.Handle(context).Value().(func(func(error)) error)
	var once sync.Once
	finish := func(err error) {
		once.Do(func() {
			var text *byte
			if err != nil {
				text = strdup(err.Error())
				defer free(unsafe.Pointer(text))
			}
			mainSpHostPresentationComplete(presented, text)
		})
	}
	if err := present(finish); err != nil {
		finish(err)
	}
}

// settledPresentEnded is the callback native_settled_present_ended: it deletes the function of the presentation.
func settledPresentEnded(context uintptr) { handles.Handle(context).Delete() }

// layoutStarted and layoutEnded are the functions of the observer that ObserveLayout registered, and layoutEndWatchers the
// functions that WatchLayoutEnds registered.
var (
	layoutStarted, layoutEnded func(window platform.Window)
	layoutEndWatchers          []func(window platform.Window)
	layoutWatchers             sync.Mutex
)

func (implementation) ObserveLayout(started, ended func(platform.Window)) error {
	layoutWatchers.Lock()
	layoutStarted, layoutEnded = started, ended
	layoutWatchers.Unlock()
	nativeLayoutObserve()
	return nil
}

func (implementation) WatchLayoutEnds(ended func(platform.Window)) error {
	layoutWatchers.Lock()
	layoutEndWatchers = append(layoutEndWatchers, ended)
	layoutWatchers.Unlock()
	nativeLayoutObserve()
	return nil
}

// layoutStartedCallback is the callback native_layout_started.
func layoutStartedCallback(window uintptr) {
	layoutWatchers.Lock()
	started := layoutStarted
	layoutWatchers.Unlock()
	if started != nil {
		started(platform.Window(window))
	}
}

// layoutEndedCallback is the callback native_layout_ended: it deletes the handles of the joins of the window that a cancel
// ended, and gives the window to the observers.
func layoutEndedCallback(window uintptr) {
	for _, handle := range takeJoins(window) {
		handle.Delete()
	}
	layoutWatchers.Lock()
	ended, watchers := layoutEnded, append([]func(platform.Window){}, layoutEndWatchers...)
	layoutWatchers.Unlock()
	if ended != nil {
		ended(platform.Window(window))
	}
	for _, watch := range watchers {
		watch(platform.Window(window))
	}
}

// InjectSettledFailure makes the next settled wait fail once.
func (implementation) InjectSettledFailure(platform.Window) error {
	mainSurfaceLayoutInjectSettledFailure()
	return nil
}
