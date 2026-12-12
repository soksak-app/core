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

// A show of the same kind, title and text from an origin is a redraw: it changes no notice (docs/spec/notifications.md#notices).
func TestARedrawFromAnOriginChangesNoEntry(t *testing.T) {
	store := workbench.NewShownErrors(func(string) {})
	source := workbench.NoticeSource{Kind: "core"}
	first := store.NotifyFrom("origin-a", workbench.NoticeFields{Kind: "warning", Title: "Outdated", Text: "v1"}, source)
	store.ReadNotice(first)
	before := store.EntryStatuses()[0]
	redraw := store.NotifyFrom("origin-a", workbench.NoticeFields{Kind: "warning", Title: "Outdated", Text: "v1"}, source)
	after := store.EntryStatuses()[0]
	if redraw != first || after["id"] != before["id"] || after["at"] != before["at"] || after["count"] != before["count"] || after["read"] != before["read"] {
		t.Fatalf("redraw changed the entry from %v to %v", before, after)
	}
}

// A new content of an occurrence that the person closed is the next occurrence: it merges into the entry, counts and shows it again as
// a toast under a new id, while a redraw of the same content leaves it closed (docs/spec/notifications.md#notices).
func TestANewShowFromAClosedOriginCountsAndShowsTheEntryAgain(t *testing.T) {
	store := workbench.NewShownErrors(func(string) {})
	source := workbench.NoticeSource{Kind: "core"}
	first := store.NotifyFrom("origin-a", workbench.NoticeFields{Kind: "warning", Title: "Outdated", Text: "v1"}, source)
	if !store.CloseNotice(first) {
		t.Fatal("the notice was not closed")
	}
	if redraw := store.NotifyFrom("origin-a", workbench.NoticeFields{Kind: "warning", Title: "Outdated", Text: "v1"}, source); redraw != first {
		t.Fatalf("the redraw of the closed occurrence is %s, want %s", redraw, first)
	}
	if toasts := store.ToastStatuses(); len(toasts) != 0 {
		t.Fatalf("a redraw of a closed occurrence opened a toast again: %+v", toasts)
	}
	second := store.NotifyFrom("origin-a", workbench.NoticeFields{Kind: "warning", Title: "Outdated", Text: "v2"}, source)
	if second == first {
		t.Fatalf("the next occurrence kept the id %s of the closed showing", first)
	}
	if toasts := store.ToastStatuses(); len(toasts) != 1 || toasts[0].ID != second || toasts[0].Count != 2 {
		t.Fatalf("the toasts are %+v, want the entry %s shown again with count 2", toasts, second)
	}
	entries := store.EntryStatuses()
	if len(entries) != 1 || entries[0]["text"] != "v2" {
		t.Fatalf("the entries are %v, want one entry with text v2", entries)
	}
}
