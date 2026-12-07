package host

import (
	"context"
	"encoding/json"
	"testing"
)

// A page call decodes its arguments before it looks up the window of the call: a malformed argument is refused with the name of
// the argument, and a call whose context holds no window is refused after its arguments decoded.
// contract: binding.page-call.decodes-arguments-before-the-window
func TestAPageCallDecodesItsArgumentsBeforeItsWindow(t *testing.T) {
	host := &Host{}
	if err := host.OverlayHide(context.Background(), json.RawMessage(`7`)); err == nil ||
		err.Error() != "argument id must be a string, not a number" {
		t.Fatalf("an overlay id that is a number answered %v", err)
	}
	if err := host.OverlayHide(context.Background(), json.RawMessage(`"menu"`)); err == nil || err.Error() != "host call has no window" {
		t.Fatalf("a call without a window answered %v", err)
	}
}

// A call of the document of a native web view takes at most the arguments of its method; an argument that was not sent is null.
// contract: binding.native-call.takes-at-most-the-arguments-of-its-method
func TestANativeCallTakesAtMostTheArgumentsOfItsMethod(t *testing.T) {
	surfaces := &Surfaces{}
	if _, err := InvokeNative(surfaces, 1, "Theme", []json.RawMessage{json.RawMessage(`1`)}); err == nil ||
		err.Error() != "Theme takes 0 arguments, not 1" {
		t.Fatalf("a theme call with one argument answered %v", err)
	}
	var id string
	if err := nativeArgs(nativeCall{Method: "OverlayHide"}, nativeArg{"id", &id}); err == nil ||
		err.Error() != "argument id must be a string, not null" {
		t.Fatalf("a call without its argument answered %v", err)
	}
}
