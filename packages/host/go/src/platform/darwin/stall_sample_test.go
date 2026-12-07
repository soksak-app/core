//go:build darwin

package darwin

import (
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"
)

// The sample of the threads of the process is the report of /usr/bin/sample for its pid in the file of the path, and the schedule
// of the process holds the processor time that it used.
// contract: platform.darwin.stall-sample-reads-the-threads-and-the-schedule
func TestTheStallSampleReadsTheThreadsAndTheSchedule(t *testing.T) {
	path := filepath.Join(t.TempDir(), "sample.txt")
	if err := (implementation{}).SampleThreads(path); err != nil {
		t.Fatal(err)
	}
	report, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if want := "[" + strconv.Itoa(os.Getpid()) + "]"; !strings.Contains(string(report), want) {
		t.Fatalf("the sample report does not name the process %s:\n%s", want, report)
	}
	if _, cpu, err := (implementation{}).StallSchedule(); err != nil || cpu == 0 {
		t.Fatalf("the schedule answered the processor time %d and %v", cpu, err)
	}
}
