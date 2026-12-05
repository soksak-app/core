package host

import (
	"slices"
	"testing"
)

// contract: menu.dock.new-window-title-is-the-table-title
func TestTheDockNewWindowTitleIsTheTableTitle(t *testing.T) {
	for language, want := range map[string]string{"ko": "새 창", "en": "New Window", "ja": "新規ウインドウ"} {
		if title, err := DockNewWindowTitle(language); err != nil || title != want {
			t.Errorf("the Dock new window title of %s is %q, %v, want %q", language, title, err, want)
		}
	}
	if _, err := DockNewWindowTitle("fr"); err == nil || err.Error() != `menu language "fr" is not in the menu table` {
		t.Errorf("a language outside the table answered %v", err)
	}
}

// contract: menu.application.japanese-titles
func TestApplicationMenuJapaneseTitles(t *testing.T) {
	menus, err := ApplicationMenuFor("ja")
	if err != nil {
		t.Fatalf("the application menu of ja is not built: %v", err)
	}
	var titles []string
	for _, menu := range menus[1:] {
		titles = append(titles, menu.Title)
	}
	if want := []string{"ファイル", "編集", "表示", "ウインドウ", "ヘルプ"}; !slices.Equal(titles, want) {
		t.Fatalf("top-level menus = %v, want %v", titles, want)
	}
	var view []string
	for _, menu := range menus {
		if menu.Title != "表示" {
			continue
		}
		for _, item := range menu.Items[:3] {
			view = append(view, item.Title)
		}
	}
	if want := []string{"文字を大きく", "文字を小さく", "文字の標準サイズ"}; !slices.Equal(view, want) {
		t.Fatalf("View menu text items = %v, want %v", view, want)
	}
}
