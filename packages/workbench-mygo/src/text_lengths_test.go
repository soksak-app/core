package workbench

import (
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"unicode/utf8"

	"github.com/egoist/mygo/ui"
	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// textLengthCases is docs/spec/cases/text-lengths.json.
type textLengthCases struct {
	Character string `json:"character"`
	Limits    []struct {
		Name   string `json:"name"`
		Min    int    `json:"min"`
		Max    int    `json:"max"`
		Prefix string `json:"prefix"`
	} `json:"limits"`
	Refusals []struct {
		Prefix string `json:"prefix"`
		Count  int    `json:"count"`
		Keep   int    `json:"keep"`
	} `json:"refusals"`
	ErrorLines []struct {
		Count int `json:"count"`
		Title int `json:"title"`
		Text  int `json:"text"`
	} `json:"errorLines"`
	ElementTexts []struct {
		Count int `json:"count"`
		Keep  int `json:"keep"`
	} `json:"elementTexts"`
	LabelTexts []struct {
		Count int `json:"count"`
		Keep  int `json:"keep"`
	} `json:"labelTexts"`
}

func readTextLengthCases(t *testing.T) textLengthCases {
	t.Helper()
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "text-lengths.json"))
	if err != nil {
		t.Fatal(err)
	}
	var cases textLengthCases
	if err := json.Unmarshal(text, &cases); err != nil {
		t.Fatal(err)
	}
	return cases
}

// textLengthChecks returns the checks of the limit name, each of which returns nil for an accepted text.
func textLengthChecks(t *testing.T, name string) []func(text string) error {
	t.Helper()
	quoted := func(text string) json.RawMessage {
		encoded, _ := json.Marshal(text)
		return encoded
	}
	switch name {
	case "tab.title", "tab.footer", "tab.error":
		return []func(string) error{func(text string) error { return checkTabReport(name, text) }}
	case "notice.title":
		return []func(string) error{func(text string) error {
			_, err := checkNoticeFields(map[string]json.RawMessage{"kind": quoted("info"), "title": quoted(text)})
			return err
		}}
	case "notice.text":
		return []func(string) error{func(text string) error {
			_, err := checkNoticeFields(map[string]json.RawMessage{"kind": quoted("info"), "title": quoted("t"), "text": quoted(text)})
			return err
		}}
	case "notice.action.label":
		return []func(string) error{func(text string) error {
			action, _ := json.Marshal(map[string]string{"label": text, "command": "core.app.quit"})
			_, err := checkNoticeAction(action)
			if err != nil && strings.Contains(err.Error(), "label") {
				return err
			}
			return nil
		}}
	case "group.name":
		// The name that core.group.rename and a group of core.layout.plan take.
		return []func(string) error{func(text string) error {
			_, err := layout.GroupName(text)
			return err
		}}
	case "group.request":
		return []func(string) error{func(text string) error {
			_, err := groupRequest(groupCreateParam{Request: quoted(text)})
			return err
		}}
	case "group.choices":
		// A name of the choices of a stored owned group, which the reading of the stored layout checks (docs/spec/groups.md#storage).
		return []func(string) error{func(text string) error {
			return readOwnedChoices(t, []string{text, "b"})
		}}
	case "card.badge":
		// The text of core.card.badge (docs/spec/groups.md#owned-groups).
		return []func(string) error{func(text string) error {
			_, err := badgeText(quoted(text))
			return err
		}}
	case "account.source", "account.usage.label":
		// The source of a login and the label of a usage line that the status program of an account prints
		// (docs/spec/plugins.md#accounts).
		return []func(string) error{func(text string) error {
			status := map[string]any{"login": true, "source": text, "until": nil, "usage": []any{}}
			if name == "account.usage.label" {
				status = map[string]any{"login": nil, "source": nil, "until": nil,
					"usage": []any{map[string]any{"label": text, "used": 0, "resets": nil}}}
			}
			stdout, _ := json.Marshal(status)
			if _, reason := statusReason(string(stdout)); reason != "" {
				return errors.New(reason)
			}
			return nil
		}}
	case "settings.set.title":
		// The title of a sidebar set that core.settings.sets.update changes and that the check of the stored sets reads.
		return []func(string) error{
			func(text string) error {
				_, err := UpdateSet([]StoredSet{{ID: "set-1", Title: "t", Sections: []string{}, Layout: "list"}}, "set-1", &text, nil)
				return err
			},
			func(text string) error {
				set := map[string]any{"id": "set-1", "title": text, "sections": []any{}, "layout": "list"}
				return validateSidebars([]any{set}, []any{}, "lengths", nil)
			},
		}
	case "settings.value.text":
		// The value of a Text setting of a declared maxLength of 40 (docs/spec/settings.md#controls).
		return []func(string) error{func(text string) error {
			return validateDeclared(SettingDefinition{Key: "probe.text", Type: "string", MaxLength: 40}, text)
		}}
	case "settings.value.address":
		// The value of an address setting, and the line under its field.
		return []func(string) error{
			func(text string) error {
				return validateDeclared(SettingDefinition{Key: "probe.address", Type: "address"}, text)
			},
			func(text string) error {
				if line := addressLine(text); line != "" {
					return errors.New(line)
				}
				return nil
			},
		}
	case "settings.value.folder":
		return []func(string) error{func(text string) error {
			return validateDeclared(SettingDefinition{Key: "probe.folder", Type: "folder"}, text)
		}}
	case "program.app":
		// The app of a program state value (docs/spec/program-state.md#value).
		return []func(string) error{func(text string) error {
			if _, problem := ProgramValue(map[string]any{"state": "idle", "pid": nil, "app": text}); problem != "" {
				return errors.New(problem)
			}
			return nil
		}}
	case "url.open":
		// The address of core.url.open (docs/spec/cli.md#opening-an-address).
		return []func(string) error{CheckURL}
	case "url.link", "url.deep-link":
		// The host library holds the URL that the host opens and the URL of a deep link; the workbench checks neither.
		return nil
	case "settings.page.title":
		// The manifest reader of the SDK checks the head title of a core page with its core option; the workbench reads the checked pages.
		return nil
	case "skill.description", "registry.description":
		// sok checks the description of its agent skill and the descriptions of a registry index.
		return nil
	case "tab.state.label":
		// The host checks the label of a tab state entry that it stores.
		return nil
	case "notifications.request.title", "notifications.request.body":
		// The host library checks the title and the body of a notification request (host-go replays them).
		return nil
	}
	t.Fatalf("the limit %s has no check in the mygo workbench", name)
	return nil
}

