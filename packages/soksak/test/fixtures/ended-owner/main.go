// The owner of the ended copies of the sweep test (packages/soksak/test/workspace-copy-sweep.test.mjs): a process ID that has ended
// and that no other process takes while the test runs. The program starts a copy of itself that exits at once, waits for its end, and
// prints its process ID; the system of the build keeps that ID from a new process (platform/<os>/) until the standard input of the
// program closes, and the program then exits.
package main

import (
	"fmt"
	"io"
	"os"

	"endedowner/platform"
	_ "endedowner/platform/darwin"
	_ "endedowner/platform/linux"
	_ "endedowner/platform/windows"
)

func main() {
	if len(os.Args) == 2 && os.Args[1] == "end" {
		return
	}
	executable, err := os.Executable()
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	pid, err := platform.StartEnded(executable, "end")
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	fmt.Println(pid)
	if _, err := io.Copy(io.Discard, os.Stdin); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
