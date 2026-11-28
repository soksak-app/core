package failing

import "testing"

// TestFails fails by its own assertion, which the run ends at once. No time limit judges it, so a loaded machine gives the same result.
func TestFails(t *testing.T) {
	t.Fatal("TestFails fails by its assertion")
}
