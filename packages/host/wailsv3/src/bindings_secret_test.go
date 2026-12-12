package adapter

import (
	"reflect"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// The secret host calls are methods of the host that the call entrance serves, so each one is a method of the bound type. The
// entrance reads the methods when it is created, so a method of another shape fails the creation (docs/spec/host-contract.md#contract-cases,
// settings.secret.host-calls).
// contract: settings.secret.host-calls
func TestTheSecretHostCallsAreMethodsOfTheBoundHost(t *testing.T) {
	if _, err := NewBindings(&host.Host{}); err != nil {
		t.Fatal(err)
	}
	for _, method := range []string{"SecretSet", "SecretGet", "SecretDelete", "AccountKeySet", "AccountKeyGet", "AccountKeyDelete"} {
		if _, ok := reflect.TypeOf(&host.Host{}).MethodByName(method); !ok {
			t.Fatalf("the host has no method %s for the secret host call", method)
		}
	}
}
