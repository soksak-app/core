//go:build linux && diagnostics

package linux

import (
	"testing"
	"unsafe"
)

// contract: platform.linux.page-object-count-goes-through-the-library
func TestAPageObjectCountAnswersThroughTheCallbackOfItsHandle(t *testing.T) {
	saved := countPageObjects
	t.Cleanup(func() { countPageObjects = saved })
	type call struct {
		view     unsafe.Pointer
		document bool
		handle   uintptr
	}
	var calls []call
	countPageObjects = func(view unsafe.Pointer, document bool, handle uintptr) {
		calls = append(calls, call{view, document, handle})
	}
	type answer struct {
		elements, documents int64
		failure             string
	}
	var answers []answer
	done := func(elements, documents int64, err error) {
		failure := ""
		if err != nil {
			failure = err.Error()
		}
		answers = append(answers, answer{elements, documents, failure})
	}
	view := unsafe.Pointer(&calls)
	(implementation{}).CountPageObjects(view, false, done)
	(implementation{}).CountPageObjects(view, true, done)
	if len(calls) != 2 || calls[0].view != view || calls[0].document || !calls[1].document || calls[0].handle == calls[1].handle {
		t.Fatalf("the library received %+v, want the view, the world of each call and a handle for each", calls)
	}
	counted := diagnosticArrival(t, "page_objects_counted").(func(uintptr, int64, int64, *byte))
	counted(calls[1].handle, 0, 0, text("the view is no web view"))
	counted(calls[0].handle, 11, 2, nil)
	want := []answer{{0, 0, "the view is no web view"}, {11, 2, ""}}
	if len(answers) != 2 || answers[0] != want[0] || answers[1] != want[1] {
		t.Fatalf("the counts answered %+v, want %+v", answers, want)
	}
}
