package workbench

import (
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"testing"
)

// noticeMergeCase is a case of docs/spec/cases/notice-merges.json.
type noticeMergeCase struct {
	Name  string `json:"name"`
	Steps []struct {
		Restore []any `json:"restore"`
		Show    *struct {
			Kind   string `json:"kind"`
			Title  string `json:"title"`
			Source string `json:"source"`
		} `json:"show"`
		Close *int `json:"close"`
	} `json:"steps"`
	Entries []noticeMergeEntry `json:"entries"`
	Toasts  []noticeMergeToast `json:"toasts"`
}

type noticeMergeEntry struct {
	Title string `json:"title"`
	Count int    `json:"count"`
	Read  bool   `json:"read"`
}

type noticeMergeToast struct {
	Kind  string `json:"kind"`
	Title string `json:"title"`
	Count int    `json:"count"`
}

// TestEachNoticeMergeCaseGivesItsEntries runs each case of notice-merges.json on the notice store of the workbench
// (docs/spec/notifications.md#notices).
func TestEachNoticeMergeCaseGivesItsEntries(t *testing.T) {
	text, err := os.ReadFile(filepath.Join("..", "..", "..", "docs", "spec", "cases", "notice-merges.json"))
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []noticeMergeCase `json:"cases"`
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	sources := map[string]NoticeSource{
		"plugin": {Kind: "plugin", Plugin: "acme"},
		"card a": {Kind: "card", Card: "a", Tab: "t1", Plugin: "acme", Label: "build"},
		"card b": {Kind: "card", Card: "b", Tab: "t2", Plugin: "acme", Label: "logs"},
		"card c": {Kind: "card", Card: "c", Tab: "t3", Plugin: "acme", Label: "shell"},
	}
	for _, each := range file.Cases {
		t.Run(each.Name, func(t *testing.T) {
			store := NewShownErrors(func(string) {})
			store.SetFocusSource(func() string { return "c" })
			ids := []string{}
			for _, step := range each.Steps {
				switch {
				case step.Restore != nil:
					if err := store.RestoreNotices(map[string]any{"format": 2, "notices": step.Restore}); err != nil {
						t.Fatal(err)
					}
					ids = append(ids, "")
				case step.Show != nil:
					ids = append(ids, store.Notify(noticeFields{Kind: step.Show.Kind, Title: step.Show.Title}, sources[step.Show.Source]))
				default:
					if !store.CloseNotice(ids[*step.Close]) {
						t.Fatalf("the notice of step %d is not shown", *step.Close)
					}
					ids = append(ids, "")
				}
			}
			got := []noticeMergeEntry{}
			for _, entry := range store.EntryStatuses() {
				got = append(got, noticeMergeEntry{Title: entry["title"].(string), Count: entry["count"].(int), Read: entry["read"].(bool)})
			}
			if !reflect.DeepEqual(got, each.Entries) {
				t.Errorf("the entries are %+v, want %+v", got, each.Entries)
			}
			toasts := []noticeMergeToast{}
			for _, toast := range store.ToastStatuses() {
				toasts = append(toasts, noticeMergeToast{Kind: toast.Kind, Title: toast.Title, Count: toast.Count})
			}
			if !reflect.DeepEqual(toasts, each.Toasts) {
				t.Errorf("the toasts are %+v, want %+v", toasts, each.Toasts)
			}
		})
	}
}
