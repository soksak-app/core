package workbench_test

import (
	"context"
	"encoding/json"
	"errors"
	"slices"
	"strings"
	"sync/atomic"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// holdsView tells whether the request of a placement holds a view surface.
func holdsView(request map[string]any) bool {
	surfaces, _ := request["surfaces"].([]any) // silent: a request without surfaces holds no view.
	for _, item := range surfaces {
		surface, _ := item.(map[string]any)                       // silent: an entry of another form is no view.
		composition, _ := surface["composition"].(map[string]any) // silent: a surface without a composition is no view.
		if composition["kind"] == "view" {
			return true
		}
	}
	return false
}

// A refused setTheme refuses the placement of the views of the request that waits for it, with the error setTheme: <error of the host>,
// and is not held as sent: the next placement sends it again before its views (docs/spec/native-surfaces.md#view-surfaces).
func TestARefusedThemeRefusesTheViewPlacementAndTheNextPlacementSendsItAgain(t *testing.T) {
	var refuse atomic.Bool
	var themes atomic.Int32
	refuse.Store(true)
	stored := &surfaceHost{}
	// The refused theme is an error of the workbench, and it refuses the placement that waits for it, so the shell records both
	// (docs/spec/native-surfaces.md#view-surfaces).
	stored.records = []shownRecord{{"workbench", "setTheme: theme setter refused"}, {"workbench", "surface presentation failed: setTheme: theme setter refused"}}
	stored.extra = map[string]workbench.HostCall{
		"setTheme": func(_ context.Context, argument json.RawMessage) (any, error) {
			themes.Add(1)
			stored.called("setTheme")
			if refuse.Load() {
				return nil, errors.New("theme setter refused")
			}
			stored.theme = string(argument)
			return nil, nil
		},
	}
	f := surfaceShellOn(t, installedDocument, stored)
	for _, request := range stored.requests {
		if holdsView(request) {
			t.Fatalf("a view was placed after the host refused the theme: %v", request["surfaces"])
		}
	}
	// An error is titled before its reason (F1785): the toast is titled setTheme and the center entry holds the reason as its text.
	reported := slices.ContainsFunc(f.toasts(), func(toast workbench.ToastStatus) bool {
		return toast.Title == "setTheme" || strings.HasPrefix(toast.Title, "setTheme ×")
	})
	var center struct {
		Entries []struct{ Title, Text string } `json:"entries"`
	}
	if err := json.Unmarshal([]byte(f.status("core.notices")), &center); err != nil {
		t.Fatal(err)
	}
	reported = reported && slices.ContainsFunc(center.Entries, func(entry struct{ Title, Text string }) bool {
		return (entry.Title == "setTheme" || strings.HasPrefix(entry.Title, "setTheme ×")) && entry.Text == "theme setter refused"
	})
	if !reported {
		t.Fatalf("the window reports no refused theme: toasts %+v, center %s", f.toasts(), f.status("core.notices"))
	}
	refuse.Store(false)
	sent := themes.Load()
	before := stored.callCount()
	f.tester.SetSize(1100, 800)
	f.tester.Frame()
	f.pending.drain(t)
	f.settle()
	calls := stored.callsSince(before)
	theme, sync := slices.Index(calls, "setTheme"), slices.Index(calls, "syncSurfaces")
	if themes.Load() == sent || theme < 0 || sync < 0 || theme > sync {
		t.Fatalf("the next placement did not send the refused theme before its views: %q", calls)
	}
	if len(stored.requests) == 0 || !holdsView(stored.requests[len(stored.requests)-1]) {
		t.Fatal("the next placement placed no view")
	}
}
