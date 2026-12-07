//go:build linux

package linux

// The window operations of the Linux module call the window functions of the native library (host_api_window.h) and turn their
// results into the results of platform.Platform; the tests replace the bound functions with functions that answer as the library
// answers.

import (
	"errors"
	"reflect"
	"strconv"
	"strings"
	"testing"
	"unsafe"

	"github.com/ebitengine/purego"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// arrival returns the function of the callback table entry name, through which the library delivers that callback.
func arrival(t *testing.T, name string) any {
	t.Helper()
	for _, entry := range callbacks {
		if entry.name == name {
			return entry.function
		}
	}
	t.Fatalf("the callback table has no entry %s", name)
	return nil
}

// withFactsFree replaces sp_facts_free, because the texts of these tests are Go memory that the library did not allocate.
func withFactsFree(t *testing.T) *int {
	t.Helper()
	saved := spFactsFree
	t.Cleanup(func() { spFactsFree = saved })
	freed := 0
	spFactsFree = func(*byte) { freed++ }
	return &freed
}

// contract: platform.linux.full-screen-request-is-answered-through-its-callback
func TestAFullScreenRequestIsAnsweredThroughTheFullScreenCallback(t *testing.T) {
	saved := nativeWindowFullscreen
	t.Cleanup(func() { nativeWindowFullscreen = saved })
	var handles []uintptr
	var asked []bool
	nativeWindowFullscreen = func(window uintptr, on bool, callback uintptr) bool {
		if window != 0x10 {
			t.Fatalf("the library received the window %#x, want 0x10", window)
		}
		asked = append(asked, on)
		handles = append(handles, callback)
		return true
	}
	type answer struct {
		result  platform.FullscreenResult
		message string
	}
	var answers []answer
	done := func(result platform.FullscreenResult, message string) {
		answers = append(answers, answer{result, message})
	}
	if err := (implementation{}).Fullscreen(0x10, true, done); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).Fullscreen(0x10, false, done); err != nil {
		t.Fatal(err)
	}
	if len(asked) != 2 || !asked[0] || asked[1] {
		t.Fatalf("the library received the states %v, want [true false]", asked)
	}
	deliver := arrival(t, "native_fullscreen_done").(func(uintptr, int32, *byte))
	deliver(handles[0], 1, text("a later full screen request replaced the request"))
	deliver(handles[1], 0, nil)
	want := []answer{{platform.FullscreenRefused, "a later full screen request replaced the request"}, {platform.FullscreenDone, ""}}
	if len(answers) != 2 || answers[0] != want[0] || answers[1] != want[1] {
		t.Fatalf("the requests were answered %v, want %v", answers, want)
	}
}

// contract: platform.linux.full-screen-request-is-answered-through-its-callback
func TestAFullScreenRequestThatTheLibraryDoesNotAcceptReturnsAnError(t *testing.T) {
	saved := nativeWindowFullscreen
	t.Cleanup(func() { nativeWindowFullscreen = saved })
	nativeWindowFullscreen = func(uintptr, bool, uintptr) bool { return false }
	called := false
	err := (implementation{}).Fullscreen(0x10, true, func(platform.FullscreenResult, string) { called = true })
	if err == nil || !strings.Contains(err.Error(), "does not support full screen") || called {
		t.Fatalf("the request returned %v and answered %v, want the error of full screen without an answer", err, called)
	}
}

