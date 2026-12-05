//go:build linux && diagnostics

package linux

// The diagnostic input reference is implemented by input_reference.c of packages/native and called through
// host_api_input_reference.h; the library answers each request through the diagnostic callback input_reference_reply with the
// handle that the request took.

import (
	"encoding/json"
	"errors"
	"strings"
	"unsafe"

	handles "github.com/soksak-app/core/packages/host/go/src/callback"
	"github.com/soksak-app/core/packages/host/go/src/platform"
)

var (
	inputReference        func(window uintptr, action string, document *byte, context uintptr)
	endInputReferenceWait func(window uintptr, reason string)
)

func init() {
	bind("inputReference", &inputReference)
	bind("endInputReferenceWait", &endInputReferenceWait)
}

// InputReference opens, reads, focuses, waits for or closes the input reference of window and answers done once. Call it in a
// main-thread step.
func (implementation) InputReference(window platform.Window, action string, document *string, done func(json.RawMessage, error)) {
	if strings.IndexByte(action, 0) >= 0 || (document != nil && strings.IndexByte(*document, 0) >= 0) {
		done(nil, errors.New("input reference action and document cannot contain NUL"))
		return
	}
	var expected *byte
	if document != nil {
		expected = strdup(*document)
		if expected == nil {
			done(nil, errors.New("input reference: no memory for the copy of the document"))
			return
		}
		defer free(unsafe.Pointer(expected))
	}
	inputReference(uintptr(window), action, expected, uintptr(handles.NewHandle(done)))
}

// EndInputReferenceWait ends the pending wait of the reference of window, naming reason in its failure. Call it in a main-thread
// step.
func (implementation) EndInputReferenceWait(window platform.Window, reason string) {
	// A reason holds no NUL; one that does is named up to its first NUL, as the C text of the library holds it.
	if end := strings.IndexByte(reason, 0); end >= 0 {
		reason = reason[:end]
	}
	endInputReferenceWait(uintptr(window), reason)
}

// inputReferenceReply is the diagnostic callback input_reference_reply: it gives the reply or the failure to the done of the
// request of handle, which the library answers once.
func inputReferenceReply(context uintptr, value, failure *byte) {
	handle := handles.Handle(context)
	done := handle.Value().(func(json.RawMessage, error))
	handle.Delete()
	if failure != nil {
		done(nil, errors.New(goString(failure)))
		return
	}
	reply := json.RawMessage(goString(value))
	if !json.Valid(reply) {
		done(nil, errors.New("input reference returned invalid JSON"))
		return
	}
	done(reply, nil)
}
