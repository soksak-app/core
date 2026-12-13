package workbench

import (
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"testing"
	"time"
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
		Close   *int   `json:"close"`
		Advance *int64 `json:"advance"`
		Toggle  bool   `json:"toggle"`
		Quiet   bool   `json:"quiet"`
		Hold    *int   `json:"hold"`
		Release *int   `json:"release"`
		Focus   string `json:"focus"`
		// ClearAll removes the entries of the center, as core.notices.clear-all does.
		ClearAll bool `json:"clearAll"`
	} `json:"steps"`
	Entries []noticeMergeEntry `json:"entries"`
	Toasts  []noticeMergeToast `json:"toasts"`
	Lines   []noticeMergeLine  `json:"lines"`
}

type noticeMergeLine struct {
	Card  string `json:"card"`
	Title string `json:"title"`
}

type noticeMergeEntry struct {
	Title string `json:"title"`
	Count int    `json:"count"`
	Read  bool   `json:"read"`
}

type noticeMergeToast struct {
	Kind      string `json:"kind"`
	Title     string `json:"title"`
	Count     int    `json:"count"`
	Remaining *int64 `json:"remaining"`
}

// caseTimer is a timer of the clock of a case, which advance runs when its time comes.
type caseTimer struct {
	at  time.Time
	run func()
}

// TestEachNoticeMergeCaseGivesItsEntries runs each case of notice-merges.json on the notice store of the workbench
// (docs/spec/notifications.md#notices).
// contract: notice-merges.every-case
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
			focused := "c"
			store.SetFocusSource(func() string { return focused })
			// The clock of the window and its timers belong to the test: advance runs each timer whose time came, in the order of its time.
			clock := time.Date(2026, 12, 6, 10, 0, 0, 0, time.UTC)
			timers := []*caseTimer{}
			store.UseClock(func() time.Time { return clock })
			store.StartToastExpiry(func(ms int64, run func()) func() {
				timer := &caseTimer{at: clock.Add(time.Duration(ms) * time.Millisecond), run: run}
				timers = append(timers, timer)
				return func() { timers = slices.DeleteFunc(timers, func(other *caseTimer) bool { return other == timer }) }
			}, func() {})
			ids := []string{}
			for _, step := range each.Steps {
				switch {
				case step.Advance != nil:
					end := clock.Add(time.Duration(*step.Advance) * time.Millisecond)
					for {
						due := slices.DeleteFunc(slices.Clone(timers), func(timer *caseTimer) bool { return timer.at.After(end) })
						if len(due) == 0 {
							break
						}
						next := slices.MinFunc(due, func(a, b *caseTimer) int { return a.at.Compare(b.at) })
						timers = slices.DeleteFunc(timers, func(timer *caseTimer) bool { return timer == next })
						clock = next.at
						next.run()
					}
					clock = end
					ids = append(ids, "")
				case step.Toggle:
					store.ToggleNotices()
					ids = append(ids, "")
				case step.Hold != nil:
					store.Hold(ids[*step.Hold], true)
					ids = append(ids, "")
				case step.Release != nil:
					store.Hold(ids[*step.Release], false)
					ids = append(ids, "")
				case step.Focus != "":
					// The shell records the focus and tells the store, which reads the notices of the card.
					focused = step.Focus
					store.CardFocused(step.Focus)
					ids = append(ids, "")
				case step.ClearAll:
					store.ClearAllNotices()
					ids = append(ids, "")
				case step.Quiet:
					store.ConfigureQuietToasts(true)
					ids = append(ids, "")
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
				toasts = append(toasts, noticeMergeToast{Kind: toast.Kind, Title: toast.Title, Count: toast.Count, Remaining: toast.Remaining})
			}
			if !reflect.DeepEqual(toasts, each.Toasts) {
				t.Errorf("the toasts are %+v, want %+v", toasts, each.Toasts)
			}
			lines := []noticeMergeLine{}
			for _, card := range []string{"a", "b", "c"} {
				if toast := store.cardNotice(card); toast != nil {
					lines = append(lines, noticeMergeLine{Card: card, Title: displayTitle(toast)})
				}
			}
			if !reflect.DeepEqual(lines, each.Lines) {
				t.Errorf("the lines are %+v, want %+v", lines, each.Lines)
			}
		})
	}
}
