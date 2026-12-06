//go:build darwin

package darwin

import (
	"testing"
	"time"
)

// The processor time of the process grows with the work that the process does and never decreases.
// contract: platform.darwin.processor-time-grows-with-the-work
func TestTheProcessorTimeGrowsWithTheWorkOfTheProcess(t *testing.T) {
	start, err := implementation{}.ProcessorTime()
	if err != nil {
		t.Fatal(err)
	}
	deadline := time.Now().Add(10 * time.Second)
	sum := uint64(0)
	for {
		for i := uint64(0); i < 1_000_000; i++ {
			sum += i * i
		}
		now, err := implementation{}.ProcessorTime()
		if err != nil {
			t.Fatal(err)
		}
		if now < start {
			t.Fatalf("the processor time decreased from %v to %v", start, now)
		}
		if now-start >= 10*time.Millisecond {
			return
		}
		if time.Now().After(deadline) {
			t.Fatalf("the processor time grew by %v in 10 seconds of work (sum %d), want 10ms", now-start, sum)
		}
	}
}