// A hold gives each request of the library to its function through native_dialog_requested, an answer gives the paths to the
// library and its end to its function through native_dialog_answered, and the release ends the hold in the library; a hold that
// the library refuses returns an error.
// contract: platform.linux.window-dialogs-are-held-through-the-library
func TestTheDialogsOfAWindowAreHeldAndAnsweredThroughTheCallbacksOfTheirHandles(t *testing.T) {
	savedHold, savedRelease, savedAnswer := nativeWindowHoldDialogs, mainSpWindowReleaseDialogs, nativeDialogAnswer
	savedCopy, savedFree := strdup, free
	t.Cleanup(func() {
		nativeWindowHoldDialogs, mainSpWindowReleaseDialogs, nativeDialogAnswer = savedHold, savedRelease, savedAnswer
		strdup, free = savedCopy, savedFree
	})
	strdup = text
	freed := 0
	free = func(unsafe.Pointer) { freed++ }
	holdAddress := unsafe.Pointer(&freed)
	var holdContext uintptr
	nativeWindowHoldDialogs = func(window, callback uintptr) unsafe.Pointer {
		if window != 0x10 {
			return nil
		}
		holdContext = callback
		return holdAddress
	}
	var released []unsafe.Pointer
	mainSpWindowReleaseDialogs = func(hold unsafe.Pointer) { released = append(released, hold) }
	type answerCall struct {
		request uint64
		paths   []string
		cancel  bool
		handle  uintptr
	}
	var answerCalls []answerCall
	nativeDialogAnswer = func(request uint64, paths **byte, count uint64, cancel bool, callback uintptr) {
		var list []string
		if count > 0 {
			for _, path := range unsafe.Slice(paths, count) {
				list = append(list, goString(path))
			}
		}
		answerCalls = append(answerCalls, answerCall{request, list, cancel, callback})
	}

	type request struct {
		number uint64
		json   string
	}
	var requests []request
	hold, err := (implementation{}).HoldDialogs(0x10, func(number uint64, json string) {
		requests = append(requests, request{number, json})
	})
	if err != nil || hold != holdAddress {
		t.Fatalf("the hold returned %p and %v, want the hold of the library", hold, err)
	}
	if _, err := (implementation{}).HoldDialogs(0x20, func(uint64, string) {}); err == nil ||
		err.Error() != "the dialogs of the window are held already" {
		t.Fatalf("a hold that the library refuses returned %v", err)
	}
	arrival(t, "native_dialog_requested").(func(uintptr, uint64, *byte))(holdContext, 3, text(`{"kind":"open"}`))
	if len(requests) != 1 || requests[0] != (request{3, `{"kind":"open"}`}) {
		t.Fatalf("the hold received %v, want the request 3", requests)
	}

	var ends []string
	(implementation{}).AnswerDialog(3, []string{"/a", "/b"}, false, func(failure string) { ends = append(ends, failure) })
	(implementation{}).AnswerDialog(4, nil, true, func(failure string) { ends = append(ends, failure) })
	if len(answerCalls) != 2 || answerCalls[0].request != 3 || strings.Join(answerCalls[0].paths, ",") != "/a,/b" ||
		answerCalls[0].cancel || answerCalls[1].request != 4 || len(answerCalls[1].paths) != 0 || !answerCalls[1].cancel {
		t.Fatalf("the library received the answers %+v", answerCalls)
	}
	if freed != 2 {
		t.Fatalf("the answers freed %d texts, want the 2 paths", freed)
	}
	answered := arrival(t, "native_dialog_answered").(func(uintptr, *byte))
	answered(answerCalls[1].handle, nil)
	answered(answerCalls[0].handle, text("no request 3 waits"))
	if len(ends) != 2 || ends[0] != "" || ends[1] != "no request 3 waits" {
		t.Fatalf("the answers ended with %q, want the end of the cancel and then the failure", ends)
	}

	(implementation{}).ReleaseDialogs(hold)
	if len(released) != 1 || released[0] != holdAddress {
		t.Fatalf("the library released %v, want the hold", released)
	}
}

// contract: platform.linux.refresh-rate-is-the-rate-of-the-library
func TestTheRefreshRateIsTheRateOfTheLibraryAndNilWithoutOne(t *testing.T) {
	saved := mainSpWindowRefreshRate
	t.Cleanup(func() { mainSpWindowRefreshRate = saved })
	for _, c := range []struct {
		rate int64
		want string
	}{{75, "75"}, {0, "nil"}, {-1, "error"}} {
		mainSpWindowRefreshRate = func(uintptr) int64 { return c.rate }
		rate, err := (implementation{}).WindowRefreshRate(0x10)
		got := "nil"
		switch {
		case err != nil:
			got = "error"
		case rate != nil:
			got = strconv.Itoa(*rate)
		}
		if got != c.want {
			t.Fatalf("the library rate %d gave %s (%v), want %s", c.rate, got, err, c.want)
		}
	}
	mainSpWindowRefreshRate = func(uintptr) int64 { t.Fatal("a missing window reached the library"); return 0 }
	if _, err := (implementation{}).WindowRefreshRate(0); err == nil {
		t.Fatal("a missing window has a refresh rate")
	}
}

// contract: platform.linux.content-size-is-the-size-of-the-library
func TestTheContentSizeIsTheSizeThatTheLibraryWrites(t *testing.T) {
	saved := mainSpWindowContentSize
	t.Cleanup(func() { mainSpWindowContentSize = saved })
	mainSpWindowContentSize = func(_ uintptr, out *float64) bool {
		size := unsafe.Slice(out, 2)
		size[0], size[1] = 320, 240
		return true
	}
	width, height, err := (implementation{}).WindowContentSize(0x10)
	if err != nil || width != 320 || height != 240 {
		t.Fatalf("the content size is %v x %v (%v), want 320 x 240", width, height, err)
	}
	mainSpWindowContentSize = func(uintptr, *float64) bool { return false }
	if _, _, err := (implementation{}).WindowContentSize(0x10); err == nil {
		t.Fatal("a failed read of the content size returned no error")
	}
}

