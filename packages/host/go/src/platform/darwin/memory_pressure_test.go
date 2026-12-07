//go:build darwin

package darwin

// The memory pressure owner of the Go module against the answers of the native library. The library reports on the main queue,
// which a test of this package does not run, so the test replaces the bound functions with ones that answer as the library
// answers and calls the report function of the library itself.

import (
	"testing"
	"unsafe"
)

// A refused start keeps the report in force, a started source hands each report of the library to the report function, and an
// injection that the library refuses names the level.
// contract: platform.darwin.memory-pressure-reports-an-injected-level
func TestTheSourceReportsTheLevelsOfTheLibrary(t *testing.T) {
	savedStart, savedInject, savedReport := native.StartMemoryPressure, native.MainSpMemoryPressureInject, memoryPressureReport
	t.Cleanup(func() {
		native.StartMemoryPressure, native.MainSpMemoryPressureInject, memoryPressureReport = savedStart, savedInject, savedReport
	})
	var earlier []string
	memoryPressureReport = func(level string, _ uint64) { earlier = append(earlier, level) }
	native.StartMemoryPressure = func() bool { return false }
	if err := (implementation{}).OnMemoryPressure(func(string, uint64) {}); err == nil || err.Error() != "failed to start the memory pressure source" {
		t.Fatalf("a refused start answered %v", err)
	}
	level := native.CString("warn")
	defer native.Free(unsafe.Pointer(level))
	goHost_memory_pressure(level, 1)
	if len(earlier) != 1 || earlier[0] != "warn" {
		t.Fatalf("after a refused start the report in force received %v", earlier)
	}
	type report struct {
		level string
		seq   uint64
	}
	var reports []report
	native.StartMemoryPressure = func() bool { return true }
	if err := (implementation{}).OnMemoryPressure(func(level string, seq uint64) { reports = append(reports, report{level, seq}) }); err != nil {
		t.Fatal(err)
	}
	goHost_memory_pressure(level, 2)
	if len(reports) != 1 || reports[0] != (report{"warn", 2}) {
		t.Fatalf("the started source reported %v", reports)
	}
	var injected []string
	native.MainSpMemoryPressureInject = func(level *byte) bool {
		injected = append(injected, native.GoString(level))
		return native.GoString(level) != "low"
	}
	if err := (implementation{}).InjectMemoryPressure("critical"); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).InjectMemoryPressure("low"); err == nil || err.Error() != "the memory pressure source did not accept the level low" {
		t.Fatalf("the refused level low answered %v", err)
	}
	if len(injected) != 2 || injected[0] != "critical" || injected[1] != "low" {
		t.Fatalf("the library received the levels %v", injected)
	}
}
