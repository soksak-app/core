package workbench_test

import (
	"encoding/json"
	"maps"
	"slices"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The note of a tab (docs/spec/activity.md#note): the window follows each status that declares note on the surface of each tab as it
// follows the statuses that declare activity, gives the note of each tab and shows the error of a refused note value.

func TestTheNoteOfATabFollowsTheWatchOfItsSurface(t *testing.T) {
	f := newSurfaceRequests(t)
	f.reply = func(map[string]any) (any, error) { return nil, nil }
	// A surface registers only the statuses that its plugin declares, so the tab is a tab of noteprobe, which declares the two notes.
	f.plugins["tab-a"] = "noteprobe"
	if err := f.registry.Declare("noteprobe", workbench.Exposes{Status: []json.RawMessage{
		json.RawMessage(`{"name": "noteprobe.step", "note": true}`), json.RawMessage(`{"name": "noteprobe.role", "note": true}`)}}); err != nil {
		t.Fatal(err)
	}
	f.register("tab-a", "status", "noteprobe.step")
	f.register("tab-a", "status", "noteprobe.role")
	projects := noteWindow("tab-a")
	changes := 0
	var shown [][2]string
	follow := workbench.NewActivityFollow(func(name, surface string, fn func(value any)) (func(), func()) {
		return f.registry.ObserveSurface(name, surface, fn)
	},
		func(plugin string) []string { return nil }, func(plugin string) string { return "" },
		func() ([]workbench.ActivityProject, error) { return projects, nil }, func() { changes++ },
		func(tab, text string) { t.Errorf("no status declares activity, but %s showed %q", tab, text) }, func(tab, text string) {},
		func(err error) { t.Error(err) }, func(id string, spaces map[string]workbench.ActivitySpaceState) {},
		func(tab, status string) { t.Errorf("a value of %s on %s arrived after its follow ended", status, tab) })
	follow.UseNotes(func(plugin string) []string {
		if plugin != "noteprobe" {
			return nil
		}
		return []string{"noteprobe.step", "noteprobe.role"}
	}, func(tab, text string) { shown = append(shown, [2]string{tab, text}) })
	follow.Sync()
	notes := func() string {
		t.Helper()
		text, err := json.Marshal(follow.Notes())
		if err != nil {
			t.Fatal(err)
		}
		return string(text)
	}
	if got := notes(); got != `{}` {
		t.Fatalf("the notes before a value are %s", got)
	}
	f.deliver("tab-a", "noteprobe.role", `"리더"`, 1)
	if got := notes(); got != `{"tab-a":"리더"}` {
		t.Fatalf("a later status gives no note while the first has no value: %s", got)
	}
	f.deliver("tab-a", "noteprobe.step", `"2/4"`, 1)
	if got := notes(); got != `{"tab-a":"2/4"}` {
		t.Fatalf("the first status in the order of the declaration does not give the note: %s", got)
	}
	if changes != 2 {
		t.Fatalf("the changes of the notes were announced %d times, not 2", changes)
	}
	f.deliver("tab-a", "noteprobe.step", `3`, 2)
	want := "noteprobe exposes noteprobe.step on tab tab-a: note value 3 is not a text of 1 to 16 characters"
	if got := notes(); got != `{}` || !slices.Equal(shown, [][2]string{{"tab-a", want}}) {
		t.Fatalf("a refused value gives the notes %s and the errors %q", got, shown)
	}
	f.deliver("tab-a", "noteprobe.step", `null`, 3)
	if got := notes(); got != `{"tab-a":"리더"}` || !slices.Equal(shown, [][2]string{{"tab-a", want}, {"tab-a", ""}}) {
		t.Fatalf("null gives the notes %s and the errors %q", got, shown)
	}
	// tab-a leaves the layouts, so its follow ends and its note is gone.
	projects = noteWindow()
	follow.Sync()
	if got := slices.Collect(maps.Keys(follow.Notes())); len(got) != 0 {
		t.Fatalf("a tab that left keeps the note of %v", got)
	}
}

// noteWindow is the stored form of a window of one project whose one space holds the tabs of noteprobe in one card.
func noteWindow(tabs ...string) []workbench.ActivityProject {
	held := make([]map[string]string, 0, len(tabs))
	for _, tab := range tabs {
		held = append(held, map[string]string{"id": tab, "plugin": "noteprobe"})
	}
	layout, err := json.Marshal(map[string]any{"state": map[string]any{"root": map[string]any{"card": "card-1", "data": map[string]any{"tabs": held}}}})
	if err != nil {
		panic(err)
	}
	return []workbench.ActivityProject{{ID: "p1", Spaces: []workbench.ActivitySpace{{ID: "s1", Layout: layout}}}}
}
