//go:build linux && diagnostics

package linux

// Counts the elements and documents of a web view. The implementation is sp_webview_count_objects of packages/native, which
// evaluates the count in the page content world or in the content world of document regions, through host_api_page_objects.h; it
// answers through the diagnostic callback page_objects_counted. It is included only in diagnostic builds.

import (
	"errors"
	"unsafe"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
)

var countPageObjects func(view unsafe.Pointer, document bool, handle uintptr)

func init() {
	bind("countPageObjects", &countPageObjects)
}

// pageObjectsCounted is the diagnostic callback page_objects_counted: it gives the counts or the failure to the done of handle.
func pageObjectsCounted(handle uintptr, elements, documents int64, failure *byte) {
	// handle is the value that CountPageObjects created, and the library calls done once.
	h := handles.Handle(handle)
	done := h.Value().(func(int64, int64, error))
	h.Delete()
	if failure != nil {
		done(0, 0, errors.New(goString(failure)))
		return
	}
	done(elements, documents, nil)
}

// CountPageObjects evaluates the counts of view and gives done the result. Call it in a main-thread step.
func (implementation) CountPageObjects(view unsafe.Pointer, document bool, done func(elements, documents int64, err error)) {
	countPageObjects(view, document, uintptr(handles.NewHandle(done)))
}
