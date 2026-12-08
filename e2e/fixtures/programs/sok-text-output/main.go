// A fixture program of the bundled sok executable for the malformed-output test of runSokProcessWait, which the test builds into a
// program of its system: it writes its arguments as text on the standard output and exits with status 0, which is no JSON answer of
// `process wait`.
package main

import (
	"fmt"
	"os"
	"strings"
)

func main() {
	fmt.Println(strings.Join(os.Args[1:], " "))
}
