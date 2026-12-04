//go:build windows

package windows

import (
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
