package workbench

import "testing"

// While the permission is denied, the tooltip of a tab whose system notice the window keeps ends with the denied line, and so does the
// tooltip of the tab list button of a card that holds such a tab; a tab without a kept notice and any tab while the permission is not
// denied show the name alone (docs/spec/plugins.md#tab-reports).
func TestADeniedPermissionEndsTheTooltipsOfATabWithAKeptNotice(t *testing.T) {
	s := &Shell{notices: newSystemNotices()}
	s.notices.kept["tab-a"] = "done"
	tips := func() [4]string {
		return [4]string{s.tabTip("tab-a", "build"), s.tabTip("tab-b", "shell"), s.tabListTip([]string{"tab-b", "tab-a"}, "탭 목록"),
			s.tabListTip([]string{"tab-b"}, "탭 목록")}
	}
	s.notices.authorization = "denied"
	if got, want := tips(), [4]string{"build\n" + deniedLine, "shell", "탭 목록\n" + deniedLine, "탭 목록"}; got != want {
		t.Fatalf("the tooltips while denied are %q, want %q", got, want)
	}
	if deniedLine != "System notifications are turned off for this application." {
		t.Fatalf("the denied line is %q", deniedLine)
	}
	s.notices.authorization = "authorized"
	if got, want := tips(), [4]string{"build", "shell", "탭 목록", "탭 목록"}; got != want {
		t.Fatalf("the tooltips while authorized are %q, want %q", got, want)
	}
}
