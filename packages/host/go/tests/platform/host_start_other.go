//go:build !darwin && !linux

package platform

import (
	"fmt"
	"runtime"
)

// ActivitySources are the sources of the activity observers, which this operating system does not register.
var ActivitySources = []string{}

// RunHostStart answers that the start of a host is not implemented on this operating system.
func RunHostStart(func() int) (int, error) {
	return 0, fmt.Errorf("the start of a host is not implemented on %s", runtime.GOOS)
}
