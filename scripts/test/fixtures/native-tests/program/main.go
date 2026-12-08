// A fixture program in place of a native test executable of scripts/native-tests.mjs. The test that builds it chooses its behavior with
// -ldflags "-X main.mode=<mode>": fine passes, broken fails with exit 3, checkpoint passes with the line of a checkpoint, and slow runs
// past the limit of its test.
package main

import (
	"fmt"
	"os"
	"time"
)

var mode string

func main() {
	switch mode {
	case "fine":
		fmt.Println("fine")
	case "broken":
		fmt.Fprintln(os.Stderr, "broken")
		os.Exit(3)
	case "checkpoint":
		fmt.Println("checkpoint=outer-restored source=ABC")
	case "slow":
		time.Sleep(30 * time.Second)
	default:
		fmt.Fprintf(os.Stderr, "unknown mode %q\n", mode)
		os.Exit(2)
	}
}
