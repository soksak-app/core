package host

import (
	"context"
	"strings"
	"testing"
)

// The call entrance of the host, which the Wails binding and the mygo host both build with NewBindings, binds documentCapture to
// the still capture of the host (docs/spec/native-surfaces.md#region-capture).
// contract: documents.capture.call-replies-id-then-event
func TestTheCallEntranceOfTheHostBindsDocumentCapture(t *testing.T) {
	bindings, err := NewBindings(&Host{}, "test.service")
	if err != nil {
		t.Fatal(err)
	}
	if _, ok := bindings.methods["DocumentCapture"]; !ok {
		t.Fatal("the call entrance of the host has no DocumentCapture binding")
	}
}

// TestTheDocumentCaptureWithoutAWindowReturnsAnError calls the document capture of a host with a context that names no window. The
// surface lookup refuses it with the error of the host call, before any capture starts, and the call does not panic.
// contract: documents.capture.without-window-is-an-error
func TestTheDocumentCaptureWithoutAWindowReturnsAnError(t *testing.T) {
	var host Host
	_, err := host.DocumentCapture(context.Background(), []byte(`{"surface":"surface","document":"document","options":{"mode":"still"}}`))
	if err == nil || !strings.Contains(err.Error(), "host call has no window") {
		t.Fatalf("DocumentCapture without a window returned %v, want the host call has no window error", err)
	}
}
