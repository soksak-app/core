package cgorunpath

import (
	"debug/elf"
	"os"
	"slices"
	"strings"
	"testing"
)

// TestRunPath calls the C function and checks that the test executable carries the folder that FIXTURE_RUN_PATH names as a run
// path of its dynamic section.
func TestRunPath(t *testing.T) {
	if Value() != 2 {
		t.Fatalf("the C function returned %d, not 2", Value())
	}
	want := os.Getenv("FIXTURE_RUN_PATH")
	if want == "" {
		t.Fatal("FIXTURE_RUN_PATH is not set")
	}
	executable, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	file, err := elf.Open(executable)
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	var paths []string
	for _, tag := range []elf.DynTag{elf.DT_RUNPATH, elf.DT_RPATH} {
		values, err := file.DynString(tag)
		if err != nil {
			t.Fatal(err)
		}
		for _, value := range values {
			paths = append(paths, strings.Split(value, ":")...)
		}
	}
	if !slices.Contains(paths, want) {
		t.Fatalf("the run paths of %s are %q, not %s", executable, paths, want)
	}
}
