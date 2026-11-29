package workbench_test

import (
	"errors"
	"strings"
	"testing"
	"unicode/utf16"
)

// A save that the surface refuses with a cause longer than the tab error limit shows the operation and a cause within the limit, and
// the error does not stop the shell (docs/spec/plugins.md#tab-reports).
func TestASaveRefusedWithALongCauseShowsTheOperationWithinTheLimit(t *testing.T) {
	f := modifiedShell(t)
	f.viewCalled("tab-aaaaaa", "runtime.command.register", map[string]any{"name": "notes.save"})
	f.host.failForwards = errors.New("write refused " + strings.Repeat("x", 1100))
	f.run(t, "core.tab.close", `{"tab":"tab-aaaaaa"}`)
	f.settle()
	item, ok := exposedNode(f.tester.ElementTree(), "core.picker.item", "save")
	if !ok {
		t.Fatal("no save item")
	}
	f.tester.ClickAt(item.Bounds.X+4, item.Bounds.Y+4)
	f.pending.drain(t)
	f.tester.Frame()
	shown := f.shownRecords()
	var text string
	for _, record := range shown {
		if record.where == "tab error tab-aaaaaa" {
			text = record.text
		}
	}
	if !strings.HasPrefix(text, "저장하지 못했습니다 · notes.save: write refused ") {
		t.Fatalf("the shell showed %q", shown)
	}
	// The log line of the error is the shown text and the full cause after it, which the display writes once.
	shownText, full, cut := strings.Cut(text, "; full cause: ")
	if !cut || !strings.HasSuffix(full, strings.Repeat("x", 1100)) {
		t.Fatalf("the log line does not hold the full cause: %q", text)
	}
	if n := len(utf16.Encode([]rune(shownText))); n > 1024 {
		t.Fatalf("the shown error has %d characters, which is over the limit of 1024", n)
	}
	f.settle()
	if len(f.tabsOf("main")) != 2 {
		t.Fatal("the tab closed")
	}
}
