// A stand-in cargo of the tests of cargoCommand on Windows (packages/window-check/test/cargo.test.mjs), where a program is an
// executable and no shell program of packages/window-check/fixtures/cargo-command starts. It prints the folder of its executable relative to the folder
// that CARGO_FIXTURE_ROOT names, with / between its segments, as each shell program of that folder prints its folder.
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
