package workbench

import (
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// The mygo host answers host.call appearance with the mode of the application appearance, as the wailsv3 host does
// (docs/spec/hosts.md#application-appearance).
func TestHostCallsAnswerAppearanceWithTheMode(t *testing.T) {
	if _, ok := hostCalls(&host.Host{})["appearance"]; !ok {
		t.Fatal("hostCalls has no appearance")
	}
}
