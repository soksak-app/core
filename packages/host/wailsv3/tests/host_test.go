package adapter_test

// Checks the run of the Wails application (host.go).

import (
	"context"
	"encoding/json"
	"testing"

	adapter "github.com/soksak-app/core/packages/host/wailsv3/src"
)

// A command of a page has no page to run on while no application runs, so the request fails with the name of the command.
// contract: wailsv3.host.page-command-needs-a-running-application
func TestAPageCommandWithoutARunningApplicationFails(t *testing.T) {
	reply, err := adapter.RunPageCommand(context.Background(), "main", "core.layout.reset", json.RawMessage(`{}`))
	if err == nil || err.Error() != "run command core.layout.reset: no application runs" || reply != nil {
		t.Fatalf("the command answered %s, %v; want the error that no application runs", reply, err)
	}
}
