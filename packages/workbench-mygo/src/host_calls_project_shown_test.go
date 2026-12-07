package workbench

import (
	"context"
	"encoding/json"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// The workbench commits its selected project through the row projectShown of the host-call table, which runs the method
// ProjectShown of the host with the request of the call, so the host decodes it.
// contract: projects.shown-command-is-registered
func TestHostCallsServeProjectShown(t *testing.T) {
	call, ok := hostCalls(&host.Host{})["projectShown"]
	if !ok {
		t.Fatal("hostCalls has no projectShown")
	}
	_, err := call(context.Background(), json.RawMessage(`true`))
	if err == nil || err.Error() != "argument request must be an object, not a boolean" {
		t.Fatalf("projectShown error %v", err)
	}
}
