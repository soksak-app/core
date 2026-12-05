//go:build linux

package platform

import "fmt"

// FootprintFailurePrefix answers the start of the error of a footprint reading of the process pid that does not exist: Linux
// reads the footprint from /proc/<pid>/status first, and a pid without a process has no such file.
func FootprintFailurePrefix(pid int) string {
	return fmt.Sprintf("read /proc/%d/status: ", pid)
}
