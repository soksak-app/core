package workbench

import "testing"

// The kind value of an account row has the label of its kind as its tooltip (docs/spec/settings.md#plugin-page).
func TestTheKindValueOfAnAccountRowHasTheKindLabelAsItsTooltip(t *testing.T) {
	row := &accountRow{kind: "claude", kindLabel: "Claude Code"}
	if got := accountKindTip(row); got != "Claude Code" {
		t.Fatalf("the tooltip of the kind value claude is %q, want %q", got, "Claude Code")
	}
}
