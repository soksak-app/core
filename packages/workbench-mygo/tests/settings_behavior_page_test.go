package workbench_test

import (
	"encoding/json"
	"os"
	"testing"
)

// The page behavior shows its groups in every scope: a row that only the global scope sets is drawn disabled in a project scope, not
// left out (docs/spec/settings.md#pages and docs/spec/settings.md#scope-of-a-control).
func TestTheBehaviorPageKeepsItsMemoryAndNoticeGroupsInAProjectScope(t *testing.T) {
	project := storedProject(tab("tab-aaaaaa", "other"))
	f := newTabShell(t, &storedHost{projects: []map[string]any{project}})
	f.open(t)
	f.click("core.chrome.settings", "")
	f.shellFixture.run("core.settings-tab.nav", map[string]any{"page": "behavior"})
	f.shellFixture.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	texts := f.tester.Texts()
	for _, want := range []string{"메모리", "메모리 절약", "알림"} {
		if !listHas(texts, want) {
			t.Fatalf("the project scope of the page 동작 draws no %q; the texts are %q", want, texts)
		}
	}
}

// The row viewProcess draws the description that the declaration gives it (docs/spec/settings.md#pages).
func TestTheBehaviorPageDrawsTheDescriptionOfTheViewProcessRow(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "behavior"})
	f.settle()
	if !f.tester.HasText("새로 여는 보기부터 적용된다.") {
		t.Fatalf("the row 보기 프로세스 draws no description; the texts are %q", f.tester.Texts())
	}
}

func listHas(values []string, want string) bool {
	for _, value := range values {
		if value == want {
			return true
		}
	}
	return false
}

// The rows of the page behavior that only the global scope sets are disabled in a project scope, as the page of the web draws them
// (docs/spec/settings.md#scope-of-a-control).
func TestTheGlobalOnlyRowsOfTheBehaviorPageAreDisabledInAProjectScope(t *testing.T) {
	project := storedProject(tab("tab-aaaaaa", "other"))
	f := newTabShell(t, &storedHost{projects: []map[string]any{project}})
	f.open(t)
	f.click("core.chrome.settings", "")
	f.shellFixture.run("core.settings-tab.nav", map[string]any{"page": "behavior"})
	f.shellFixture.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	nodes := f.tester.ElementTree()
	language, ok := exposedNode(nodes, "core.settings-tab.choice", "language")
	if !ok {
		t.Fatal("no choice of language on the page 동작 in a project scope")
	}
	if !language.Disabled {
		t.Fatal("the global-only row 언어 is enabled in a project scope")
	}
	// The segments of viewProcess are labeled with their values, and the segment of each value takes no press in a project scope.
	segment, ok := labeledNode(nodes, "플러그인마다 하나")
	if !ok {
		t.Fatalf("no segment 플러그인마다 하나 in %q", f.tester.Texts())
	}
	if !segment.Disabled {
		t.Fatal("the global-only row 보기 프로세스 is enabled in a project scope")
	}
}

// The memory delay takes whole minutes from 5 to 480 and refuses a value above the range of the declaration (docs/spec/settings.md#settings-keys).
func TestTheMemoryDelayRefusesMinutesOutsideItsRange(t *testing.T) {
	f := opened(t)
	if err := f.runQuiet("core.settings.set", map[string]any{"patch": map[string]any{"memorySaverDelay": 480}, "scope": "common"}); err != nil {
		t.Fatalf("480 minutes is refused: %v", err)
	}
	if err := f.runQuiet("core.settings.set", map[string]any{"patch": map[string]any{"memorySaverDelay": 481}, "scope": "common"}); err == nil {
		t.Fatal("481 minutes is accepted; the range of the declaration ends at 480")
	}
}

// The rows of the section notices are global only, so a project scope draws them disabled (docs/spec/notifications.md#settings).
func TestTheNoticeRowsOfTheBehaviorPageAreDisabledInAProjectScope(t *testing.T) {
	project := storedProject(tab("tab-aaaaaa", "other"))
	f := newTabShell(t, &storedHost{projects: []map[string]any{project}})
	f.open(t)
	f.click("core.chrome.settings", "")
	f.shellFixture.run("core.settings-tab.nav", map[string]any{"page": "behavior"})
	f.shellFixture.run("core.settings-tab.scope", map[string]any{"scope": "project"})
	// The segments of toastStyle are labeled with their values; each takes no press in a project scope.
	segment, ok := labeledNode(f.tester.ElementTree(), "한 줄")
	if !ok {
		t.Fatalf("no segment 한 줄 of 토스트 모양 in a project scope; the texts are %q", f.tester.Texts())
	}
	if !segment.Disabled {
		t.Fatal("the global-only row 토스트 모양 is enabled in a project scope")
	}
}

// The page 동작 declares a group description only where docs/spec/settings.md states one, so the group 카드 has none.
func TestTheCardGroupOfTheBehaviorPageHasNoDescription(t *testing.T) {
	data, err := os.ReadFile("../src/workbench.json")
	if err != nil {
		t.Fatal(err)
	}
	var declared struct {
		Rows struct {
			Groups struct {
				Behavior []struct {
					ID          string  `json:"id"`
					Description *string `json:"description"`
				} `json:"behavior"`
			} `json:"groups"`
		} `json:"rows"`
	}
	if err := json.Unmarshal(data, &declared); err != nil {
		t.Fatal(err)
	}
	found := false
	for _, group := range declared.Rows.Groups.Behavior {
		if group.ID != "card" {
			continue
		}
		found = true
		if group.Description != nil {
			t.Fatalf("the group card of the page behavior declares the description %q, which the spec does not state", *group.Description)
		}
	}
	if !found {
		t.Fatal("the page behavior declares no group card")
	}
}
