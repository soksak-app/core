package workbench_test

import (
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The warning of a plugin names its state: an absent or available plugin is missing and a disabled plugin is turned off. A refused or a
// requires plugin is an error, which the one error path shows in place of a warning notice (docs/spec/plugins.md#missing-plugins).
func TestTheWarningOfAPluginStatesItsState(t *testing.T) {
	frame := workbench.SidebarFrame{Missing: []workbench.MissingSection{{ID: "gone.a", Plugin: "gone"}, {ID: "gone.b", Plugin: "gone"}}}
	cases := map[string]string{
		"available": "플러그인이 없어 섹션 2개를 못 보여 준다.",
		"disabled":  "플러그인이 꺼져 있어 섹션 2개를 못 보여 준다.",
	}
	for state, want := range cases {
		lines := workbench.MissingLines(frame, func(string) workbench.PluginLine { return workbench.PluginLine{Name: "고", State: state} })
		if len(lines) != 1 || lines[0].Text != want || lines[0].Error {
			t.Fatalf("the %s warning is %+v, want the text %q and no error", state, lines, want)
		}
	}
	lines := workbench.MissingLines(frame, func(string) workbench.PluginLine { return workbench.PluginLine{Name: "고", State: "refused"} })
	if len(lines) != 1 || !lines[0].Error {
		t.Fatalf("a refused plugin gives %+v, want an error", lines)
	}
}
