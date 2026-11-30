package workbench_test

import (
	"slices"
	"strings"
	"testing"
)

// A set that a card chose is a use of the set: the uses line names the space whose cards chose it, and a created set takes no id that a
// card chose, so a deleted set does not come back on the card (docs/spec/settings.md#stored-sets-and-links).
func TestACardChoiceIsAUseOfTheSetAndKeepsItsIdFromANewSet(t *testing.T) {
	f, _ := surfaceShell(t)
	f.settle()
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "sets"})
	f.click("core.settings-tab.create", "")
	created := f.modal().Editing
	if created == nil {
		t.Fatal("the created set is not edited")
	}
	chosen := *created
	f.run("core.card.sidebar.set", map[string]any{"card": f.tabbedCards()[0], "side": "left", "set": chosen})
	f.settle()
	if !slices.ContainsFunc(f.tester.Texts(), func(text string) bool {
		return strings.HasPrefix(text, "· 쓰는 곳: ") && strings.HasSuffix(text, " 카드 1개")
	}) {
		t.Fatalf("the uses line of the chosen set is missing; the texts are %q", f.tester.Texts())
	}
	f.click("core.settings-tab.delete", "delete:"+chosen)
	f.run("core.settings-tab.confirm", map[string]any{"kind": "set", "id": chosen, "answer": "yes"})
	f.settle()
	f.click("core.settings-tab.create", "")
	if status := f.modal(); status.Editing == nil || *status.Editing == chosen {
		t.Fatalf("the set created after the deletion of %s takes %+v", chosen, status.Editing)
	}
}
