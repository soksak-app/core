package workbench_test

import (
	"image"
	"image/color"
	"math"
	"slices"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// A Search with a shortcut draws the key of the shortcuts.json entry whose command is its name in the key text of the platform, set-kbd-h
// high at the end of the box of the search, its border and u-3 inside the edge, as the design draws ⌘F set-kbd-x from the edge of the
// field (controlsSearchBox, F1987-7.87); a Search without a shortcut draws no hint (docs/spec/settings.md#controls).
func TestADeclaredSearchDrawsTheKeyOfItsShortcut(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Search","label":"찾기","command":"core.settings-tab.find","shortcut":"core.home.search.focus"},`+
		`{"component":"Search","label":"고르기","command":"core.settings.open"}`)
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	height, _ := declared.Metric("set-kbd-h")
	pad, _ := declared.Metric("u-3")
	end := pad + float64(f.palette().BorderWidth)
	field := f.box("core.settings-tab.search-box", "core.settings-tab.find")
	key := platformKey("⌘O", "Ctrl+O")
	hint, ok := nodeLabeled(f.tester.ElementTree(), key)
	if !ok {
		t.Fatalf("the Search with the shortcut core.home.search.focus draws no %s: %q", key, f.tester.Texts())
	}
	if math.Abs(float64(hint.Bounds.H)-height) > 0.01 {
		t.Errorf("the hint is %v high, want set-kbd-h %v", hint.Bounds.H, height)
	}
	if got := field.X + field.W - hint.Bounds.X - hint.Bounds.W; math.Abs(float64(got)-end) > 0.01 {
		t.Errorf("the hint ends %v before the end of the box, want its border and u-3 %v", got, end)
	}
	if hint.Bounds.Y < field.Y || hint.Bounds.Y+hint.Bounds.H > field.Y+field.H {
		t.Errorf("the hint %+v stands outside the field %+v", hint.Bounds, field)
	}
	// The menu search field draws the key of core.settings-tab.find.focus too, so the page holds two key texts: that one and the Search
	// with the shortcut.
	if count := strings.Count(strings.Join(f.tester.Texts(), "\n"), platformKey("⌘", "Ctrl+")); count != 2 {
		t.Errorf("the page draws %d key texts; want the menu search key and the Search with a shortcut", count)
	}
}

// A shortcut name that no shortcuts.json entry has, or that more than one key has, refuses the page with an error that names it.
func TestAShortcutNameWithoutOneKeyRefusesThePage(t *testing.T) {
	for name, want := range map[string]string{
		"core.probe.none":     "the shortcut core.probe.none has no key in shortcuts.json",
		"core.sidebar.toggle": "the shortcut core.sidebar.toggle has 4 keys in shortcuts.json",
	} {
		stored := acme()
		stored.installed = strings.Replace(acmeDocument, `"items":[`, `"items":[{"component":"Search","label":"찾기","command":"core.settings-tab.find","shortcut":"`+name+`"},`, 1)
		f := startedShell(t, stored)
		f.runQuiet("core.settings.open", nil)
		f.runQuiet("core.settings-tab.plugin", map[string]any{"plugin": "acme"})
		f.pending.drain(f.t)
		f.tester.Frame()
		if shown := f.shownErrors(); !slices.ContainsFunc(shown, func(text string) bool { return strings.Contains(text, want) }) {
			t.Errorf("the shortcut %s showed no error %q: %q", name, want, shown)
		}
	}
}

// Every search field of the settings tab is the Search of the design (.c-search): an input with the search icon of the design and
// no clear control, so a search with typed text keeps its shortcut hint free, and the text ends at the end of its field, which the box
// lays before the hint (controlsSearchBox, F1987-7.87, docs/spec/settings.md#controls).
func TestASearchWithTextHasNoClearControlUnderItsHint(t *testing.T) {
	f := declaredPluginPage(t, `{"component":"Search","label":"찾기","command":"core.settings-tab.search","shortcut":"core.home.search.focus"}`)
	asked := map[string]bool{}
	f.tester.SetSystemSymbols(func(name string, pointSize, scale float64) (image.Image, bool) {
		asked[name] = true
		return squareSymbols(name, pointSize, scale)
	})
	f.click("core.settings-tab.item-search", "core.settings-tab.search")
	f.tester.Type(strings.Repeat("W", 60))
	f.settle()
	if _, ok := nodeLabeled(f.tester.ElementTree(), "cancel"); ok {
		t.Error("the search with typed text draws a clear control")
	}
	if len(asked) > 0 {
		t.Errorf("the search draws the symbols %v of the system in place of the search icon of the design", asked)
	}
	field := f.box("core.settings-tab.item-search", "core.settings-tab.search")
	box := f.box("core.settings-tab.search-box", "core.settings-tab.search")
	hint, ok := nodeLabeled(f.tester.ElementTree(), platformKey("⌘O", "Ctrl+O"))
	if !ok {
		t.Fatalf("the search draws no hint: %q", f.tester.Texts())
	}
	// The column between the end of the text room and the hint holds no ink of the text.
	img := f.tester.Image()
	scale := float32(img.Bounds().Dx()) / f.tester.ElementTree()[0].Bounds.W
	at := func(x, y float32) color.RGBA { return img.RGBAAt(int(x*scale), int(y*scale)) }
	room := field.X + field.W
	background := at(room+1, box.Y+3)
	for x := room + 1; x < hint.Bounds.X-1; x += 0.5 {
		for y := box.Y + 3; y < box.Y+box.H-3; y += 0.5 {
			if got := at(x, y); got != background {
				t.Fatalf("the typed text reaches %v, past the room of the text that ends at %v before the hint at %v", x, room, hint.Bounds.X)
			}
		}
	}
	for _, name := range []string{"core.settings-tab.search", "core.settings-tab.browse-search"} {
		page := map[string]string{"core.settings-tab.search": "installed", "core.settings-tab.browse-search": "browse"}[name]
		f.run("core.settings-tab.nav", map[string]string{"page": page})
		f.settle()
		if _, ok := exposedNode(f.tester.ElementTree(), name, ""); !ok {
			t.Errorf("the page %s has no search %s", page, name)
		}
	}
	if len(asked) > 0 {
		t.Errorf("the searches of 설치됨 and 찾아보기 draw the symbols %v of the system in place of the search icon of the design", asked)
	}
}

