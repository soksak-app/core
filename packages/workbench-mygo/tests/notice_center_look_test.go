package workbench_test

import (
	"testing"
)

// The read-all control of the open center is an icon of the head, so its label is not a text.
func TestTheCenterReadAllIsAnIconNotAText(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	if err := f.finish("core.notices.add", map[string]any{"card": f.tabbedCards()[0], "kind": "info", "title": "Shown"}); err != nil {
		t.Fatal(err)
	}
	f.click("core.chrome.notices", "")
	f.settle()
	// The label of the icon is 모두 읽음으로; a text that equals 모두 읽음 would be a drawn text button.
	for _, text := range f.tester.Texts() {
		if text == "모두 읽음" {
			t.Fatalf("the center draws the text button 모두 읽음; the read-all control is an icon, and the texts are %q", f.tester.Texts())
		}
	}
}

// The foot states the lifetime rule without a trailing period.
func TestTheCenterFootStatesTheRuleWithoutAPeriod(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	f.click("core.chrome.notices", "")
	f.settle()
	if f.tester.HasText("오류는 지울 때까지, 나머지는 7일 동안 남는다.") {
		t.Fatalf("the foot ends the rule with a period; the texts are %q", f.tester.Texts())
	}
	if !f.tester.HasText("오류는 지울 때까지, 나머지는 7일 동안 남는다") {
		t.Fatalf("the foot shows no lifetime rule; the texts are %q", f.tester.Texts())
	}
}

// An empty center shows the bell above the text of its filter.
func TestTheEmptyCenterShowsTheEmptyState(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	f.click("core.chrome.notices", "")
	f.settle()
	if !f.tester.HasText("알림이 없다") {
		t.Fatalf("the empty center shows no 알림이 없다; the texts are %q", f.tester.Texts())
	}
}

// An entry has a side column whose close control is labelled with the title of the entry, except a progress entry.
func TestAnEntryHasASideCloseControlLabelledWithItsTitle(t *testing.T) {
	f := layoutShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	if err := f.finish("core.notices.add", map[string]any{"card": f.tabbedCards()[0], "kind": "info", "title": "Side"}); err != nil {
		t.Fatal(err)
	}
	f.click("core.chrome.notices", "")
	f.settle()
	if !f.tester.HasText("Side 지우기") {
		t.Fatalf("the entry has no close control labelled Side 지우기 in its side column; the texts are %q", f.tester.Texts())
	}
}
