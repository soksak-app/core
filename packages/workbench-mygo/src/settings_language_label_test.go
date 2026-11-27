package workbench

import "testing"

// The automatic language choice takes its label from the declared rows labels, the same item the web host reads.
func TestTheAutomaticLanguageLabelIsDeclared(t *testing.T) {
	catalog, err := ReadSettingsCatalog()
	if err != nil {
		t.Fatal(err)
	}
	if got := catalog.Rows.Labels["language"]["auto"]; got != "자동 (시스템)" {
		t.Fatalf("the declared language label of the automatic choice is %q, want %q", got, "자동 (시스템)")
	}
}