// The search field of the menu is the Search of the design, as every search field of the settings tab: the .set-input field on the
// background with the edge border and the search icon of the design, with no clear control (docs/spec/settings.md#menu).
func TestTheMenuSearchIsTheSearchOfTheDesign(t *testing.T) {
	f := opened(t)
	asked := map[string]bool{}
	f.tester.SetSystemSymbols(func(name string, pointSize, scale float64) (image.Image, bool) {
		asked[name] = true
		return squareSymbols(name, pointSize, scale)
	})
	f.run("core.settings-tab.find", map[string]string{"query": "term"})
	f.settle()
	node, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.search-box", "core.settings-tab.find")
	if !ok {
		t.Fatalf("no menu search in %q", f.tester.Texts())
	}
	box, palette := node.Bounds, f.palette()
	opaque := func(c ui.Color) color.RGBA { return color.RGBA{c.R, c.G, c.B, 255} }
	if got, want := f.pixelOf(box.X+box.W/2, box.Y+palette.BorderWidth/2), opaque(palette.Edge); got != want {
		t.Errorf("the top border of the menu search is %v, not the edge %v", got, want)
	}
	if got, want := f.pixelOf(box.X+box.W-3, box.Y+box.H/2), opaque(palette.Bg); got != want {
		t.Errorf("the end of the menu search is %v, not the background %v", got, want)
	}
	if _, ok := nodeLabeled(f.tester.ElementTree(), "cancel"); ok {
		t.Error("the menu search with a query draws a clear control")
	}
	if len(asked) > 0 {
		t.Errorf("the menu search draws the symbols %v of the system", asked)
	}
}

// The search field of the settings menu draws the key of core.settings-tab.find.focus as its hint in the key text of the platform, ⌘F on
// macOS, at its end as the design draws it (docs/spec/settings.md#menu).
func TestTheSettingsFindFieldDrawsTheKeyOfFindFocus(t *testing.T) {
	f := opened(t)
	key := platformKey("⌘F", "Ctrl+F")
	if _, ok := nodeLabeled(f.tester.ElementTree(), key); !ok {
		t.Fatalf("the settings find field draws no %s: %q", key, f.tester.Texts())
	}
}

// The key text of a shortcut entry, as the web settings tab answers it: the key text of the platform of its key, and no text for an entry
// whose key is empty, so its Search draws no hint (docs/spec/settings.md#controls).
func TestTheKeyTextOfAShortcutIsNoTextForAnEmptyKey(t *testing.T) {
	for _, entry := range []struct{ key, want string }{
		{"cmd+f", platformKey("⌘F", "Ctrl+F")}, {"shift+cmd+j", platformKey("⇧⌘J", "Ctrl+Shift+J")}, {"opt+cmd+b", platformKey("⌥⌘B", "Ctrl+Alt+B")}, {"", ""},
	} {
		table := []workbench.Shortcut{{Key: entry.key, Owner: "workbench", Command: "core.settings-tab.find.focus", When: "The settings tab is shown"}}
		got, err := workbench.ShortcutText(table, "core.settings-tab.find.focus")
		if err != nil || got != entry.want {
			t.Errorf("the key %q answers %q and %v, want %q and no error", entry.key, got, err, entry.want)
		}
		table[0].Params = map[string]any{"side": "left"}
		got, err = workbench.ShortcutTextOf(table, "core.settings-tab.find.focus", "side", "left")
		if err != nil || got != entry.want {
			t.Errorf("the key %q with side left answers %q and %v, want %q and no error", entry.key, got, err, entry.want)
		}
	}
}
