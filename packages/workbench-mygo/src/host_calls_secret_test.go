package workbench

import (
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// The mygo host answers the secret host calls of the workbench page with the keychain store of the host, so each name of the
// secret host calls is in the host call map (docs/spec/host-contract.md#contract-cases, settings.secret.host-calls).
// contract: settings.secret.host-calls
func TestHostCallsServeTheSecretHostCalls(t *testing.T) {
	calls := hostCalls(&host.Host{})
	for _, name := range []string{"secretSet", "secretGet", "secretDelete"} {
		if _, ok := calls[name]; !ok {
			t.Fatalf("hostCalls has no %s; the workbench page of the mygo host cannot call it", name)
		}
	}
}
