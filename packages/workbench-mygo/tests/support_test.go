package workbench_test

import (
	"crypto/rand"
	"encoding/json"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// windowName is the identifier of the window of a test shell in windows.list.
const windowName = "main"

// idSource is the random source of the identifiers of a test shell: it gives the queued bytes first, so a test makes a new
// identifier repeat one that it names, and then the bytes of the random source of the system.
type idSource struct{ queued []byte }

func (s *idSource) Read(buffer []byte) (int, error) {
	if len(s.queued) == 0 {
		return rand.Read(buffer)
	}
	n := copy(buffer, s.queued)
	s.queued = s.queued[n:]
	return n, nil
}

// keyed returns the element of the frame with the element name and the item, as the element tree of U4 gives it.
func keyed(nodes []ui.ElementNode, name, item string) (ui.ElementNode, bool) {
	for _, node := range nodes {
		if exposed, ok := node.Key.(workbench.Exposed); ok && exposed.Name == name && exposed.Item == item {
			return node, true
		}
		if found, ok := keyed(node.Children, name, item); ok {
			return found, true
		}
	}
	return ui.ElementNode{}, false
}

// element fails the test when the frame has no element with the name and the item.
func element(t *testing.T, tt *ui.Tester, name, item string) ui.ElementNode {
	t.Helper()
	node, ok := keyed(tt.ElementTree(), name, item)
	if !ok {
		t.Fatalf("no element %s %s; the texts are %q", name, item, tt.Texts())
	}
	return node
}

// press clicks the middle of the element with the name and the item.
func press(t *testing.T, tt *ui.Tester, name, item string) {
	t.Helper()
	node := element(t, tt, name, item)
	tt.ClickAt(node.Bounds.X+node.Bounds.W/2, node.Bounds.Y+node.Bounds.H/2)
}

// call is a command that a screen ran.
type call struct {
	name   string
	params map[string]any
}

// recorder returns a binder whose commands keep each run in calls.
func recorder(t *testing.T, calls *[]call, commands ...string) *workbench.Binder {
	t.Helper()
	r := registry(t)
	for _, name := range commands {
		r.Command(name, func(raw json.RawMessage) (any, error) {
			params := map[string]any{}
			if len(raw) > 0 && string(raw) != "null" {
				if err := json.Unmarshal(raw, &params); err != nil {
					return nil, err
				}
			}
			*calls = append(*calls, call{name, params})
			return nil, nil
		})
	}
	return workbench.NewBinder(r, func(command string, err error) { t.Errorf("%s: %v", command, err) })
}

// sidebarCommands are the commands that the frame of a sidebar runs.
var sidebarCommands = []string{"core.sidebar.section.select", "core.settings.set"}

// positional returns the element with the name at the position index in document order.
func positional(t *testing.T, tt *ui.Tester, name string, index int) ui.ElementNode {
	t.Helper()
	noteElementNames(tt.ElementTree())
	node, ok := atPosition(tt.ElementTree(), name, &index)
	if !ok {
		t.Fatalf("no element %s; the texts are %q", name, tt.Texts())
	}
	return node
}

func atPosition(nodes []ui.ElementNode, name string, left *int) (ui.ElementNode, bool) {
	for _, node := range nodes {
		if exposed, ok := node.Key.(workbench.Exposed); ok && exposed.Name == name {
			if *left == 0 {
				return node, true
			}
			*left--
		}
		if found, ok := atPosition(node.Children, name, left); ok {
			return found, true
		}
	}
	return ui.ElementNode{}, false
}

// absent reports that the frame has no element with the name.
func absent(tt *ui.Tester, name string) bool {
	index := 0
	_, ok := atPosition(tt.ElementTree(), name, &index)
	return !ok
}

func pressPositional(t *testing.T, tt *ui.Tester, name string, index int) {
	t.Helper()
	node := positional(t, tt, name, index)
	tt.ClickAt(node.Bounds.X+node.Bounds.W/2, node.Bounds.Y+node.Bounds.H/2)
}

// noErrors returns the error display of a test that keeps no line.
func noErrors() *workbench.ShownErrors { return workbench.NewShownErrors(func(string) {}) }

// screenCommands are the commands that the debug view runs.
var screenCommands = []string{"core.plugins.install", "core.plugins.update", "core.plugins.remove", "core.plugins.enable",
	"core.plugins.disable", "core.plugins.apply", "core.plugins.update-all", "core.plugins.replace", "core.app.release", "core.app.update",
	"core.debug.close", "core.debug.save-all", "core.debug.timeline", "core.debug.state", "core.debug.view", "core.debug.save", "core.debug.list",
	"core.debug.state.compare", "core.debug.timeline.follow", "core.debug.timeline.older", "core.debug.timeline.save", "core.debug.timeline.select",
	"core.debug.timeline.context", "core.debug.timeline.filter"}

// platformKey is the key text that the workbench shows on the platform that runs the test (docs/spec/exposure.md#keyboard-shortcuts):
// mac where the cmd of a shortcut is the Command key (ui.Super), as on macOS, and other on Linux and Windows, where it is the Control key.
func platformKey(mac, other string) string {
	if ui.Cmd == ui.Super {
		return mac
	}
	return other
}
