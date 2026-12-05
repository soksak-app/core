package workbench_test

import (
	"fmt"
	"testing"

	"github.com/egoist/mygo/ui"
)

// textSizesOf returns the font size of each element of the tree whose text is the given text, in tree order.
func textSizesOf(ns []ui.ElementNode, text string) []float32 {
	var sizes []float32
	for _, n := range ns {
		if n.Text == text {
			sizes = append(sizes, n.FontSize)
		}
		sizes = append(sizes, textSizesOf(n.Children, text)...)
	}
	return sizes
}

// Each text of the settings tab is drawn at the size that the design docs/design/settings-projects-plugins.html gives its object, read from the declared
// set-text metrics at the base size: the label of a button (.c-btn, 12.5 points, New set and the folder Browse) and of a small button (.c-btn.sm, 12, Edit and Revert), the number of a
// side row (.c-order-n, 11) and its name (.c-order-row, 12.5), the text of the undo toast in the foot (.c-foot, 11.5) and the closed
// settings hint (.closed-hint, 12).
func TestTheSettingsTextsHaveTheDesignSizes(t *testing.T) {
	type row struct {
		object, text string
		index        int
		want         float32
	}
	var mismatches []string
	judge := func(f *shellFixture, rows []row) {
		for _, r := range rows {
			sizes := textSizesOf(f.tester.ElementTree(), r.text)
			if len(sizes) <= r.index {
				mismatches = append(mismatches, fmt.Sprintf("%s: no text %q", r.object, r.text))
				continue
			}
			if sizes[r.index] != r.want {
				mismatches = append(mismatches, fmt.Sprintf("%s %q: %v points, want %v", r.object, r.text, sizes[r.index], r.want))
			}
		}
	}
	sets := settingsMetricsPage(t, "sidebars")
	judge(sets, []row{{"the small button label", "편집", 0, 12}, {"the button label", "새 세트", 0, 12.5}})
	workspace := settingsMetricsPage(t, "workspace")
	// The first Browse is the menu item of the page Browse; the second is the button of the project folder.
	judge(workspace, []row{{"the button label", "찾아보기", 1, 12.5}, {"the side row number", "1", 0, 11}, {"the side row name", "왼쪽", 0, 12.5}})
	workspace.run("core.settings.change", map[string]any{"key": "gap", "value": 20, "scope": "common"})
	workspace.settle()
	judge(workspace, []row{{"the toast text", "gap: 12 → 20", 0, 11.5}, {"the small button label", "되돌리기", 0, 12}})
	closed := projectWithPlugins(t)
	closed.click("core.chrome.settings", "")
	closed.run("core.settings.close", nil)
	closed.settle()
	judge(closed, []row{{"the closed settings hint", "설정이 닫혀 있다", 0, 12}})
	if len(mismatches) > 0 {
		t.Fatalf("the settings texts differ from the design sizes:\n%v", mismatches)
	}
}

// The option list of a settings select is .c-pop of the design docs/design/settings-projects-plugins.html, whose text is 12.5 points: set-text at the base
// size, the same size as the value in the closed box.
func TestTheSelectOptionListTextIsTheDesignSetText(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	f.click("core.settings-tab.select-value", "font")
	sizes := textSizesOf(f.tester.ElementTree(), "시스템 고정폭")
	if len(sizes) < 2 {
		t.Fatalf("the open font select shows %d texts 시스템 고정폭, want the value and its option; texts %q", len(sizes), f.tester.Texts())
	}
	if sizes[1] != 12.5 {
		t.Fatalf("the option 시스템 고정폭 of the open font select is %v points, want set-text, 12.5", sizes[1])
	}
}