// readOwnedChoices reads a stored layout whose root is the group card-3 of card-1 and card-2, owned by the tab tab-1 with the choices
// choices, and returns the refusal of the reading.
func readOwnedChoices(t *testing.T, choices []string) error {
	t.Helper()
	data, err := json.Marshal(map[string]any{"name": "g", "leader": "card-1", "owner": "tab-1", "choices": choices})
	if err != nil {
		t.Fatal(err)
	}
	stored := `{"root": {"box": "card-3", "data": ` + string(data) + `, "inner": {"cut": "x", "kids": [` +
		`{"share": 0.5, "node": {"card": "card-1"}}, {"share": 0.5, "node": {"card": "card-2"}}]}}}`
	var state layout.State
	if err := json.Unmarshal([]byte(stored), &state); err != nil {
		t.Fatal(err)
	}
	gap := 12.0
	grid, err := layout.New(nil, layout.Options{Gap: &gap})
	if err != nil {
		t.Fatal(err)
	}
	_, err = layout.ReadTree(state, nil, json.RawMessage(`"card-3"`), json.RawMessage(`3`), layout.GroupOptions{Head: 30}, grid)
	return err
}

// TestEachLimitOfATabReportAndOfANoticeCountsUnicodeScalarValues checks each limit of text-lengths.json with the letter a and with a
// character outside the basic plane (docs/spec/plugins.md#tab-reports, docs/spec/notifications.md#notices).
// contract: text-lengths.every-case
func TestEachLimitOfATabReportAndOfANoticeCountsUnicodeScalarValues(t *testing.T) {
	cases := readTextLengthCases(t)
	for _, limit := range cases.Limits {
		for index, check := range textLengthChecks(t, limit.Name) {
			// The text of count characters of the limit: its prefix, then the character.
			textOf := func(character string, count int) string {
				return limit.Prefix + strings.Repeat(character, count-utf8.RuneCountInString(limit.Prefix))
			}
			for _, character := range []string{"a", cases.Character} {
				if err := check(textOf(character, limit.Max)); err != nil {
					t.Errorf("%s check %d refuses %d of %s: %v", limit.Name, index, limit.Max, character, err)
				}
				if check(textOf(character, limit.Max+1)) == nil {
					t.Errorf("%s check %d accepts %d of %s", limit.Name, index, limit.Max+1, character)
				}
			}
			if limit.Min > 0 && check(strings.Repeat("a", limit.Min-1)) == nil {
				t.Errorf("%s check %d accepts %d characters", limit.Name, index, limit.Min-1)
			}
		}
	}
}

