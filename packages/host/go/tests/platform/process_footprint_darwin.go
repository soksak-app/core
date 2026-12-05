//go:build darwin

package platform

import "fmt"

// FootprintFailurePrefix answers the start of the error of a footprint reading of the process pid that does not exist: Darwin
// reads the footprint through the task name port of the process, and task_name_for_pid refuses a pid without a process.
func FootprintFailurePrefix(pid int) string {
	return fmt.Sprintf("task_name_for_pid for pid %d: kern_return ", pid)
}
