//go:build diagnostics

package platform

import (
	"encoding/json"
	"errors"
	"testing"
)

// The pid of diagnostics.process.exit is a JSON integer from 1 to 2147483647; a missing pid, a pid that is no JSON integer and a
// pid outside that range are refused with ErrProcessID.
// contract: diagnostics.process-exit.pid-is-a-positive-32-bit-integer
func TestThePidOfAProcessExitIsAPositive32BitInteger(t *testing.T) {
	for _, accepted := range []struct {
		raw  string
		want int32
	}{{"1", 1}, {"4242", 4242}, {"2147483647", 2147483647}} {
		if got, err := ParseProcessID(json.RawMessage(accepted.raw)); err != nil || got != accepted.want {
			t.Fatalf("the pid %s answered %d and %v, want %d", accepted.raw, got, err, accepted.want)
		}
	}
	for _, refused := range []string{"", "null", "0", "-1", "2147483648", "1.5", `"42"`, "true", "[1]"} {
		if got, err := ParseProcessID(json.RawMessage(refused)); !errors.Is(err, ErrProcessID) || got != 0 {
			t.Fatalf("the pid %q answered %d and %v, want %v", refused, got, err, ErrProcessID)
		}
	}
	if ErrProcessID.Error() != "pid must be a positive integer" {
		t.Fatalf("the refusal reads %q", ErrProcessID)
	}
}
