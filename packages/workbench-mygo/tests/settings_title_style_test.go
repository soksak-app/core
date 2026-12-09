package workbench_test

import (
	"testing"

	"github.com/egoist/mygo/ui"
)

// The page title of a settings page is the title of .set-head__title in the design: 16 points at weight 650 (set-head-title).
func TestTheSettingsPageTitleHasTheDesignSizeAndWeight(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	title, ok := nodeWithTextAt(f.tester.ElementTree(), "모양")
	if !ok {
		t.Fatal("the head holds no title 모양")
	}
	if title.FontSize != 16 {
		t.Fatalf("the page title is %v points, the design gives 16", title.FontSize)
	}
	if title.FontWeight != 650 {
		t.Fatalf("the page title has weight %d, the design gives 650", title.FontWeight)
	}
}

// The head of a plugin page is the head of every page, .set-head of the design: the plugin name is the title at set-head-title (16)
// and weight 650, its description line is the caption at set-text-sm (12), and the head ends with a rule line of the border width
// above the pane (docs/spec/settings.md#plugin-page).
func TestThePluginPageHeadIsThePageHeadOfTheDesign(t *testing.T) {
	f := declaredInstalledPluginPage(t, `{"component":"Toggle","label":"Wide","key":"wide","default":false}`)
	title, ok := nodeWithTextAt(f.tester.ElementTree(), "Acme")
	if !ok {
		t.Fatal("the plugin head holds no title Acme")
	}
	if title.FontSize != 16 || title.FontWeight != 650 {
		t.Errorf("the plugin title is %v points at weight %d, the design gives 16 at 650", title.FontSize, title.FontWeight)
	}
	about, ok := exposedNode(f.tester.ElementTree(), "core.settings-tab.plugins.about", "0")
	if !ok {
		t.Fatal("the plugin head holds no description line")
	}
	if about.FontSize != 12 {
		t.Errorf("the description line is %v points, the design gives set-text-sm (12)", about.FontSize)
	}
	pane := f.box("core.settings-tab.pane", "")
	palette := f.palette()
	if got := f.pixelOf(pane.X+40, pane.Y-palette.BorderWidth/2); !near(got, opaque(palette.Rule)) {
		t.Errorf("the head ends with %v above the pane, want the rule line %v", got, opaque(palette.Rule))
	}
}

// A declared Text shows its placeholder while it is empty, as the input of set.text in web shows item.placeholder
// (docs/spec/settings.md#controls).
func TestADeclaredTextShowsItsPlaceholderWhileEmpty(t *testing.T) {
	f := declaredInstalledPluginPage(t, `{"component":"Text","label":"Address","key":"home","kind":"address","placeholder":"https://","default":""}`)
	// The placeholder is drawn text of the input, which the element tree does not hold; the field shows drawn pixels other than its
	// background inside its padding while it is empty.
	field := f.box("core.settings-tab.text", "acme.home")
	background := opaque(f.palette().Bg)
	drawn := 0
	for x := field.X + 12; x < field.X+field.W/2; x++ {
		if !near(f.pixelOf(x, field.Y+field.H/2), background) {
			drawn++
		}
	}
	if drawn == 0 {
		t.Fatal("the empty Text draws no placeholder https:// inside its field")
	}
}

// The title of a page head is settingsPageTitle of the spec: the heading core.settings-tab.title whose text is the title, on a core page
// and on a plugin page, where it is the plugin name (docs/spec/settings.md#page-head, F1987-7.23).
func TestTheTitleOfAPageHeadIsTheHeadingCoreSettingsTabTitle(t *testing.T) {
	for _, kase := range []struct {
		name, title string
		tree        func(t *testing.T) []ui.ElementNode
	}{
		{"core page", "모양", func(t *testing.T) []ui.ElementNode { return settingsMetricsPage(t, "look").tester.ElementTree() }},
		{"plugin page", "Acme", func(t *testing.T) []ui.ElementNode {
			return declaredInstalledPluginPage(t, `{"component":"Toggle","label":"Wide","key":"wide","default":false}`).tester.ElementTree()
		}},
	} {
		title, ok := exposedNode(kase.tree(t), "core.settings-tab.title", "")
		if !ok {
			t.Errorf("the head of the %s holds no element core.settings-tab.title", kase.name)
			continue
		}
		if title.Role != ui.RoleHeading || title.Text != kase.title {
			t.Errorf("the title of the %s is %v %q, want the heading %q", kase.name, title.Role, title.Text, kase.title)
		}
		if title.FontSize != 16 || title.FontWeight != 650 {
			t.Errorf("the title of the %s is %v points at weight %d, the spec gives set-head-title 16 at set-head-title-weight 650", kase.name, title.FontSize, title.FontWeight)
		}
	}
}
