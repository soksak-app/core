package workbench_test

import "testing"

// A stored width outside the range of its own slider is refused at load, and the error names the key and the value
// (docs/spec/settings.md#layout-values).
func TestAStoredWidthOutsideItsSliderRangeIsRefusedAtLoad(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	err := store.Begin(map[string]any{"sidebarWidth": float64(70)}, nil, "")
	if err == nil || err.Error() != "settings.json: Invalid setting sidebarWidth: 70 is not an integer from 80 to 800" {
		t.Fatalf("the stored width 70 outside its slider range is not refused by file, key and value: %v", err)
	}
}

// A change may leave a minimum above the width: the relation between valid values is stored and drawn with its line
// (docs/spec/settings.md#layout-values).
func TestAChangeMayLeaveTheMinimumAboveTheWidth(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	if err := store.Begin(map[string]any{"sidebarMinWidth": float64(120), "sidebarMaxWidth": float64(480), "sidebarWidth": float64(190)}, nil, ""); err != nil {
		t.Fatal(err)
	}
	if err := store.Change("sidebarMinWidth", float64(300), "common"); err != nil {
		t.Fatalf("the change that leaves the minimum above the width is refused: %v", err)
	}
}
