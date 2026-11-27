package workbench_test

import (
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The sidebar note of a plugin names its state in the design words: an absent or available plugin is missing (없어), and a disabled plugin is
// turned off (꺼져 있어). A refused or a requires plugin has no note, because the one error path shows it (docs/spec/plugins.md#missing-plugins).
func TestTheSidebarNoteOfAPluginStatesItsState(t *testing.T) {
	frame := workbench.SidebarFrame{Missing: []workbench.MissingSection{{ID: "gone.a", Plugin: "gone"}, {ID: "gone.b", Plugin: "gone"}}}
	cases := map[string]string{
		"available": "고 플러그인이 없어 섹션 2개를 못 보여 준다",
		"disabled":  "고 플러그인이 꺼져 있어 섹션 2개를 못 보여 준다",
	}
	for state, want := range cases {
		lines := workbench.MissingLines(frame, func(string) workbench.PluginLine { return workbench.PluginLine{Name: "고", State: state} })
		if len(lines) != 1 || lines[0].Note != want {
			t.Fatalf("the %s note is %+v, want %q", state, lines, want)
		}
	}
	lines := workbench.MissingLines(frame, func(string) workbench.PluginLine { return workbench.PluginLine{Name: "고", State: "refused"} })
	if len(lines) != 1 || lines[0].Note != "" {
		t.Fatalf("a refused plugin has the note %+v", lines)
	}
}