// contract: platform.linux.window-facts-are-the-answers-of-the-library
func TestTheFactsOfTheWindowAreTheTextsOfTheLibrary(t *testing.T) {
	savedHit, savedScreens, savedColor := mainSpWindowHit, mainSpScreens, mainSpWindowColorSpace
	t.Cleanup(func() { mainSpWindowHit, mainSpScreens, mainSpWindowColorSpace = savedHit, savedScreens, savedColor })
	freed := withFactsFree(t)
	var hitAt [2]float64
	mainSpWindowHit = func(_ uintptr, x, y float64) *byte { hitAt = [2]float64{x, y}; return text(`{"view":0}`) }
	mainSpScreens = func() *byte { return text(`[{"x":0}]`) }
	mainSpWindowColorSpace = func(uintptr) *byte { return text(`{"name":null,"iccSHA256":null}`) }
	for _, c := range []struct {
		read func() (string, error)
		want string
	}{
		{func() (string, error) { return (implementation{}).WindowHit(0x10, 12.5, 30) }, `{"view":0}`},
		{func() (string, error) { return (implementation{}).Screens() }, `[{"x":0}]`},
		{func() (string, error) { return (implementation{}).WindowColorSpace(0x10) }, `{"name":null,"iccSHA256":null}`},
	} {
		got, err := c.read()
		if err != nil || got != c.want {
			t.Fatalf("the facts are %q (%v), want %q", got, err, c.want)
		}
	}
	if hitAt != [2]float64{12.5, 30} || *freed != 3 {
		t.Fatalf("the hit test read %v and freed %d texts, want [12.5 30] and 3", hitAt, *freed)
	}
	mainSpWindowHit = func(uintptr, float64, float64) *byte { return nil }
	mainSpScreens = func() *byte { return nil }
	mainSpWindowColorSpace = func(uintptr) *byte { return nil }
	if _, err := (implementation{}).WindowHit(0x10, 0, 0); err == nil {
		t.Fatal("a hit test without a result returned no error")
	}
	if _, err := (implementation{}).Screens(); err == nil {
		t.Fatal("a display list without a result returned no error")
	}
	if _, err := (implementation{}).WindowColorSpace(0x10); err == nil {
		t.Fatal("a colour space without a result returned no error")
	}
}

// contract: platform.linux.window-move-and-order-go-through-the-library
func TestTheMoveAndTheOrderOfAWindowReturnTheFailureOfTheLibrary(t *testing.T) {
	savedMove, savedRaise, savedLower := mainSpWindowMove, mainSpWindowRaise, mainSpWindowLower
	t.Cleanup(func() { mainSpWindowMove, mainSpWindowRaise, mainSpWindowLower = savedMove, savedRaise, savedLower })
	var moved [2]float64
	var calls []string
	mainSpWindowMove = func(_ uintptr, x, y float64) bool { moved = [2]float64{x, y}; return true }
	mainSpWindowRaise = func(uintptr) bool { calls = append(calls, "raise"); return true }
	mainSpWindowLower = func(uintptr) bool { calls = append(calls, "lower"); return true }
	if err := (implementation{}).MoveWindow(0x10, 40, -20); err != nil || moved != [2]float64{40, -20} {
		t.Fatalf("the move gave %v at %v, want no error at [40 -20]", err, moved)
	}
	if err := (implementation{}).RaiseWindow(0x10); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).LowerWindow(0x10); err != nil {
		t.Fatal(err)
	}
	if strings.Join(calls, " ") != "raise lower" {
		t.Fatalf("the library received %v, want [raise lower]", calls)
	}
	mainSpWindowMove = func(uintptr, float64, float64) bool { return false }
	mainSpWindowRaise = func(uintptr) bool { return false }
	mainSpWindowLower = func(uintptr) bool { return false }
	if (implementation{}).MoveWindow(0x10, 0, 0) == nil || (implementation{}).RaiseWindow(0x10) == nil ||
		(implementation{}).LowerWindow(0x10) == nil {
		t.Fatal("a refused move or order returned no error")
	}
}

