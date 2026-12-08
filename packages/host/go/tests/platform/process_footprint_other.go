//go:build !darwin && !linux && !windows

package platform

import (
	"fmt"
	"runtime"
)

// FootprintFailurePrefix answers the error by which this operating system refuses every footprint reading: the footprint is not
// implemented on it.
func FootprintFailurePrefix(int) string {
	return fmt.Sprintf("process footprint is not implemented on %s", runtime.GOOS)
}
