package workbench

import (
	"context"
	"encoding/json"
	"strings"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// The mygo host answers host.call documentCapture with the still capture of the host library, so a call with a request that is not
// JSON is refused by the request argument of that capture (docs/spec/native-surfaces.md#region-capture).
func TestHostCallsAnswerDocumentCaptureWithTheSharedStillCapture(t *testing.T) {
	call, ok := hostCalls(&host.Host{})["documentCapture"]
	if !ok {
		t.Fatal("hostCalls has no documentCapture")
	}
	_, err := call(context.Background(), json.RawMessage("not json"))
	if err == nil || !strings.Contains(err.Error(), "argument request is not JSON") {
		t.Fatalf("documentCapture did not reach the capture request argument: %v", err)
	}
}
