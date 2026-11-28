package workbench

import (
	"slices"
	"testing"
)

// A refused plugin of a sidebar section is an error of the one error path: its text is written to the application log under the place
// `sidebar <sidebar> plugin <id>`, and no warning notice stands for it (docs/spec/plugins.md#missing-plugins).
func TestARefusedPluginOfASidebarIsAnErrorOfItsSidebarPlace(t *testing.T) {
	var logged []string
	m := &missingNotices{
		store:  NewShownErrors(func(line string) { logged = append(logged, line) }),
		shown:  map[string]map[string]string{},
		errors: map[string]map[string]bool{},
	}
	m.reconcile("win", "", []MissingLine{{Plugin: "refd", Count: 1, Title: "refd(refd)", Text: "플러그인을 불러오지 못해 섹션 1개를 못 보여 준다.", Note: ""}})
	want := "sidebar win plugin refd: 플러그인을 불러오지 못해 섹션 1개를 못 보여 준다."
	if !slices.Contains(logged, want) {
		t.Fatalf("the application log holds %q, want %q", logged, want)
	}
}
