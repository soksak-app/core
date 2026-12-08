// A fixture program of the bundled sok executable for the tests of runSokProcessWait, which each test builds into a program of its
// system: it takes the arguments `process wait <pid> --config-dir <directory>` and answers `{"pid", "ended": true}` on the standard
// output once the operating system reports that the process of <pid> does not run. It exits with status 1 and a message on the standard
// error for other arguments and for a process that still runs.
package main

import (
	"encoding/json"
	"fmt"
	"os"
	"regexp"
	"strconv"

	"sokprocesswait/platform"
	_ "sokprocesswait/platform/darwin"
	_ "sokprocesswait/platform/linux"
	_ "sokprocesswait/platform/windows"
)

func fail(format string, args ...any) {
	fmt.Fprintf(os.Stderr, format+"\n", args...)
	os.Exit(1)
}

func main() {
	args := os.Args[1:]
	if len(args) != 5 || args[0] != "process" || args[1] != "wait" || args[3] != "--config-dir" {
		quoted, _ := json.Marshal(args)
		fail("unexpected arguments %s", quoted)
	}
	if !regexp.MustCompile(`^[1-9][0-9]*$`).MatchString(args[2]) {
		fail("process wait requires a PID, found %q", args[2])
	}
	pid, err := strconv.Atoi(args[2])
	if err != nil {
		fail("process wait requires a PID, found %q", args[2])
	}
	if info, err := os.Stat(args[4]); err != nil || !info.IsDir() {
		fail("%s is not a directory", args[4])
	}
	running, err := platform.Runs(pid)
	if err != nil {
		fail("process %d: %v", pid, err)
	}
	if running {
		fail("process %d still runs", pid)
	}
	answer, _ := json.Marshal(map[string]any{"pid": pid, "ended": true})
	fmt.Println(string(answer))
}
