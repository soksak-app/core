package workbench_test

import (
	"encoding/json"
	"slices"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// A watch can deliver a value after the window ended the follow of its status, as the end of the watch and a value that the surface
// already sent cross. The window drops such a late value: it changes no activity and no program state, shows no error and is
// recorded by the port late (docs/spec/activity.md#activity-of-a-tab, docs/spec/program-state.md#following).
func TestAValueAfterTheEndOfItsFollowIsLate(t *testing.T) {
	// The receiver of each watch by status and tab, which stays callable after its end, as a value in flight does.
	receivers := map[string]func(value any){}
	projects := activityWindow("tab-a", "tab-b")
	declared := []string{"textprobe.screen"}
	var shown [][2]string
	var late [][2]string
	follow := workbench.NewActivityFollow(func(name, surface string, fn func(value any)) (func(), func()) {
		receivers[name+" "+surface] = fn
		return func() {}, func() {}
	},
		func(plugin string) []string {
			if plugin != "textprobe" {
				return nil
			}
			return declared
		},
		func(plugin string) string {
			if plugin != "textprobe" {
				return ""
			}
			return "textprobe.program"
		},
		func() ([]workbench.ActivityProject, error) { return projects, nil }, func() {},
		func(tab, text string) { shown = append(shown, [2]string{"activity " + tab, text}) },
		func(tab, text string) { shown = append(shown, [2]string{"program " + tab, text}) },
		func(err error) { t.Error(err) }, func(id string, spaces map[string]workbench.ActivitySpaceState) {},
		func(tab, status string) { late = append(late, [2]string{tab, status}) })
	follow.Sync()
	leftState := receivers["textprobe.screen tab-a"]
	leftProgram := receivers["textprobe.program tab-a"]
	receivers["textprobe.screen tab-b"](json.RawMessage(`"running"`))
	// tab-a leaves the layouts, and its two watches deliver a value each after their follow ended.
	projects = activityWindow("tab-b")
	follow.Sync()
	leftState(json.RawMessage(`"busy"`))
	leftProgram(json.RawMessage(`{"state":"working","pid":7,"app":null}`))
	// The plugin of tab-b no longer declares its activity status, and the released watch delivers a value after its end.
	replaced := receivers["textprobe.screen tab-b"]
	declared = nil
	follow.Sync()
	replaced(json.RawMessage(`"attention"`))
	if want := [][2]string{{"tab-a", "textprobe.screen"}, {"tab-a", "textprobe.program"}, {"tab-b", "textprobe.screen"}}; !slices.Equal(late, want) {
		t.Fatalf("the late values are %q, not %q", late, want)
	}
	if len(shown) != 0 {
		t.Fatalf("a late value showed the errors %q", shown)
	}
	if tabs := follow.State().Tabs; len(tabs) != 0 {
		t.Fatalf("a late value gave the activities %v", tabs)
	}
	if programs := follow.Programs(); len(programs) != 0 {
		t.Fatalf("a late value gave the program states %v", programs)
	}
}
