package workbench_test

import (
	"encoding/json"
	"fmt"
	"slices"
	"strings"
	"testing"
)

// The status bar at the bottom of the main window shows the project name, Card n, the theme and the mode with ·, and the key hint ⌘, Settings
// in the key text of the platform, while the work screen or the settings tab is in front; the project home has none
// (docs/spec/external-sidebars.md#status-bar).
func TestTheStatusBarShowsTheProjectCardsThemeAndKeyHintOnTheWorkScreen(t *testing.T) {
	hint := platformKey("⌘,", "Ctrl+,") + " 설정"
	home := newShell(t, acme())
	// The home hint ↑↓ Move, Enter Open, ⌘⌫ Remove from list, ⌘, Settings contains the key hint, so the bar is told by its exact text.
	if slices.Contains(home.tester.Texts(), hint) {
		t.Fatal("the project home shows the status bar")
	}
	f := projectWithPlugins(t)
	f.settle()
	if !slices.Contains(f.tester.Texts(), hint) || !f.tester.HasText("카드 2") {
		t.Fatalf("the work screen shows no status bar with the key hint and the card count: %q", f.tester.Texts())
	}
	theme := ""
	for _, text := range f.tester.Texts() {
		if strings.Contains(text, " · ") {
			theme = text
		}
	}
	if theme == "" {
		t.Fatalf("the status bar shows no theme and mode separated by ·: %q", f.tester.Texts())
	}
	f.click("core.chrome.settings", "")
	f.settle()
	if !slices.Contains(f.tester.Texts(), hint) {
		t.Fatal("the status bar is hidden while the settings tab is in front")
	}
}

// The status bar names its three values as elements, so the element tree carries the project name, the card count and the theme
// with its mode (docs/spec/external-sidebars.md#status-bar).
func TestTheStatusBarNamesItsProjectCardsAndThemeElements(t *testing.T) {
	f := projectWithPlugins(t)
	f.settle()
	project, ok := exposedNode(f.tester.ElementTree(), "core.statusbar.project", "")
	if !ok || project.Text == "" {
		t.Fatal("the status bar has no element core.statusbar.project with the project name")
	}
	cards, ok := exposedNode(f.tester.ElementTree(), "core.statusbar.cards", "")
	if !ok || cards.Text != "카드 2" {
		t.Fatalf("the element core.statusbar.cards is %q, want the card count 카드 2", cards.Text)
	}
	theme, ok := exposedNode(f.tester.ElementTree(), "core.statusbar.theme", "")
	if !ok || !strings.Contains(theme.Text, " · ") {
		t.Fatalf("the element core.statusbar.theme is %q, want the theme and mode with ·", theme.Text)
	}
}

// The status bar of the work screen is the element core.statusbar and the status line of the project home the element
// core.home.status, and each holds its named items (docs/spec/external-sidebars.md#status-bar).
func TestTheStatusBarsAreTheirDeclaredElements(t *testing.T) {
	f := projectWithPlugins(t)
	f.settle()
	for _, screen := range []struct{ bar, item string }{{"core.statusbar", "core.statusbar.project"}, {"core.home.status", "core.home.status.projects"}} {
		if screen.bar == "core.home.status" {
			f.run("core.projects.browse", nil)
		}
		bar, ok := exposedNode(f.tester.ElementTree(), screen.bar, "")
		if !ok {
			t.Fatalf("the element tree has no element %s", screen.bar)
		}
		if _, ok := findExposed(bar.Children, screen.item, ""); !ok {
			t.Errorf("the element %s does not hold the element %s", screen.bar, screen.item)
		}
	}
}

// The work screen status bar starts with the entry Home, element core.statusbar.home, which runs core.home.show and shows the project home
// in the window (docs/spec/external-sidebars.md#status-bar).
func TestTheStatusBarHasTheHomeEntryOnTheWorkScreen(t *testing.T) {
	f := projectWithPlugins(t)
	f.settle()
	if !f.has("core.statusbar.home", "") {
		t.Fatalf("the status bar has no entry 홈: %q", f.tester.Texts())
	}
	f.click("core.statusbar.home", "")
	f.settle()
	if !f.has("core.home.search", "") {
		t.Fatal("the entry 홈 does not show the project home")
	}
}

// The card count of the status bar is the number of cards of the grid without the four side names, which are not cards
// (docs/spec/external-sidebars.md#status-bar): a window sidebar on the left leaves the count of the cards of the work unchanged.
func TestTheStatusBarCardCountLeavesOutTheSideNames(t *testing.T) {
	f := layoutShell(t, treeSpace("spc-aaaaaa", cutNode("x", kidNode(0.2, map[string]any{"card": "left", "fixed": true}), kidNode(0.8, cardNode("main", tab("t1", "notes"))))))
	f.settle()
	value, err := f.shell.Registry().Read("core.grid")
	if err != nil {
		t.Fatal(err)
	}
	encoded, err := json.Marshal(value)
	if err != nil {
		t.Fatal(err)
	}
	var grid struct{ Cards []struct{ ID string } }
	if err := json.Unmarshal(encoded, &grid); err != nil {
		t.Fatal(err)
	}
	cards, sides := 0, 0
	for _, card := range grid.Cards {
		if slices.Contains([]string{"left", "right", "top", "bottom"}, card.ID) {
			sides++
			continue
		}
		cards++
	}
	if sides == 0 {
		t.Fatalf("the grid %s has no side, so the check tells nothing", encoded)
	}
	shown, ok := exposedNode(f.tester.ElementTree(), "core.statusbar.cards", "")
	if want := fmt.Sprintf("카드 %d", cards); !ok || shown.Text != want {
		t.Fatalf("the element core.statusbar.cards is %q, want %q for the grid %s", shown.Text, want, encoded)
	}
}
