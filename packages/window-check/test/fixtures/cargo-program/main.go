// A stand-in cargo of the tests of cargoCommand (packages/window-check/test/cargo.test.mjs), built on every system under the
// executable name of cargo. It prints the folder of its executable relative to the folder that CARGO_FIXTURE_ROOT names, with /
// between its segments, so a case knows which cargo ran.
package main

import (
	"fmt"
	"os"
	"path/filepath"
)

func main() {
	executable, err := os.Executable()
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	folder, err := filepath.Rel(os.Getenv("CARGO_FIXTURE_ROOT"), filepath.Dir(executable))
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	fmt.Println(filepath.ToSlash(folder))
}
