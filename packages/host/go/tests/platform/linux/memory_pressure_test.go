//go:build linux

package linux

// The memory pressure source of the Linux module (src/platform/linux/memory_pressure.go) against the pressure stall triggers of the
// kernel that the native library opens.

import (
	"slices"
	"sync"
	"testing"
)

// pressureReport is one report of the memory pressure source.
type pressureReport struct {
	level string
	seq   uint64
}

// An injection before the start and an unknown level are refused, an injected level reaches the report during the injection, and a
// second start is refused while the first source keeps its report.
// contract: platform.linux.memory-pressure-reports-an-injected-level
func TestAnInjectedLevelReachesTheReportOfTheSource(t *testing.T) {
	system := current(t)
	if err := system.InjectMemoryPressure("warn"); err == nil || err.Error() != "the memory pressure source did not accept the level warn" {
		t.Fatalf("an injection before the start answered %v", err)
	}
	var lock sync.Mutex
	var reports []pressureReport
	if err := system.OnMemoryPressure(func(level string, seq uint64) {
		lock.Lock()
		reports = append(reports, pressureReport{level, seq})
		lock.Unlock()
	}); err != nil {
		t.Fatal(err)
	}
	// The kernel can report a level of its own at any time, so each check looks at the reports that came during its injection.
	for _, level := range []string{"critical", "normal"} {
		lock.Lock()
		mark := len(reports)
		lock.Unlock()
		if err := system.InjectMemoryPressure(level); err != nil {
			t.Fatal(err)
		}
		lock.Lock()
		during := slices.Clone(reports[mark:])
		lock.Unlock()
		if !slices.ContainsFunc(during, func(report pressureReport) bool { return report.level == level }) {
			t.Fatalf("the injection of %s gave the reports %v", level, during)
		}
	}
	lock.Lock()
	for index := 1; index < len(reports); index++ {
		if reports[index].seq <= reports[index-1].seq {
			t.Fatalf("the reports %v do not number in order", reports)
		}
	}
	lock.Unlock()
	if err := system.InjectMemoryPressure("low"); err == nil || err.Error() != "the memory pressure source did not accept the level low" {
		t.Fatalf("the unknown level low answered %v", err)
	}
	if err := system.OnMemoryPressure(func(string, uint64) {}); err == nil || err.Error() != "failed to start the memory pressure source" {
		t.Fatalf("a second start answered %v", err)
	}
}
