package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// A row of a Status is at least 36 points high, the row height of the settings design (docs/spec/settings.md#controls).
func TestAStatusRowIsAtLeastThirtySixPointsHigh(t *testing.T) {
	r, surface := openStatusPage(t)
	r.call(surface, "runtime.native.call", stateChange(statusRows))
	r.f.settle()
	row, ok := exposedNode(r.f.tester.ElementTree(), "core.settings-tab.status-row", "textprobe.state:a")
	if !ok {
		t.Fatalf("no status row textprobe.state:a: %q", r.f.tester.Texts())
	}
	if row.Bounds.H < 36 {
		t.Fatalf("the status row is %v points high, want at least 36", row.Bounds.H)
	}
}

// A row of a Status is an item of its list, the box of the rows (docs/spec/settings.md#status, F1987-8.85).
func TestAStatusRowIsAListItem(t *testing.T) {
	r, surface := openStatusPage(t)
	r.call(surface, "runtime.native.call", stateChange(statusRows))
	r.f.settle()
	row, ok := exposedNode(r.f.tester.ElementTree(), "core.settings-tab.status-row", "textprobe.state:a")
	if !ok {
		t.Fatalf("no status row textprobe.state:a: %q", r.f.tester.Texts())
	}
	if row.Role != ui.RoleListItem {
		t.Fatalf("the status row has role %v, want the list item role %v", row.Role, ui.RoleListItem)
	}
}
