package host

import (
	"encoding/json"
	"fmt"
	"reflect"
	"strings"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// frontRecord records the calls that show a window, in place of the native window.
type frontRecord struct{ calls []string }

func (r *frontRecord) Show() { r.calls = append(r.calls, "show") }

func (r *frontRecord) Focus() { r.calls = append(r.calls, "focus") }

func (r *frontRecord) IsFocused() bool { return false }

// contract: project.open.other-owner-is-shown-without-activation
func TestProjectOpenShowsTheOtherOwnerWithoutActivation(t *testing.T) {
	previous := projectFrontActive
	projectFrontActive = func() (bool, error) { return false, nil }
	t.Cleanup(func() { projectFrontActive = previous })
	host, _, ctx := projectOpenFixture(t)
	fronts := &frontRecord{}
	var events []string
	other := &Surfaces{projects: map[string]string{}, fronts: fronts, titles: &titleRecord{}, host: host}
	other.events = func(name string, data any) { events = append(events, fmt.Sprintf("%s %v", name, data)) }
	host.owners["prj-two"] = other
	request, err := json.Marshal(ProjectOpen{ID: "prj-two", Root: t.TempDir()})
	if err != nil {
		t.Fatalf("marshal project open: %v", err)
	}
	opened, err := host.ProjectOpen(ctx, request)
	if err != nil {
		t.Fatalf("open project: %v", err)
	}
	if opened.Local {
		t.Fatal("a project owned by another window was reported as local")
	}
	if strings.Join(events, ",") != "project-activate prj-two" {
		t.Fatalf("the owner window received %q, want one project-activate for prj-two", events)
	}
	if strings.Join(fronts.calls, ",") != "show" {
		t.Fatalf("the owner window received %q, want show without the focus that activates the application", fronts.calls)
	}
}

// A framework that shows a new window after its first screen shows it after a later request put another window in front, and the
// show orders the new window above every window of the application. The host puts the fronted window in front again after that
// show, so the latest request keeps the front.
// contract: project.open.later-front-stays-above-a-late-first-show
func TestALateFirstShowLeavesTheWindowThatTheHostFrontedAfterItInFront(t *testing.T) {
	previous, previousShow := projectFrontActive, showNativeWindow
	projectFrontActive = func() (bool, error) { return false, nil }
	var shown []platform.Window
	showNativeWindow = func(window platform.Window) { shown = append(shown, window) }
	t.Cleanup(func() {
		projectFrontActive, showNativeWindow = previous, previousShow
		order = windowOrder{opened: map[platform.Window]openedWindow{}}
	})
	host, current, ctx := projectOpenFixture(t)
	fronts := &frontRecord{}
	main := &Surfaces{projects: map[string]string{}, fronts: fronts, titles: &titleRecord{}, host: host}
	main.events = func(string, any) {}
	host.owners["prj-main"] = main
	// The new window opened and has not shown; then the request of its page puts the main window in front.
	const late = platform.Window(7)
	order.open(current, late)
	request, err := json.Marshal(ProjectOpen{ID: "prj-main", Root: t.TempDir()})
	if err != nil {
		t.Fatalf("marshal project open: %v", err)
	}
	if _, err := host.ProjectOpen(ctx, request); err != nil {
		t.Fatalf("open project: %v", err)
	}
	ShowWindow(late)
	if !reflect.DeepEqual(shown, []platform.Window{late}) || strings.Join(fronts.calls, ",") != "show,show" {
		t.Fatalf("the late show showed %v and the fronted window received %q, want the new window shown and the fronted window shown "+
			"again after it", shown, fronts.calls)
	}
	// A second show of the same window and a show of a window that opened after the front order nothing again.
	order.open(current, platform.Window(8))
	ShowWindow(late)
	ShowWindow(platform.Window(8))
	if strings.Join(fronts.calls, ",") != "show,show" {
		t.Fatalf("the fronted window received %q after later shows, want no further show", fronts.calls)
	}
}
