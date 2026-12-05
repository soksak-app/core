//go:build linux && diagnostics

package linux

import (
	"encoding/json"
	"strings"
	"testing"
	"unsafe"
)

// contract: diagnostics.input-reference.rejects-nul
func TestInputReferenceRejectsNUL(t *testing.T) {
	saved := inputReference
	t.Cleanup(func() { inputReference = saved })
	inputReference = func(uintptr, string, *byte, uintptr) { t.Fatal("a request with NUL reached the library") }
	nul := "a\x00b"
	for _, request := range []struct {
		action   string
		document *string
	}{{nul, nil}, {"wait", &nul}} {
		count := 0
		implementation{}.InputReference(0, request.action, request.document, func(value json.RawMessage, err error) {
			count++
			if value != nil || err == nil || !strings.Contains(err.Error(), "NUL") {
				t.Fatalf("reply %s, %v", value, err)
			}
		})
		if count != 1 {
			t.Fatalf("callback count = %d", count)
		}
	}
}

// contract: platform.linux.input-reference-answers-through-its-handle
func TestAnInputReferenceRequestAnswersThroughTheCallbackOfItsHandle(t *testing.T) {
	savedReference, savedCopy, savedFree := inputReference, strdup, free
	t.Cleanup(func() { inputReference, strdup, free = savedReference, savedCopy, savedFree })
	strdup = text
	freed := 0
	free = func(unsafe.Pointer) { freed++ }
	type call struct {
		action, document string
		handle           uintptr
	}
	var calls []call
	inputReference = func(_ uintptr, action string, document *byte, handle uintptr) {
		calls = append(calls, call{action, goString(document), handle})
	}
	var answers []string
	answer := func(value json.RawMessage, err error) {
		if err != nil {
			answers = append(answers, "error "+err.Error())
			return
		}
		answers = append(answers, string(value))
	}
	document := "done"
	implementation{}.InputReference(1, "read", nil, answer)
	implementation{}.InputReference(1, "wait", &document, answer)
	implementation{}.InputReference(1, "open", nil, answer)
	if len(calls) != 3 || calls[0].action != "read" || calls[1].document != "done" || freed != 1 {
		t.Fatalf("the library received %v and the copy of the document was freed %d times, want three calls and one free", calls,
			freed)
	}
	reply := diagnosticArrival(t, "input_reference_reply").(func(uintptr, *byte, *byte))
	reply(calls[1].handle, text(`{"open":true,"document":"done"}`), nil)
	reply(calls[0].handle, nil, text("input reference is closed"))
	reply(calls[2].handle, text(`{"open":`), nil)
	want := []string{`{"open":true,"document":"done"}`, "error input reference is closed", "error input reference returned invalid JSON"}
	if strings.Join(answers, "|") != strings.Join(want, "|") {
		t.Fatalf("the requests answered %q, want %q", answers, want)
	}
}

// contract: platform.linux.input-reference-wait-end-reason-stops-at-a-nul
func TestTheEndOfAnInputReferenceWaitNamesItsReasonUpToItsFirstNUL(t *testing.T) {
	saved := endInputReferenceWait
	t.Cleanup(func() { endInputReferenceWait = saved })
	var reasons []string
	endInputReferenceWait = func(window uintptr, reason string) {
		if window != 7 {
			t.Fatalf("the end reached the window %d, want 7", window)
		}
		reasons = append(reasons, reason)
	}
	implementation{}.EndInputReferenceWait(7, "the end of the page")
	implementation{}.EndInputReferenceWait(7, "the close\x00 of the connection")
	if len(reasons) != 2 || reasons[0] != "the end of the page" || reasons[1] != "the close" {
		t.Fatalf("the library received the reasons %q", reasons)
	}
}
