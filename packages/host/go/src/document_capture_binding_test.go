package host

import "testing"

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
