//go:build darwin && diagnostics

package darwin

// The page object count of the Go module against the answers of the native library. The library evaluates the count in a web view
// on the main thread, which a test of this package does not run, so the test replaces the bound function with one that records its
// calls and calls the answer function of the library itself.

import (
	"testing"
	"unsafe"
)

// A count hands the library its view, its world and a handle of its own, and each answer of the library reaches the done of its
// handle: the counts, or the error of the library.
// contract: platform.darwin.page-object-count-goes-through-the-library
func TestAPageObjectCountAnswersThroughTheCallbackOfItsHandle(t *testing.T) {
	saved := diagnosticNative.CountPageObjects
	t.Cleanup(func() { diagnosticNative.CountPageObjects = saved })
	type call struct {
		view     unsafe.Pointer
		document bool
		handle   uintptr
	}
	var calls []call
	diagnosticNative.CountPageObjects = func(view unsafe.Pointer, document bool, handle uintptr) {
		calls = append(calls, call{view, document, handle})
	}
	type answer struct {
		elements, documents int64
		err                 string
	}
	var answers []answer
	done := func(elements, documents int64, err error) {
		text := ""
		if err != nil {
			text = err.Error()
		}
		answers = append(answers, answer{elements, documents, text})
	}
	var page, region byte
	(implementation{}).CountPageObjects(unsafe.Pointer(&page), false, done)
	(implementation{}).CountPageObjects(unsafe.Pointer(&region), true, done)
	if len(calls) != 2 || calls[0].view != unsafe.Pointer(&page) || calls[0].document || calls[1].view != unsafe.Pointer(&region) ||
		!calls[1].document || calls[0].handle == calls[1].handle {
		t.Fatalf("the library received the calls %+v, want the page view, then the region view, with distinct handles", calls)
	}
	failure := native.CString("the web view of the count closed")
	defer native.Free(unsafe.Pointer(failure))
	goHost_page_objects_counted(calls[1].handle, 0, 0, failure)
	goHost_page_objects_counted(calls[0].handle, 42, 2, nil)
	want := []answer{{0, 0, "the web view of the count closed"}, {42, 2, ""}}
	if len(answers) != 2 || answers[0] != want[0] || answers[1] != want[1] {
		t.Fatalf("the counts answered %+v, want %+v", answers, want)
	}
}
