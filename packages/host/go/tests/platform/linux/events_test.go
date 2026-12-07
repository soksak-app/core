//go:build linux

package linux

// The event ring, its clock and its policy of the Linux module (src/platform/linux/events.go) against the native library.

import (
	"strings"
	"testing"
)

// The ring refuses an empty buffer, a policy level outside -1 to 4 and a boot identifier outside its form, accepts the values of
// their forms, gives the descriptor of its wake pipe, and a take of the loss of a channel empties it.
// contract: platform.linux.event-ring-refuses-values-outside-their-forms
func TestTheEventRingRefusesValuesOutsideTheirForms(t *testing.T) {
	system := current(t)
	if _, err := system.PullNativeEvents(nil); err == nil || err.Error() != "pull native events: the buffer is empty" {
		t.Fatalf("a pull into an empty buffer answered %v", err)
	}
	if _, err := system.PullNativeEvents(make([]byte, 4096)); err != nil {
		t.Fatal(err)
	}
	if err := system.SetNativeEventPolicy([5]int8{5, 0, 0, 0, 0}); err == nil || !strings.Contains(err.Error(), "a level is -1 to 4") {
		t.Fatalf("the policy level 5 answered %v", err)
	}
	if err := system.SetNativeEventPolicy([5]int8{-1, 0, 1, 2, 4}); err != nil {
		t.Fatal(err)
	}
	if err := system.SetEventBoot("a boot"); err == nil || !strings.Contains(err.Error(), `"a boot"`) {
		t.Fatalf("the boot identifier with a space answered %v", err)
	}
	if err := system.SetEventBoot("boot-1_A"); err != nil {
		t.Fatal(err)
	}
	if descriptor, err := system.NativeEventWake(); err != nil || descriptor < 0 {
		t.Fatalf("the wake pipe answered %d and %v", descriptor, err)
	}
	if _, _, err := system.TakeNativeEventLoss(0); err != nil {
		t.Fatal(err)
	}
	if events, bytes, err := system.TakeNativeEventLoss(0); err != nil || events != 0 || bytes != 0 {
		t.Fatalf("a take after a take answered %d events, %d bytes and %v", events, bytes, err)
	}
}

// The monotonic clock of the ring does not go back.
// contract: platform.linux.event-clock-does-not-go-back
func TestTheClockOfTheEventRingDoesNotGoBack(t *testing.T) {
	system := current(t)
	first, err := system.MonotonicNanos()
	if err != nil {
		t.Fatal(err)
	}
	second, err := system.MonotonicNanos()
	if err != nil {
		t.Fatal(err)
	}
	if first == 0 || second < first {
		t.Fatalf("the clock read %d and then %d", first, second)
	}
}
