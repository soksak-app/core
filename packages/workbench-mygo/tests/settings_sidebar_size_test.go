package workbench_test

import (
	"strings"
	"testing"
)

// A sidebar size takes an integer of its design range: minimum and first width from 80 to 400 and 800, maximum from 200 to 800
// (docs/spec/settings.md#layout-values).
func TestASidebarSizeOutsideItsDesignRangeIsRefused(t *testing.T) {
	var writes []saved
	store := settingsStore(t, &writes)
	// Each patch keeps the order minimum, first width, maximum valid where the range allows it, so the refusal comes from the range.
	cases := []struct {
		patch map[string]any
		want  string
	}{
		{map[string]any{"sidebarMinWidth": 70.0}, "sidebarMinWidth: 70 is not an integer from 80 to 400"},
		{map[string]any{"sidebarMinWidth": 410.0, "sidebarWidth": 410.0, "sidebarMaxWidth": 500.0}, "sidebarMinWidth: 410 is not an integer from 80 to 400"},
		{map[string]any{"sidebarMaxWidth": 190.0, "sidebarWidth": 190.0}, "sidebarMaxWidth: 190 is not an integer from 200 to 800"},
		{map[string]any{"sidebarWidth": 70.0, "sidebarMinWidth": 80.0}, "sidebarWidth: 70 is not an integer from 80 to 800"},
	}
	for _, c := range cases {
		err := store.Set(c.patch, "common")
		if err == nil || !strings.Contains(err.Error(), c.want) {
			t.Errorf("%v: %v, want a refusal that says %q", c.patch, err, c.want)
		}
	}
	if len(writes) != 0 {
		t.Fatalf("a refused size was written: %+v", writes)
	}
}
