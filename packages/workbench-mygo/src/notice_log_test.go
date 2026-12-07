package workbench

import (
	"slices"
	"testing"
)

// A notice that appears or merges writes one application log line in the class of its source (docs/spec/notifications.md#notices):
// an error at the level error as `<where>: <text>`, and another kind at the level info as `notice <kind>: <where>: <title>`.
func TestANoticeWritesOneLogLineWhenItAppearsOrMerges(t *testing.T) {
	var errors, infos []string
	store := NewShownErrors(func(line string) { errors = append(errors, line) })
	store.SetInform(func(line string) { infos = append(infos, line) })
	store.Notify(noticeFields{Kind: "error", Title: "gate probe", Text: "a notice that the check declares"}, NoticeSource{Kind: "plugin", Plugin: "layoutprobe"})
	store.Notify(noticeFields{Kind: "warning", Title: "disk low", Text: "2 GB left"}, NoticeSource{Kind: "card", Card: "c1"})
	store.Notify(noticeFields{Kind: "warning", Title: "disk low", Text: "1 GB left"}, NoticeSource{Kind: "card", Card: "c1"})
	store.NotifyFrom("files", noticeFields{Kind: "warning", Title: "files", Text: "no plugin"}, NoticeSource{Kind: "sidebar", Sidebar: "left"})
	if want := []string{"plugin layoutprobe: a notice that the check declares"}; !slices.Equal(errors, want) {
		t.Fatalf("the error lines are %q, want %q", errors, want)
	}
	want := []string{"notice warning: card c1: disk low", "notice warning: card c1: disk low ×2", "notice warning: sidebar left: files"}
	if !slices.Equal(infos, want) {
		t.Fatalf("the info lines are %q, want %q", infos, want)
	}
}
