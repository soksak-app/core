//go:build windows

package windows

import (
	"strings"
	"testing"
	"time"
)

// contract: platform.windows.clock.monotonic-reads-unbiased-interrupt-time
func TestTheMonotonicClockAdvancesInNanoseconds(t *testing.T) {
	first, err := implementation{}.MonotonicNanos()
	if err != nil {
		t.Fatal(err)
	}
	if first == 0 {
		t.Fatal("the monotonic clock read 0")
	}
	time.Sleep(20 * time.Millisecond)
	second, err := implementation{}.MonotonicNanos()
	if err != nil {
		t.Fatal(err)
	}
	if elapsed := second - first; second < first || elapsed < uint64(15*time.Millisecond) || elapsed > uint64(time.Second) {
		t.Fatalf("the clock moved from %d to %d over a sleep of 20 ms", first, second)
	}
}

// contract: platform.windows.events.native-ring-is-empty
func TestTheNativeRingHoldsNothingAndLosesNothing(t *testing.T) {
	system := implementation{}
	if n, err := system.PullNativeEvents(make([]byte, 16)); n != 0 || err != nil {
		t.Fatalf("pull: %d, %v", n, err)
	}
	if _, err := system.PullNativeEvents(nil); err == nil {
		t.Fatal("an empty buffer is accepted")
	}
	for channel := uint8(0); channel < 2; channel++ {
		if events, bytes, err := system.TakeNativeEventLoss(channel); events != 0 || bytes != 0 || err != nil {
			t.Fatalf("loss of channel %d: %d events, %d bytes, %v", channel, events, bytes, err)
		}
	}
}

// contract: platform.windows.events.native-ring-is-empty
func TestTheBootAndThePolicyAreCheckedAsTheNativeLayerChecksThem(t *testing.T) {
	system := implementation{}
	if err := system.SetEventBoot("1791500000-4242_a"); err != nil {
		t.Fatal(err)
	}
	for _, refused := range []string{"", "a b", "a\"b", strings.Repeat("a", 65)} {
		if system.SetEventBoot(refused) == nil {
			t.Fatalf("boot %q is accepted", refused)
		}
	}
	if err := system.SetNativeEventPolicy([5]int8{-1, 0, 2, 3, 4}); err != nil {
		t.Fatal(err)
	}
	for _, refused := range [][5]int8{{0, 0, 0, 0, 5}, {-2, 0, 0, 0, 0}} {
		if system.SetNativeEventPolicy(refused) == nil {
			t.Fatalf("policy %v is accepted", refused)
		}
	}
}
