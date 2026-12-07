//go:build darwin

package darwin

import (
	"bytes"
	"testing"
)

// A hold begins the activity of the process once, a hold while it is held changes nothing, and a release ends it once; the
// library records each change as the event native.connection.activity.
// contract: platform.darwin.connection-activity-hold-until-release
func TestAHoldHoldsTheConnectionActivityUntilItsRelease(t *testing.T) {
	system := implementation{}
	if err := system.SetNativeEventPolicy([5]int8{2, -1, -1, -1, -1}); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := system.HoldConnectionActivity(false); err != nil {
			t.Error(err)
		}
	})
	buffer := make([]byte, 1<<16)
	if _, err := system.PullNativeEvents(buffer); err != nil {
		t.Fatal(err)
	}
	for _, step := range []struct {
		held   bool
		events int
		record string
	}{
		{true, 1, `native.connection.activity{"held":true}`},
		{true, 0, `native.connection.activity{"held":true}`},
		{false, 1, `native.connection.activity{"held":false}`},
		{false, 0, `native.connection.activity{"held":false}`},
	} {
		if err := system.HoldConnectionActivity(step.held); err != nil {
			t.Fatal(err)
		}
		size, err := system.PullNativeEvents(buffer)
		if err != nil {
			t.Fatal(err)
		}
		if got := bytes.Count(buffer[:size], []byte(step.record)); got != step.events {
			t.Fatalf("a hold of %t recorded %d events %s, want %d", step.held, got, step.record, step.events)
		}
	}
}
