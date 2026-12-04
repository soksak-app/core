//go:build !darwin && !linux

package platform

import (
	"fmt"
	"runtime"
)

// SocketPathLimit answers that the endpoint socket path is not implemented on this operating system.
func SocketPathLimit() (int, error) {
	return 0, fmt.Errorf("the endpoint socket path is not implemented on %s", runtime.GOOS)
}
