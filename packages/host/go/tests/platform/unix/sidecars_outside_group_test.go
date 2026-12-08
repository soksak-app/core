//go:build unix

package unix

// Checks that a process outside the group of a sidecar does not hold its end on macOS and Linux (CheckASidecarThatExitsFailsWhileAProcessOutsideItsGroupKeepsTheOutput of tests/support/sidecars_outside_group.go).

import (
	"testing"

	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// contract: sidecars.end.is-the-process-exit
func TestASidecarThatExitsFailsWhileAProcessOutsideItsGroupKeepsTheOutput(t *testing.T) {
	support.CheckASidecarThatExitsFailsWhileAProcessOutsideItsGroupKeepsTheOutput(t)
}
