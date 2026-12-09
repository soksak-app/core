package workbench

import (
	"slices"
	"testing"

	"github.com/egoist/mygo/ui"
)

// A refused plugin of a sidebar section is an error of the one error path: its text is written to the application log under the place
// `sidebar <sidebar> plugin <id>`, and no warning notice stands for it (docs/spec/plugins.md#missing-plugins).
func TestARefusedPluginOfASidebarIsAnErrorOfItsSidebarPlace(t *testing.T) {
	var logged []string
	m := &missingNotices{
		store:  NewShownErrors(func(line string) { logged = append(logged, line) }),
		shown:  map[string]map[string]string{},
		errors: map[string]map[string]bool{},
	}
	m.reconcile("win", "", []MissingLine{{Plugin: "refd", Count: 1, Title: "refd(refd)", Text: "플러그인을 불러오지 못해 섹션 1개를 못 보여 준다.", Error: true}})
	want := "sidebar win plugin refd: 플러그인을 불러오지 못해 섹션 1개를 못 보여 준다."
	if !slices.Contains(logged, want) {
		t.Fatalf("the application log holds %q, want %q", logged, want)
	}
}

// The warning of a missing plugin of a card sidebar is a sidebar notice: its status line shows it, and it is a toast while its card does not
// have the focus (docs/spec/plugins.md#missing-plugins, docs/spec/notifications.md#sidebar-notice).
func TestTheMissingPluginOfACardSidebarShowsOnItsStatusLineAndAsAToast(t *testing.T) {
	m := &missingNotices{store: NewShownErrors(func(string) {}), shown: map[string]map[string]string{}, errors: map[string]map[string]bool{}}
	m.store.SetFocusSource(func() string { return "card-f" })
	m.reconcile("card-b:right", "card-b", []MissingLine{{Plugin: "gone", Count: 1, Title: "gone", Text: "플러그인이 없어 섹션 1개를 못 보여 준다."}})
	if notice := m.store.sidebarNotice("card-b:right"); notice == nil || notice.title != "gone" {
		t.Fatalf("the status line of the card sidebar shows %+v, want the warning of gone", notice)
	}
	if toasts := m.store.ToastStatuses(); len(toasts) != 1 || toasts[0].Title != "gone" {
		t.Fatalf("the toasts are %+v, want the warning of gone while card-b does not have the focus", toasts)
	}
}

// The notice line of a sidebar takes the role of the page's noticeLine: alert for an error notice and status for every other kind, inside
// the sidebar status row, which is a status (docs/spec/notifications.md#sidebar-notice, F1987-15.12).
func TestTheSidebarNoticeLineIsAnAlertForAnErrorAndAStatusOtherwise(t *testing.T) {
	for kind, want := range map[string]ui.Role{"error": ui.RoleAlert, "warning": ui.RoleStatus, "info": ui.RoleStatus, "success": ui.RoleStatus, "progress": ui.RoleStatus} {
		if got := noticeLineRole(kind); got != want {
			t.Errorf("the notice line of a %s notice has the role %v, want %v", kind, got, want)
		}
	}
}
