package workbench_test

import (
	"errors"
	"testing"
)

// The head of the open center has the close control, the element core.notices.toggle, which runs core.notices.toggle
// (docs/spec/notifications.md#notice-center).
func TestTheOpenCenterHasItsCloseControl(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	if err := f.finish("core.notices.add", map[string]any{"card": f.tabbedCards()[0], "kind": "info", "title": "Shown"}); err != nil {
		t.Fatal(err)
	}
	f.click("core.chrome.notices", "")
	f.settle()
	if !f.has("core.notices.toggle", "") {
		t.Fatal("the open center has no close control core.notices.toggle")
	}
}

// An entry of the center has its close control only while its notice shows as a toast or on a status line, because core.notices.close
// closes only a shown notice (docs/spec/notifications.md#notice-center); the entry stays after its toast closes.
func TestACenterEntryHasNoCloseControlAfterItsToastCloses(t *testing.T) {
	f := noSidebarShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	const failure = "the operation did not finish"
	f.shell.StartFailed(errors.New(failure))
	f.shownRecords()
	id := f.noticeFor(failure)
	if id == "" {
		t.Fatal("the failure shows no toast")
	}
	f.run("core.notices.close", map[string]any{"id": id})
	f.click("core.chrome.notices", "")
	f.settle()
	if _, ok := keyed(f.tester.ElementTree(), "core.notices.entry", id); !ok {
		t.Fatalf("the center does not show the entry %s", id)
	}
	if _, shown := keyed(f.tester.ElementTree(), "core.notices.close", id); shown {
		t.Fatal("the entry of a closed notice still has a close control")
	}
}
