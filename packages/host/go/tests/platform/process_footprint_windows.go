package platform

import "fmt"

// FootprintFailurePrefix answers the start of the error of a footprint reading of the process pid that does not exist: Windows
// opens the process first, and a pid without a process cannot be opened.
func FootprintFailurePrefix(pid int) string {
	return fmt.Sprintf("OpenProcess %d: ", pid)
}
