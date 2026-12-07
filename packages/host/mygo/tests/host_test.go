package adapter_test

// Checks the run of the mygo application (host.go).

import (
	"errors"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	adapter "github.com/soksak-app/core/packages/host/mygo/src"
)

// contract: mygo.framework.start-builds-the-workbench
func TestTheStartWithoutAWorkbenchFails(t *testing.T) {
	err := adapter.Run(nil, host.Options{}, nil)
	if !errors.Is(err, adapter.ErrNoWorkbench) || err.Error() != "no workbench is installed" {
		t.Fatalf("the start without a workbench returned %v", err)
	}
}
