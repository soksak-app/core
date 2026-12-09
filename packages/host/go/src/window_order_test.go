package host

import (
	"encoding/json"
	"errors"
	"fmt"
	"reflect"
	"slices"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// orderPlatform records the raises and the lowers of the windows.
type orderPlatform struct {
	elementPlatform
	calls []string
	fail  error
}

func (p *orderPlatform) RaiseWindow(window platform.Window) error {
	p.calls = append(p.calls, fmt.Sprintf("raise %d", window))
	return p.fail
}

func (p *orderPlatform) LowerWindow(window platform.Window) error {
	p.calls = append(p.calls, fmt.Sprintf("lower %d", window))
	return p.fail
}

func (p *orderPlatform) MinimizeWindow(window platform.Window, minimized bool) error {
	p.calls = append(p.calls, fmt.Sprintf("minimize %d %v", window, minimized))
	return p.fail
}

// orderHost is a host with the one window main, whose native window is 7, on the platform p.
func orderHost(t *testing.T, p *orderPlatform) (*Host, *Surfaces) {
	t.Helper()
	savedFramework, savedSystem := framework, system
	t.Cleanup(func() { framework, system = savedFramework, savedSystem })
	framework, system = stepFramework{}, p
	window := &elementWindow{}
	window.native = platform.Window(7)
	h := &Host{quit: &Quit{}, windows: map[uint]*Surfaces{}, owners: map[string]*Surfaces{}, relay: NewRelay[relayTarget]()}
	s := &Surfaces{name: "main", window: window, host: h, ready: true, images: NewImages(), documents: NewDocuments(),
		invoke: func(task func()) { task() }}
	h.windows[1] = s
	return h, s
}

// host.window reports the display of the window and its place among the windows on the screen as the platform reads them, and
// null for each that the platform cannot tell.
// contract: window.facts.display-and-order
func TestWindowReportsItsDisplayAndItsPlaceAmongTheWindowsOnTheScreen(t *testing.T) {
	for _, c := range []struct{ name, display, order string }{
		{name: "a window on the screen", display: "1", order: `{"index":2,"count":5,"otherInFront":true}`},
		{name: "a window that is not on the screen", display: "null", order: "null"},
	} {
		t.Run(c.name, func(t *testing.T) {
			status, err := windowStatusMembers(t, fmt.Sprintf(`{"pageProcess":0,"display":%s,"order":%s,"nativeSurfaces":[],"webviews":[],`+
				`"activationObservation":{"registered":false,"count":"0"}}`, c.display, c.order), false)
			if err != nil {
				t.Fatal(err)
			}
			if string(status["display"]) != c.display || string(status["order"]) != c.order {
				t.Fatalf("host.window display %s and order %s, want %s and %s", status["display"], status["order"], c.display, c.order)
			}
		})
	}
	properties := hostStatus["host.window"].Schema["properties"].(map[string]any)
	for _, name := range []string{"display", "order"} {
		if properties[name] == nil {
			t.Fatalf("host.window declares no %s", name)
		}
	}
}

// host.window.raise and host.window.lower are commands of the host with empty parameters and a null result, they order the
// native window of the window through the platform, and a refusal of the platform is the error of the command.
// contract: window.order.raise-and-lower
func TestRaiseAndLowerOrderTheNativeWindow(t *testing.T) {
	p := &orderPlatform{}
	h, _ := orderHost(t, p)
	backend := hostBackend{h: h}
	for _, name := range []string{"host.window.raise", "host.window.lower"} {
		declared := hostCommands[name]
		if declared.Description == "" || !reflect.DeepEqual(declared.Params, emptyObject) || !reflect.DeepEqual(declared.Result, nullSchema) {
			t.Fatalf("%s is declared as %#v, want a host command with empty parameters and a null result", name, declared)
		}
		if result, err := backend.HostCommand("main", name, json.RawMessage(`{}`), nil); err != nil || result != nil {
			t.Fatalf("%s answered %v, %v, want null", name, result, err)
		}
	}
	if !slices.Equal(p.calls, []string{"raise 7", "lower 7"}) {
		t.Fatalf("the platform was called %v, want the raise and the lower of window 7", p.calls)
	}
	p.fail = errors.New("the window is not ordered in")
	if _, err := backend.HostCommand("main", "host.window.raise", json.RawMessage(`{}`), nil); err == nil ||
		err.Error() != "the window is not ordered in" {
		t.Fatalf("a refused raise answered %v", err)
	}
}

// host.window.minimize is a command of the host that requires the boolean minimized and answers null; it minimizes or restores the
// native window of the window through the platform, and a refusal of the platform is the error of the command.
// contract: window.minimize.is-a-host-command
func TestMinimizeMinimizesAndRestoresTheNativeWindow(t *testing.T) {
	p := &orderPlatform{}
	h, _ := orderHost(t, p)
	backend := hostBackend{h: h}
	declared := hostCommands["host.window.minimize"]
	want := map[string]any{"type": "object", "properties": map[string]any{"minimized": map[string]any{"type": "boolean"}}, "required": []any{"minimized"}}
	if declared.Description == "" || !reflect.DeepEqual(declared.Params, want) || !reflect.DeepEqual(declared.Result, nullSchema) {
		t.Fatalf("host.window.minimize is declared as %#v, want a host command of {minimized} with a null result", declared)
	}
	for _, params := range []string{`{"minimized":true}`, `{"minimized":false}`} {
		if result, err := backend.HostCommand("main", "host.window.minimize", json.RawMessage(params), nil); err != nil || result != nil {
			t.Fatalf("host.window.minimize %s answered %v, %v, want null", params, result, err)
		}
	}
	if !slices.Equal(p.calls, []string{"minimize 7 true", "minimize 7 false"}) {
		t.Fatalf("the platform was called %v, want the minimize and the restore of window 7", p.calls)
	}
	p.fail = errors.New("the window is gone")
	if _, err := backend.HostCommand("main", "host.window.minimize", json.RawMessage(`{"minimized":true}`), nil); err == nil ||
		err.Error() != "the window is gone" {
		t.Fatalf("a refused minimize answered %v", err)
	}
}