// sp_window_facts_begin and sp_window_facts_finish write the reason of a failed read to their error argument, a text that the
// caller frees with free (window_facts.h); the error of the operation holds that reason.
// contract: platform.linux.failed-window-facts-read-gives-the-reason
func TestAFailedFactsReadReturnsTheReasonOfTheLibrary(t *testing.T) {
	savedBegin, savedFinish, savedFree := mainSpWindowFactsBegin, spWindowFactsFinish, free
	t.Cleanup(func() { mainSpWindowFactsBegin, spWindowFactsFinish, free = savedBegin, savedFinish, savedFree })
	freed := 0
	free = func(unsafe.Pointer) { freed++ }
	mainSpWindowFactsBegin = func(_ uintptr, _ *int64, failure **byte) unsafe.Pointer {
		*failure = text("the window is not realized")
		return nil
	}
	if _, err := (implementation{}).WindowFactsBegin(0x10); err == nil || !strings.Contains(err.Error(), "the window is not realized") {
		t.Fatalf("the failed begin returned %v, want the reason of the library", err)
	}
	spWindowFactsFinish = func(_ unsafe.Pointer, _ int64, failure **byte) *byte {
		*failure = text("the X server answered GetProperty with error 3")
		return nil
	}
	if _, err := (implementation{}).WindowFactsFinish(platform.WindowFactsRead{}); err == nil ||
		!strings.Contains(err.Error(), "the X server answered GetProperty with error 3") {
		t.Fatalf("the failed finish returned %v, want the reason of the library", err)
	}
	if freed != 2 {
		t.Fatalf("the operations freed %d reasons, want 2", freed)
	}
}

// The scale observation of a window starts the observation of the library on the window, and the library gives each new scale
// factor and the release of the observation to the receiver through the callbacks of the observation; a refusal of the library is
// an error.
// contract: platform.linux.window-scale-is-observed-through-the-library
func TestTheScaleOfAWindowIsObservedThroughTheCallbacksOfTheLibrary(t *testing.T) {
	saved := mainSpWindowObserveScale
	t.Cleanup(func() { mainSpWindowObserveScale = saved })
	var observed, changedCallback, releaseCallback, context uintptr
	mainSpWindowObserveScale = func(window, changed, release, receiver uintptr) bool {
		observed, changedCallback, releaseCallback, context = window, changed, release, receiver
		return true
	}
	var scales []int
	if err := ObserveWindowScale(7, func(scale int) { scales = append(scales, scale) }); err != nil {
		t.Fatal(err)
	}
	if observed != 7 {
		t.Fatalf("the observation is on window %d, want window 7", observed)
	}
	purego.SyscallN(changedCallback, context, 2)
	purego.SyscallN(changedCallback, context, 1)
	purego.SyscallN(releaseCallback, context)
	if !reflect.DeepEqual(scales, []int{2, 1}) {
		t.Fatalf("the receiver got the scales %v, want 2 and 1", scales)
	}
	mainSpWindowObserveScale = func(uintptr, uintptr, uintptr, uintptr) bool { return false }
	if err := ObserveWindowScale(7, func(int) {}); err == nil {
		t.Fatal("a refused observation answered no error")
	}
}

// The occlusion observation of a window starts the observation of the library on the window, and the library gives each change of
// whether the window is on screen and the end of the observation to the receivers through the callbacks of the observation; a
// refusal of the library is an error and ends nothing.
// contract: platform.linux.window-occlusion-is-observed-through-the-library
func TestTheOcclusionOfAWindowIsObservedThroughTheCallbacksOfTheLibrary(t *testing.T) {
	saved := mainSpWindowObserveOcclusion
	t.Cleanup(func() { mainSpWindowObserveOcclusion = saved })
	var observed, changedCallback, releaseCallback, context uintptr
	mainSpWindowObserveOcclusion = func(window, changed, release, receiver uintptr) bool {
		observed, changedCallback, releaseCallback, context = window, changed, release, receiver
		return true
	}
	var states []bool
	ended := 0
	if err := ObserveWindowOcclusion(7, func(onScreen bool) { states = append(states, onScreen) }, func() { ended++ }); err != nil {
		t.Fatal(err)
	}
	if observed != 7 {
		t.Fatalf("the observation is on window %d, want window 7", observed)
	}
	purego.SyscallN(changedCallback, context, 1)
	purego.SyscallN(changedCallback, context, 0)
	purego.SyscallN(releaseCallback, context)
	if !reflect.DeepEqual(states, []bool{true, false}) || ended != 1 {
		t.Fatalf("the receivers got the states %v and %d ends, want on screen, covered and one end", states, ended)
	}
	mainSpWindowObserveOcclusion = func(uintptr, uintptr, uintptr, uintptr) bool { return false }
	if err := ObserveWindowOcclusion(7, func(bool) {}, func() { ended++ }); err == nil || ended != 1 {
		t.Fatalf("a refused observation answered %v and %d ends, want an error and one end", err, ended)
	}
}

