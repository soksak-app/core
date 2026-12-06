package workbench

import (
	"context"
	"encoding/json"
	"strings"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// The row pluginsStarter of the host-call table runs the method PluginsStarter of the host, which refuses a state that is not a
// string with the argument error of its decoder before it reaches the plugins of the host.
// contract: plugins.starter.rejects-invalid-request
func TestHostCallsRefuseAPluginsStarterStateOfAnotherType(t *testing.T) {
	call, ok := hostCalls(&host.Host{})["pluginsStarter"]
	if !ok {
		t.Fatal("hostCalls has no pluginsStarter")
	}
	_, err := call(context.Background(), json.RawMessage(`{"state":3}`))
	if err == nil || !strings.Contains(err.Error(), "argument request.state must be a string") {
		t.Fatalf("pluginsStarter error %v", err)
	}
}