// TestTheCutOfARefusedOperationOfATabKeepsWholeScalarValues checks the shown text of each refusal of text-lengths.json.
func TestTheCutOfARefusedOperationOfATabKeepsWholeScalarValues(t *testing.T) {
	cases := readTextLengthCases(t)
	for _, refusal := range cases.Refusals {
		shown, _ := tabRefusal(refusal.Prefix, strings.Repeat(cases.Character, refusal.Count))
		want := refusal.Prefix + strings.Repeat(cases.Character, refusal.Keep)
		if refusal.Keep < refusal.Count {
			want += "…"
		}
		if shown != want {
			t.Errorf("a cause of %d characters shows %d characters, want %d", refusal.Count, len([]rune(shown)), len([]rune(want)))
		}
	}
}

// TestTheTitleAndTheTextOfAnErrorLineCountScalarValues checks the split of each error line of text-lengths.json.
func TestTheTitleAndTheTextOfAnErrorLineCountScalarValues(t *testing.T) {
	cases := readTextLengthCases(t)
	for _, line := range cases.ErrorLines {
		title, text := splitNotice(strings.Repeat(cases.Character, line.Count))
		if title != strings.Repeat(cases.Character, line.Title) || text != strings.Repeat(cases.Character, line.Text) {
			t.Errorf("a line of %d characters gives a title of %d and a text of %d characters", line.Count, len([]rune(title)), len([]rune(text)))
		}
	}
}

// TestTheTextOfAnElementItemIsCutAtWholeScalarValues checks the cases "elementTexts": the text of an element item of a window
// snapshot keeps its first characters, Unicode scalar values (docs/spec/exposure.md#window-snapshot).
func TestTheTextOfAnElementItemIsCutAtWholeScalarValues(t *testing.T) {
	cases := readTextLengthCases(t)
	if len(cases.ElementTexts) == 0 {
		t.Fatal("text-lengths.json holds no elementTexts")
	}
	for _, item := range cases.ElementTexts {
		for _, character := range []string{"a", cases.Character} {
			if got, want := snapshotText(strings.Repeat(character, item.Count)), strings.Repeat(character, item.Keep); got != want {
				t.Errorf("%d of %s is cut to %d characters, want %d", item.Count, character, utf8.RuneCountInString(got), item.Keep)
			}
		}
	}
}

// TestTheAuditLabelIsCutAtWholeScalarValues checks the cases "labelTexts": the label of an unbound element of the audit is trimmed and
// keeps its first characters, Unicode scalar values (docs/spec/exposure.md#user-interface).
func TestTheAuditLabelIsCutAtWholeScalarValues(t *testing.T) {
	cases := readTextLengthCases(t)
	if len(cases.LabelTexts) == 0 {
		t.Fatal("text-lengths.json holds no labelTexts")
	}
	for _, item := range cases.LabelTexts {
		for _, character := range []string{"a", cases.Character} {
			label := "  " + strings.Repeat(character, item.Count) + "  "
			unbound := Audit([]ui.ElementNode{{Role: ui.RoleButton, Actions: interactive, Label: label}})
			want := strings.Repeat(character, item.Keep)
			if len(unbound) != 1 || unbound[0].Text != want {
				t.Fatalf("the label of %d of %s is cut to %q, want %d of it", item.Count, character, unbound, item.Keep)
			}
		}
	}
}
