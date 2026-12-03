//go:build linux && diagnostics

package linux

import (
	"reflect"
	"testing"
)

func TestTheDiagnosticCallbackTableHasEachEntryOfTheHeaderInItsOrder(t *testing.T) {
	if got, want := names(diagnosticCallbacks), declared(t, "SP_HOST_DIAGNOSTIC_CALLBACKS"); !reflect.DeepEqual(got, want) {
		t.Fatalf("the diagnostic callback table differs from SP_HOST_DIAGNOSTIC_CALLBACKS of host_callbacks.h:\n got %v\nwant %v", got, want)
	}
}