// A window without a main web view presents through a function: the settled wait of the window calls the function through
// native_settled_present, the answer of the function completes the presentation in the library once, with the text of its failure
// when it fails or returns an error, and native_settled_present_ended releases the function. The replaced functions answer as the
// library answers: the settled wait answers with the failure that completed the presentation. A Go function holds no value whose
// drop the module could observe, so the answer that the Rust test drops has no Go form.
// contract: platform.linux.function-presentation-answers-the-settled-wait
func TestASettledWaitPresentsAWindowThroughItsFunction(t *testing.T) {
	savedPresentation, savedSettled, savedComplete := nativeFunctionPresentation, nativeWindowAfterSettled, mainSpHostPresentationComplete
	savedCopy, savedFree := strdup, free
	t.Cleanup(func() {
		nativeFunctionPresentation, nativeWindowAfterSettled, mainSpHostPresentationComplete = savedPresentation, savedSettled, savedComplete
		strdup, free = savedCopy, savedFree
	})
	strdup = text
	free = func(unsafe.Pointer) {}
	present := arrival(t, "native_settled_present").(func(uintptr, unsafe.Pointer))
	ended := arrival(t, "native_settled_present_ended").(func(uintptr))
	settled := arrival(t, "native_settled_done").(func(uintptr, float64, *byte))
	var function uintptr
	nativeFunctionPresentation = func(present uintptr) unsafe.Pointer {
		function = present
		return unsafe.Pointer(&function)
	}
	nativeWindowAfterSettled = func(window uintptr, presentation unsafe.Pointer, callback uintptr) {
		if window != 0x10 || presentation != unsafe.Pointer(&function) {
			t.Errorf("the library received the window %#x and the presentation %p, want 0x10 and the function presentation", window, presentation)
		}
		completions := 0
		var failure *byte
		mainSpHostPresentationComplete = func(_ unsafe.Pointer, message *byte) {
			completions++
			if message != nil {
				failure = text(goString(message))
			}
		}
		present(function, unsafe.Pointer(&completions))
		ended(function)
		if completions != 1 {
			t.Errorf("the function completed the presentation %d times, want once", completions)
		}
		settled(callback, 12.5, failure)
	}
	type result struct {
		failure  string
		released bool
	}
	settle := func(answer func(presented func(error)) error) result {
		t.Helper()
		block, err := (implementation{}).FunctionPresentation(answer)
		if err != nil {
			t.Fatal(err)
		}
		var outcome error
		answered := false
		if err := (implementation{}).AfterSettled(0x10, block, func(_ float64, err error) { outcome, answered = err, true }); err != nil {
			t.Fatal(err)
		}
		if !answered {
			t.Fatal("the settled wait was not answered")
		}
		if outcome == nil {
			return result{"", !live(function)}
		}
		return result{outcome.Error(), !live(function)}
	}
	presented := settle(func(presented func(error)) error {
		presented(nil)
		return nil
	})
	failed := settle(func(presented func(error)) error {
		presented(errors.New("the frame did not present"))
		return nil
	})
	refused := settle(func(func(error)) error { return errors.New("the window draws no frame") })
	twice := settle(func(presented func(error)) error {
		presented(nil)
		presented(errors.New("a second answer"))
		return errors.New("an error after the answer")
	})
	want := []result{{"", true}, {"the frame did not present", true}, {"the window draws no frame", true}, {"", true}}
	if got := []result{presented, failed, refused, twice}; !reflect.DeepEqual(got, want) {
		t.Fatalf("the settled waits answered %v, want %v", got, want)
	}
}

// A path with a NUL byte is refused before the library, because a C text ends at its first NUL and the library would answer the
// dialog with the path cut there.
// contract: platform.linux.dialog-answer-refuses-a-nul-path
func TestADialogAnswerWithANulPathIsRefused(t *testing.T) {
	savedAnswer := nativeDialogAnswer
	t.Cleanup(func() { nativeDialogAnswer = savedAnswer })
	calls := 0
	nativeDialogAnswer = func(uint64, **byte, uint64, bool, uintptr) { calls++ }
	var answers []string
	(implementation{}).AnswerDialog(1, []string{"/tmp/a", "/tmp/b\x00c"}, false, func(failure string) { answers = append(answers, failure) })
	if len(answers) != 1 || answers[0] != "a path holds a NUL byte" || calls != 0 {
		t.Errorf("a path with a NUL byte answered %q and reached the library %d times", answers, calls)
	}
}
