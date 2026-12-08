// A pnpm that is a standalone executable outside an npm package, as pnpm/action-setup installs it on a GitHub runner. It reports the
// version that the test builds into it with -ldflags -X main.version=<version> and does nothing else.
package main

import (
	"fmt"
	"os"
)

var version string

func main() {
	if len(os.Args) != 2 || os.Args[1] != "--version" {
		fmt.Fprintln(os.Stderr, "usage: pnpm --version")
		os.Exit(2)
	}
	fmt.Println(version)
}
