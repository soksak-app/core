//go:build windows

package windows

import (
	"fmt"
	"os"
	"strings"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// The footprint of this test process is its private commit with its working set, and the footprint of a process id that no
// process has fails at the open of the process (docs/spec/performance-trace.md).
// contract: platform.windows.process-footprint-is-the-private-commit
func TestTheFootprintIsThePrivateCommitAndTheWorkingSet(t *testing.T) {
	got, err := (implementation{}).ProcessFootprint(os.Getpid())
	if err != nil {
		t.Fatalf("the footprint of this process failed: %v", err)
	}
	if got.Total == 0 || got.Internal != got.Total || got.Resident == 0 {
		t.Fatalf("the footprint is %+v, want a private commit above zero as the total and the internal part, and a working set", got)
	}
	others := got
	others.Total, others.Internal, others.Resident = 0, 0, 0
	if others != (platform.ProcessFootprint{}) {
		t.Fatalf("the footprint holds parts that Windows does not report: %+v", got)
	}
	// Process ids are multiples of 4 below 2^32, so an odd id names no process.
	const missing = 1<<30 + 1
	_, err = (implementation{}).ProcessFootprint(missing)
	if want := fmt.Sprintf("OpenProcess %d: ", missing); err == nil || !strings.HasPrefix(err.Error(), want) {
		t.Fatalf("the footprint of a missing process failed with %v, want an error that starts with %q", err, want)
	}
}
