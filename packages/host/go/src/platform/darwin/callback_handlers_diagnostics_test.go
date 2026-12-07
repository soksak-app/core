//go:build darwin && diagnostics

package darwin

import (
	"reflect"
	"testing"
)

// contract: platform.native.diagnostic-callback-table-follows-the-header
func TestTheDiagnosticCallbackTableHasEachEntryOfTheHeaderInItsOrder(t *testing.T) {
	if got, want := fields(t, diagnosticCallbackHandlers()), declared(t, "SP_HOST_DIAGNOSTIC_CALLBACKS"); !reflect.DeepEqual(got, want) {
		t.Fatalf("the diagnostic callback table differs from SP_HOST_DIAGNOSTIC_CALLBACKS of host_callbacks.h:\n got %v\nwant %v", got, want)
	}
}
