//go:build !diagnostics

package host

import "testing"

// A build without diagnostics records no begin of a layout and reads no layout trace: the record returns while the viewports of
// the trace are locked.
// contract: diagnostics.layout-begin.release-build-reads-no-trace
func TestTheBeginOfALayoutOfAReleaseBuildReadsNoTrace(t *testing.T) {
	layoutViewports.mu.Lock()
	defer layoutViewports.mu.Unlock()
	recordLayoutBegin(1)
}
