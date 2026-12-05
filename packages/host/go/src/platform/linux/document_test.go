//go:build linux

package linux

import (
	"testing"
	"unsafe"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// failingCreation replaces the native creation with one that creates no region and states cause, for the duration of the test.
func failingCreation(t *testing.T, cause string) {
	savedCreate, savedError := documentCreate, mainSpDocumentLastError
	t.Cleanup(func() { documentCreate, mainSpDocumentLastError = savedCreate, savedError })
	documentCreate = func(unsafe.Pointer, string, string, string, string, *byte, bool, uintptr) unsafe.Pointer { return nil }
	mainSpDocumentLastError = func() *byte { return text(cause) }
}

// A creation of a document region that the native layer fails reports the native cause after the creation error.
// contract: host.document.creation-error-states-the-cause
func TestCreateDocumentReportsTheNativeCause(t *testing.T) {
	failingCreation(t, "cannot create the data store directory /probe: test fault")
	_, err := implementation{}.CreateDocument(nil, platform.DocumentOptions{Directory: "/probe", Plugin: "probe"}, func(string) {})
	want := "cannot create a document view in this surface: cannot create the data store directory /probe: test fault"
	if err == nil || err.Error() != want {
		t.Fatalf("CreateDocument error %v, want %q", err, want)
	}
}

// A native layer that fails a creation without stating a cause is reported as such, so the error never hides that the cause is
// missing.
// contract: host.document.creation-error-states-the-cause
func TestCreateDocumentReportsAMissingNativeCause(t *testing.T) {
	failingCreation(t, "")
	_, err := implementation{}.CreateDocument(nil, platform.DocumentOptions{Directory: "/probe", Plugin: "probe"}, func(string) {})
	want := "cannot create a document view in this surface: the native layer stated no cause"
	if err == nil || err.Error() != want {
		t.Fatalf("CreateDocument error %v, want %q", err, want)
	}
}

// live reports whether the handle still holds its value.
func live(handle uintptr) (held bool) {
	defer func() {
		if recover() != nil {
			held = false
		}
	}()
	handles.Handle(handle).Value()
	return true
}

// A callback that closes its region runs to its end, and the close deletes the handles of the receivers of the region.
// contract: platform.linux.close-during-a-callback-keeps-the-callback-running
func TestACloseDuringACallbackKeepsTheCallbackRunning(t *testing.T) {
	savedCreate, savedEvent, savedClose := documentCreate, documentSetEvent, mainSpDocumentClose
	t.Cleanup(func() { documentCreate, documentSetEvent, mainSpDocumentClose = savedCreate, savedEvent, savedClose })
	region := unsafe.Pointer(new(byte))
	var changedHandle, eventHandle uintptr
	documentCreate = func(_ unsafe.Pointer, _, _, _, _ string, _ *byte, _ bool, context uintptr) unsafe.Pointer {
		changedHandle = context
		return region
	}
	documentSetEvent = func(_ unsafe.Pointer, context uintptr) { eventHandle = context }
	closed := 0
	mainSpDocumentClose = func(document unsafe.Pointer) {
		if document != region {
			t.Errorf("the close named another region")
		}
		closed++
	}
	var ended []string
	document, err := implementation{}.CreateDocument(nil, platform.DocumentOptions{Directory: "/probe", Plugin: "probe"}, func(state string) {
		implementation{}.CloseDocument(region)
		ended = append(ended, "changed "+state)
	})
	if err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).SetDocumentEvent(document, func(value string) { ended = append(ended, "event "+value) }); err != nil {
		t.Fatal(err)
	}
	documentDelivered(eventHandle, text("{}"))
	documentDelivered(changedHandle, text("{\"loading\":false}"))
	if len(ended) != 2 || ended[0] != "event {}" || ended[1] != "changed {\"loading\":false}" {
		t.Fatalf("callbacks ran %q", ended)
	}
	if closed != 1 {
		t.Fatalf("the region was closed %d times", closed)
	}
	if live(changedHandle) || live(eventHandle) {
		t.Fatal("the close kept a receiver handle of the region")
	}
}

