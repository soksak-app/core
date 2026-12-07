//go:build darwin

package darwin

// The layout transactions of the Go module against the answers of the native library. The library runs the transactions on the
// main thread, which a test of this package does not run, so the test replaces the bound functions with ones that record their
// calls and calls the callbacks of the library itself.

import (
	"reflect"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// The callbacks of the layout transactions give each start and each end to the observer of ObserveLayout, and each end also to
// the watches of WatchLayoutEnds, because the library keeps one observer of the process.
// contract: platform.darwin.layout-callbacks-reach-the-observer-and-the-watch
func TestTheLayoutCallbacksGiveEachStartAndEndToTheObserverAndEachEndToTheWatch(t *testing.T) {
	saved, savedStarted, savedEnded, savedWatchers := native, layoutStarted, layoutEnded, layoutEndWatchers
	t.Cleanup(func() {
		native, layoutStarted, layoutEnded, layoutEndWatchers = saved, savedStarted, savedEnded, savedWatchers
	})
	layoutEndWatchers = nil
	registrations := 0
	native.NativeLayoutObserve = func() { registrations++ }
	type report struct {
		what   string
		window platform.Window
	}
	var reports []report
	record := func(what string) func(platform.Window) {
		return func(window platform.Window) { reports = append(reports, report{what, window}) }
	}
	if err := (implementation{}).ObserveLayout(record("started"), record("ended")); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).WatchLayoutEnds(record("watched")); err != nil {
		t.Fatal(err)
	}
	goHost_native_layout_started(7)
	goHost_native_layout_ended(7)
	want := []report{{"started", 7}, {"ended", 7}, {"watched", 7}}
	if !reflect.DeepEqual(reports, want) {
		t.Fatalf("the callbacks gave %v, want %v", reports, want)
	}
	if registrations != 2 {
		t.Fatalf("the library received %d registrations of its observer, want one for each", registrations)
	}
}

// A join of a view answers its presentation or the reason of its end through the callback of the library once, a join that the
// library refuses frees its callback, and an abandoned join that the library no longer holds answers that refusal.
// contract: platform.darwin.view-join-answers-its-end-once
func TestAViewJoinAnswersItsEndOnce(t *testing.T) {
	saved := native
	t.Cleanup(func() { native = saved })
	accept, abandoned := true, true
	var callback uintptr
	native.NativeWindowJoinView = func(_ uintptr, _ uint64, _ unsafe.Pointer, handle uintptr) bool {
		callback = handle
		return accept
	}
	native.MainSurfaceLayoutAbandonView = func(uintptr, unsafe.Pointer) bool { return abandoned }
	host := implementation{}
	view := unsafe.Pointer(new(byte))
	var ends []string
	presented := func() { ends = append(ends, "presented") }
	endedBy := func(reason string) { ends = append(ends, "ended: "+reason) }

	join := func(ticket uint64) func() error {
		t.Helper()
		abandon, joined, err := host.JoinView(platform.Window(1), ticket, view, presented, endedBy)
		if !joined || err != nil {
			t.Fatalf("an accepted join answered %v and %v", joined, err)
		}
		return abandon
	}
	abandon := join(2)
	goHost_native_join_ended(callback, nil)
	if err := abandon(); err != nil {
		t.Errorf("the abandon of an ended join answered %v", err)
	}
	join(3)
	reason := native.CString("the transaction was cancelled")
	goHost_native_join_ended(callback, reason)
	native.Free(unsafe.Pointer(reason))
	if !reflect.DeepEqual(ends, []string{"presented", "ended: the transaction was cancelled"}) {
		t.Errorf("the joins answered %q", ends)
	}
	abandon = join(4)
	abandoned = false
	if err := abandon(); err == nil || err.Error() != "the native layout transaction has no open join of the view" {
		t.Errorf("the abandon of a join that the library does not hold answered %v", err)
	}
	if err := abandon(); err != nil {
		t.Errorf("a second abandon answered %v", err)
	}
	accept = false
	if _, joined, err := host.JoinView(platform.Window(1), 5, view, presented, endedBy); joined || err != nil {
		t.Errorf("a refused join answered %v and %v", joined, err)
	}
}

