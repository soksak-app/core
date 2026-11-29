package workbench

import (
	"encoding/json"
	"testing"
)

// settingsPageShell builds a shell of the declared settings pages whose page with the id the change edits, with the settings tab on that
// page, and returns the shell.
func settingsPageShell(t *testing.T, id string, change func(page map[string]any)) *Shell {
	t.Helper()
	store, err := NewSettingsStore(nil, nil)
	if err != nil {
		t.Fatalf("the settings store is refused: %v", err)
	}
	found := false
	for i, raw := range store.Catalog.SettingsPages {
		var page map[string]any
		if err := json.Unmarshal(raw, &page); err != nil {
			t.Fatal(err)
		}
		if page["id"] != id {
			continue
		}
		found = true
		change(page)
		edited, err := json.Marshal(page)
		if err != nil {
			t.Fatal(err)
		}
		store.Catalog.SettingsPages[i] = edited
	}
	if !found {
		t.Fatalf("the declaration has no settings page %s", id)
	}
	s := &Shell{settings: store, settingsTab: newSettingsTab()}
	s.settingsTab.page = id
	return s
}

// The head of a core page takes its title from the declared title, not from the menu name, as the web head does
// (docs/spec/settings.md#page-head).
func TestTheHeadOfACorePageShowsItsDeclaredTitle(t *testing.T) {
	s := settingsPageShell(t, "look", func(page map[string]any) { page["title"] = "선언 제목 시험" })
	if got, want := s.settingsPageTitle(), "선언 제목 시험"; got != want {
		t.Fatalf("the head of the page look shows the title %q; want the declared title %q", got, want)
	}
}

// The head of Browse takes its title from the declared title (docs/spec/settings.md#page-head).
func TestTheHeadOfBrowseShowsItsDeclaredTitle(t *testing.T) {
	s := settingsPageShell(t, "browse", func(page map[string]any) { page["title"] = "선언 제목 시험" })
	if got, want := s.settingsPageTitle(), "선언 제목 시험"; got != want {
		t.Fatalf("the head of Browse shows the title %q; want the declared title %q", got, want)
	}
}

// The description of a core page replaces the count placeholder <N> of its declared description with the catalog count
// (docs/spec/settings.md#page-head).
func TestTheHeadOfBrowseReplacesTheCountOfItsDeclaredDescription(t *testing.T) {
	_, s := browseShell(t, 3, func(page map[string]any) { page["description"] = "목록 <N>개 시험." })
	if got, want := s.settingsPageDescription(), "목록 3개 시험."; got != want {
		t.Fatalf("the head of Browse shows the description %q; want %q", got, want)
	}
}