// The one reply of a query reaches its receiver, and the callback deletes the handle of the call.
// contract: platform.linux.document-reply-is-delivered-to-its-receiver-once
func TestAReplyReachesItsReceiverOnce(t *testing.T) {
	savedQuery := documentQuery
	t.Cleanup(func() { documentQuery = savedQuery })
	var context uintptr
	documentQuery = func(_ unsafe.Pointer, handle uintptr) { context = handle }
	var replies []string
	implementation{}.QueryDocument(unsafe.Pointer(new(byte)), func(value string) { replies = append(replies, value) })
	documentReplied(context, text("{\"media\":false}"))
	if len(replies) != 1 || replies[0] != "{\"media\":false}" {
		t.Fatalf("replies %q", replies)
	}
	if live(context) {
		t.Fatal("the reply kept the handle of the call")
	}
}

// A selector that a C text cannot carry is refused in the reply, and the native layer receives no call.
// contract: platform.linux.box-query-refuses-a-nul
func TestABoxQueryRefusesANulInTheSelector(t *testing.T) {
	savedBoxes := documentBoxes
	t.Cleanup(func() { documentBoxes = savedBoxes })
	documentBoxes = func(unsafe.Pointer, string, string, uintptr) { t.Error("the native layer received the selector") }
	var replies []string
	implementation{}.BoxDocument(unsafe.Pointer(new(byte)), "a\x00b", "[]", func(value string) { replies = append(replies, value) })
	if len(replies) != 1 || replies[0] != `{"error":"selector holds a NUL character"}` {
		t.Fatalf("replies %q", replies)
	}
}

// The one reply of a capture reaches its receiver, the native layer receives the options and the path, and the callback deletes
// the handle of the call.
// contract: platform.linux.document-reply-is-delivered-to-its-receiver-once
func TestACaptureReplyReachesItsReceiverOnce(t *testing.T) {
	savedCapture := documentCapture
	t.Cleanup(func() { documentCapture = savedCapture })
	var context uintptr
	var options, path string
	documentCapture = func(_ unsafe.Pointer, givenOptions, givenPath string, handle uintptr) {
		options, path, context = givenOptions, givenPath, handle
	}
	var replies []string
	err := implementation{}.CaptureDocument(unsafe.Pointer(new(byte)), `{"mode":"still"}`, "/probe/document.png", func(value string) {
		replies = append(replies, value)
	})
	if err != nil {
		t.Fatal(err)
	}
	if options != `{"mode":"still"}` || path != "/probe/document.png" {
		t.Fatalf("the native layer received the options %q and the path %q", options, path)
	}
	documentReplied(context, text(`{"path":"/probe/document.png"}`))
	if len(replies) != 1 || replies[0] != `{"path":"/probe/document.png"}` {
		t.Fatalf("replies %q", replies)
	}
	if live(context) {
		t.Fatal("the reply kept the handle of the call")
	}
}

// A capture path that a C text cannot carry is refused with its error, and the native layer receives no call.
// contract: platform.linux.document-capture-refuses-a-nul
func TestACaptureRefusesANulInThePath(t *testing.T) {
	savedCapture := documentCapture
	t.Cleanup(func() { documentCapture = savedCapture })
	documentCapture = func(unsafe.Pointer, string, string, uintptr) { t.Error("the native layer received the path") }
	err := implementation{}.CaptureDocument(unsafe.Pointer(new(byte)), `{"mode":"still"}`, "/probe/a\x00b.png", func(value string) {
		t.Errorf("the capture replied %q", value)
	})
	if err == nil || err.Error() != "the capture path holds a NUL character" {
		t.Fatalf("CaptureDocument error %v, want the capture path holds a NUL character", err)
	}
}
