package adapter

import (
	"reflect"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// The document capture command is a method of the host that the call entrance serves (docs/spec/host-contract.md#contract-cases,
// documents.capture.call-replies-id-then-event).
// contract: documents.capture.call-replies-id-then-event
func TestTheDocumentCaptureCommandIsAMethodOfTheBoundHost(t *testing.T) {
	if _, err := NewBindings(&host.Host{}); err != nil {
		t.Fatal(err)
	}
	if _, ok := reflect.TypeOf(&host.Host{}).MethodByName("DocumentCapture"); !ok {
		t.Fatal("the host has no method DocumentCapture for the document capture command")
	}
}
