package workbench_test

import (
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// A show from an origin that holds a shown notice of the same kind and title rewrites the notice and adds no count
// (docs/spec/notifications.md#notices).
func TestAShowFromTheSameOriginRewritesTheNoticeWithoutACount(t *testing.T) {
	store := workbench.NewShownErrors(func(string) {})
	source := workbench.NoticeSource{Kind: "core"}
	first := store.NotifyFrom("origin-a", workbench.NoticeFields{Kind: "warning", Title: "Outdated", Text: "v1"}, source)
	second := store.NotifyFrom("origin-a", workbench.NoticeFields{Kind: "warning", Title: "Outdated", Text: "v2"}, source)
	entries := store.EntryStatuses()
	if second != first || len(entries) != 1 {
		t.Fatalf("the repeated show made %d entries with id %s, want one entry %s", len(entries), second, first)
	}
	if entries[0]["text"] != "v2" || entries[0]["count"] != 1 {
		t.Fatalf("the entry is %v, want text v2 with count 1", entries[0])
	}
}

// A redraw of an occurrence that the person closed leaves it closed; a changed text of its origin is the next occurrence, which
// shows the entry again under a new id and counts (docs/spec/notifications.md#notices, as notices-store.test.mjs).
func TestAShowFromAClosedOriginRewritesTheEntryAndOpensNoToast(t *testing.T) {
	store := workbench.NewShownErrors(func(string) {})
	source := workbench.NoticeSource{Kind: "core"}
	first := store.NotifyFrom("origin-a", workbench.NoticeFields{Kind: "warning", Title: "Outdated", Text: "v1"}, source)
	if !store.CloseNotice(first) {
		t.Fatal("the notice was not closed")
	}
	store.NotifyFrom("origin-a", workbench.NoticeFields{Kind: "warning", Title: "Outdated", Text: "v1"}, source)
	if toasts := store.ToastStatuses(); len(toasts) != 0 {
		t.Fatalf("the redraw of a closed occurrence opened a toast again: %+v", toasts)
	}
	second := store.NotifyFrom("origin-a", workbench.NoticeFields{Kind: "warning", Title: "Outdated", Text: "v2"}, source)
	if toasts := store.ToastStatuses(); len(toasts) != 1 || second == first || toasts[0].Count != 2 {
		t.Fatalf("the next occurrence showed %+v with id %s, want one toast of count 2 under a new id", toasts, second)
	}
	entries := store.EntryStatuses()
	if len(entries) != 1 || entries[0]["text"] != "v2" {
		t.Fatalf("the entries are %v, want one entry with text v2", entries)
	}
}