// A wait for the drawing, a start of a page and a settled presentation answer the failure of the library once, and a wait that the
// library cannot start is refused at once.
// contract: platform.darwin.layout-waits-answer-the-library
func TestTheLayoutWaitsAnswerTheLibrary(t *testing.T) {
	saved := native
	t.Cleanup(func() { native = saved })
	var callback uintptr
	start := true
	native.NativeWindowAfterDrawn = func(_ uintptr, _ uint64, handle uintptr) bool { callback = handle; return start }
	native.NativeWindowStartPage = func(_ uintptr, _ uint64, _ float64, handle uintptr) { callback = handle }
	native.NativeWindowAfterRefresh = func(_ uintptr, handle uintptr) { callback = handle }
	native.NativeWindowAfterPresentation = func(uintptr, uintptr) bool { return false }
	native.NativeWindowMainPresentation = func(uintptr) unsafe.Pointer { return nil }
	host := implementation{}
	var answers []string
	answer := func(err error) {
		if err == nil {
			answers = append(answers, "done")
			return
		}
		answers = append(answers, err.Error())
	}
	failure := native.CString("the page ended")
	t.Cleanup(func() { saved.Free(unsafe.Pointer(failure)) })

	if err := host.AfterDrawn(platform.Window(1), 2, answer); err != nil {
		t.Fatal(err)
	}
	goHost_native_drawn_done(callback, nil)
	if err := host.StartPageTitlebar(platform.Window(1), 3, 28, answer); err != nil {
		t.Fatal(err)
	}
	goHost_native_start_page_ready(callback, failure)
	if err := host.AfterRefresh(platform.Window(1), func(refreshed float64, err error) {
		if err != nil {
			answers = append(answers, err.Error())
			return
		}
		answers = append(answers, "refreshed")
	}); err != nil {
		t.Fatal(err)
	}
	// The library allocates the message of a failed settled wait, which the module frees.
	goHost_native_settled_done(callback, 0, native.CString("the window closed"))
	if !reflect.DeepEqual(answers, []string{"done", "the page ended", "the window closed"}) {
		t.Errorf("the waits answered %q", answers)
	}
	start = false
	if err := host.AfterDrawn(platform.Window(1), 4, answer); err == nil || err.Error() != "the window has no main page" {
		t.Errorf("a drawing wait that the library cannot start answered %v", err)
	}
	if err := host.AfterPresentation(platform.Window(1), func() {}); err == nil || err.Error() != "native presentation is unavailable" {
		t.Errorf("a presentation wait that the library cannot start answered %v", err)
	}
	if _, err := host.MainPresentation(platform.Window(1)); err == nil || err.Error() != "native presentation is unavailable" {
		t.Errorf("a main presentation that the library does not make answered %v", err)
	}
}

// A presentation of a function completes its native presentation once, with the failure of the function, also when the function
// both reports a failure and returns one, and a presentation that the library does not make is refused.
// contract: platform.darwin.function-presentation-completes-once
func TestAFunctionPresentationCompletesOnce(t *testing.T) {
	saved := native
	t.Cleanup(func() { native = saved })
	var callback uintptr
	native.NativeFunctionPresentation = func(handle uintptr) unsafe.Pointer { callback = handle; return unsafe.Pointer(new(byte)) }
	var completions []string
	native.MainSpHostPresentationComplete = func(_ unsafe.Pointer, failure *byte) {
		completions = append(completions, native.GoString(failure))
	}
	presented := unsafe.Pointer(new(byte))
	if _, err := (implementation{}).FunctionPresentation(func(finish func(error)) error {
		finish(errTest("the drawing failed"))
		return errTest("the drawing failed again")
	}); err != nil {
		t.Fatal(err)
	}
	goHost_native_settled_present(callback, presented)
	goHost_native_settled_present_ended(callback)
	if !reflect.DeepEqual(completions, []string{"the drawing failed"}) {
		t.Errorf("the presentation completed %q, want once with the first failure", completions)
	}
	native.NativeFunctionPresentation = func(uintptr) unsafe.Pointer { return nil }
	if made, err := (implementation{}).FunctionPresentation(func(func(error)) error { return nil }); made != nil || err == nil ||
		err.Error() != "the native library made no function presentation" {
		t.Errorf("a presentation that the library does not make answered %v and %v", made, err)
	}
}

// errTest is a failure of a presentation function of a test.
type errTest string

func (failure errTest) Error() string { return string(failure) }
