//go:build windows

package windows

import (
	"reflect"
	"testing"
)

// contract: platform.windows.memory-pressure.notifications-become-levels
func TestTheMemoryNotificationsBecomeTheLevels(t *testing.T) {
	for _, c := range []struct {
		low, high bool
		want      string
	}{
		{false, true, "normal"},
		{false, false, "warn"},
		{true, false, "critical"},
	} {
		if level := memoryLevel(c.low, c.high); level != c.want {
			t.Fatalf("low %v, high %v: level %q, want %q", c.low, c.high, level, c.want)
		}
	}
}

// contract: platform.windows.memory-pressure.notifications-become-levels
func TestTheMemoryWatchWaitsForTheNotificationsThatAreNotSignaled(t *testing.T) {
	for _, c := range []struct {
		level     string
		low, high bool
	}{
		{"normal", true, false},
		{"warn", true, true},
		{"critical", false, true},
	} {
		if low, high := memoryWaits(c.level); low != c.low || high != c.high {
			t.Fatalf("level %q: waits for low %v and high %v, want %v and %v", c.level, low, high, c.low, c.high)
		}
	}
}

// contract: platform.windows.memory-pressure.notifications-become-levels
func TestTheMemoryNotificationsOfTheSystemNameALevel(t *testing.T) {
	notifications, level, err := openMemoryNotifications()
	if err != nil {
		t.Fatal(err)
	}
	defer notifications.close()
	if level != "normal" && level != "warn" && level != "critical" {
		t.Fatalf("level %q", level)
	}
}

type memoryReport struct {
	level string
	seq   uint64
}

// contract: platform.windows.memory-pressure.reports-changes-with-seq
func TestTheMemoryPressureReportsEachChangeWithTheNextSeq(t *testing.T) {
	var reports []memoryReport
	source := memoryPressureSource{level: "normal"}
	if err := source.inject("warn"); err == nil || err.Error() != "the memory pressure source did not accept the level warn" {
		t.Fatalf("injection before the start: %v", err)
	}
	source.report = func(level string, seq uint64) { reports = append(reports, memoryReport{level, seq}) }
	source.receive("normal")
	source.receive("critical")
	for _, level := range []string{"critical", "warn", "warn", "normal"} {
		if err := source.inject(level); err != nil {
			t.Fatal(err)
		}
	}
	if err := source.inject("high"); err == nil || err.Error() != "the memory pressure source did not accept the level high" {
		t.Fatalf("unknown level: %v", err)
	}
	want := []memoryReport{{"critical", 1}, {"warn", 2}, {"normal", 3}}
	if !reflect.DeepEqual(reports, want) {
		t.Fatalf("reports %v, want %v", reports, want)
	}
}

// contract: platform.windows.memory-pressure.reports-changes-with-seq
func TestASecondMemoryPressureSourceIsRefused(t *testing.T) {
	source := memoryPressureSource{level: "normal", report: func(string, uint64) {}}
	if err := source.start(func(string, uint64) {}); err == nil || err.Error() != "the memory pressure source is already started" {
		t.Fatalf("second start: %v", err)
	}
}
