//go:build linux

package linux

import "testing"

var spConnectionActivityHeld func() bool

func init() { bind("sp_connection_activity_held", &spConnectionActivityHeld) }

// A hold holds the activity of the library until a release, and a call that requests the current state changes nothing.
// contract: platform.linux.connection-activity-hold-until-release
func TestAHoldHoldsTheConnectionActivityUntilItsRelease(t *testing.T) {
	if err := ensureNative(); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { spConnectionActivityHold(false) })
	for _, step := range []struct {
		held bool
		want bool
	}{{true, true}, {true, true}, {false, false}, {false, false}} {
		if err := (implementation{}).HoldConnectionActivity(step.held); err != nil {
			t.Fatal(err)
		}
		if got := spConnectionActivityHeld(); got != step.want {
			t.Fatalf("after a hold of %t the activity is held %t, want %t", step.held, got, step.want)
		}
	}
}
