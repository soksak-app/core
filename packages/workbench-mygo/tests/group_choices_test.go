// The choices of an owned group (docs/spec/groups.md#owned-groups): core.group.choices from the owner tab stores the choices and the
// choice of its group, the group header draws them as a Segmented of core.group.choice segments, and core.group.choice, which a press of a
// segment runs, stores nothing and sends group-choice to the owner view that subscribed to it. The page and gpuikit run the same
// statements (contract layout.group-choice.owner).
package workbench_test

import (
	"context"
	"encoding/json"
	"fmt"
	"reflect"
	"strings"
	"sync"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// choicesHost records the arguments of the host calls viewEvent and viewReply of a window.
type choicesHost struct {
	mu              sync.Mutex
	events, replies []map[string]any
}

// table returns the host calls that record into the lists of the host.
func (h *choicesHost) table() map[string]workbench.HostCall {
	record := func(list *[]map[string]any) workbench.HostCall {
		return func(_ context.Context, argument json.RawMessage) (any, error) {
			var value map[string]any
			if err := json.Unmarshal(argument, &value); err != nil {
				return nil, err
			}
			h.mu.Lock()
			*list = append(*list, value)
			h.mu.Unlock()
			return nil, nil
		}
	}
	return map[string]workbench.HostCall{"viewEvent": record(&h.events), "viewReply": record(&h.replies)}
}

// asked returns the data of the events group-choice that the window sent to the view of the tab surface.
func (h *choicesHost) asked(surface string) []any {
	h.mu.Lock()
	defer h.mu.Unlock()
	asked := []any{}
	for _, event := range h.events {
		if event["surface"] == surface && event["event"] == "group-choice" {
			asked = append(asked, event["data"])
		}
	}
	return asked
}

// replyError returns the error message of the reply to the view call id, "" for a reply without an error, or "no reply".
func (h *choicesHost) replyError(id float64) string {
	h.mu.Lock()
	defer h.mu.Unlock()
	for i := len(h.replies) - 1; i >= 0; i-- {
		if h.replies[i]["id"] != id {
			continue
		}
		failure, _ := h.replies[i]["error"].(map[string]any)
		if failure == nil {
			return ""
		}
		message, _ := failure["message"].(string)
		return message
	}
	return "no reply"
}

// headerChoices returns the choices of the segments core.group.choice that the window draws, the part of their items after the group
// card and its colon, or nil when it draws no box core.group.choices.
func (f *tabShell) headerChoices() []string {
	f.t.Helper()
	tree := f.tester.ElementTree()
	if len(exposedNodesOf(tree, "core.group.choices")) == 0 {
		return nil
	}
	items := []string{}
	for _, node := range exposedNodesOf(tree, "core.group.choice") {
		_, choice, _ := strings.Cut(node.Key.(workbench.Exposed).Item, ":")
		items = append(items, choice)
	}
	return items
}

// contract: layout.group-choice.owner
func TestTheOwnerOffersTheChoicesOfItsGroupAndAPressAsksTheOwner(t *testing.T) {
	host := &choicesHost{}
	f := newTabShell(t, &storedHost{installed: layoutPlugins, extra: host.table(), projects: []map[string]any{gridProject(treeSpace("spc-aaaaaa",
		cutNode("x", kidNode(0.3, cardNode("a", tab("tab-aaaaaa", "plain"))), kidNode(0.7, cardNode("b", tab("tab-bbbbbb", "plain"))))))}})
	f.open(t)
	tree := `{"direction":"column","children":[{"tabs":[{"tab":"tab-bbbbbb"}]},{"tabs":[{"plugin":"notes"}]}]}`
	applied, err := f.applyAs("tab-aaaaaa", "core.layout.apply", `{"group":{"name":"Room","card":"b"},"tree":`+tree+`,"owner":true}`)
	if err != nil {
		t.Fatal(err)
	}
	room, _ := applied["group"].(string)
	leader := f.boxData(room)["leader"]
	choices := `["탭으로","펼치기","레이어로"]`
	texts := []string{"탭으로", "펼치기", "레이어로"}
	set := func(caller, params string) error {
		_, err := f.applyAs(caller, "core.group.choices", params)
		return err
	}
	choose := func(params string) error {
		_, err := f.applyAs("tab-bbbbbb", "core.group.choice", params)
		return err
	}
	if err := set("tab-aaaaaa", `{"group":"`+room+`","choices":`+choices+`,"choice":"탭으로"}`); err != nil {
		t.Fatalf("the choices of the owner failed with %v", err)
	}
	held := map[string]any{"name": "Room", "leader": leader, "owner": "tab-aaaaaa", "choices": []any{"탭으로", "펼치기", "레이어로"}, "choice": "탭으로"}
	if got := f.boxData(room); !reflect.DeepEqual(got, held) {
		t.Fatalf("the box holds %v", got)
	}
	if got := f.headerChoices(); !reflect.DeepEqual(got, texts) {
		t.Fatalf("the header draws the choices %v", got)
	}
	// The refusals of owned groups, in their order (docs/spec/groups.md#owned-groups); none changes the stored choices.
	refusal := "choices must be two or more different names of 1 to 40 characters"
	for _, refused := range []struct{ caller, params, want string }{
		{"tab-aaaaaa", `{"group":"a","choices":` + choices + `,"choice":"탭으로"}`, "card a is not a group"},
		{"tab-bbbbbb", `{"group":"` + room + `","choices":` + choices + `,"choice":"탭으로"}`, "group " + room + " belongs to tab-aaaaaa; only its owner changes it"},
		{"tab-aaaaaa", `{"group":"` + room + `","choices":["a"],"choice":"a"}`, refusal},
		{"tab-aaaaaa", `{"group":"` + room + `","choices":["a","a"],"choice":"a"}`, refusal},
		{"tab-aaaaaa", `{"group":"` + room + `","choices":["a"," b"],"choice":"a"}`, refusal},
		{"tab-aaaaaa", `{"group":"` + room + `","choices":"a","choice":"a"}`, refusal},
		{"tab-aaaaaa", `{"group":"` + room + `","choices":` + choices + `,"choice":"x"}`, `choice "x" is not one of the choices`},
		{"tab-aaaaaa", `{"group":"` + room + `","choices":null,"choice":"x"}`, `choice "x" is not one of the choices`},
	} {
		if err := set(refused.caller, refused.params); err == nil || err.Error() != refused.want {
			t.Fatalf("%s from %s failed with %v, want %s", refused.params, refused.caller, err, refused.want)
		}
		if got := f.boxData(room); !reflect.DeepEqual(got, held) {
			t.Fatalf("the refused %s left the box %v", refused.want, got)
		}
	}
	// A press asks the owner and stores nothing: the owner view that subscribed to group-choice receives it.
	if err := choose(`{"group":"` + room + `","choice":"펼치기"}`); err != nil {
		t.Fatal(err)
	}
	if got := host.asked("tab-aaaaaa"); len(got) != 0 {
		t.Fatalf("a view that does not subscribe received %v", got)
	}
	f.shell.Event("view-call", []any{map[string]any{"surface": "tab-aaaaaa", "plugin": "plain", "generation": 1, "id": 7, "command": "runtime.native.on", "params": map[string]any{"name": "group-choice"}}})
	f.settle()
	if got := host.replyError(7); got != "" {
		t.Fatalf("runtime.native.on group-choice answered %q", got)
	}
	f.click("core.group.choice", room+":펼치기")
	want := []any{map[string]any{"group": room, "choice": "펼치기"}}
	if got := host.asked("tab-aaaaaa"); !reflect.DeepEqual(got, want) {
		t.Fatalf("the owner received %v", got)
	}
	if got := f.boxData(room); !reflect.DeepEqual(got, held) {
		t.Fatalf("the press left the box %v", got)
	}
	// A press on the pressed segment sends nothing, and the owner stores the arrangement that it made.
	if err := choose(`{"group":"` + room + `","choice":"탭으로"}`); err != nil {
		t.Fatal(err)
	}
	if got := host.asked("tab-aaaaaa"); !reflect.DeepEqual(got, want) {
		t.Fatalf("a press on the pressed segment sent %v", got)
	}
	if err := set("tab-aaaaaa", `{"group":"`+room+`","choices":`+choices+`,"choice":"펼치기"}`); err != nil {
		t.Fatal(err)
	}
	if got := f.boxData(room)["choice"]; got != "펼치기" {
		t.Fatalf("the stored choice is %v", got)
	}
	for _, refused := range []struct{ params, want string }{
		{`{"group":"a","choice":"탭으로"}`, "card a is not a group"},
		{`{"group":"` + room + `","choice":"x"}`, `choice "x" is not one of the choices`},
	} {
		if err := choose(refused.params); err == nil || err.Error() != refused.want {
			t.Fatalf("%s failed with %v, want %s", refused.params, err, refused.want)
		}
	}
	// null removes the choices, and the header draws none.
	if err := set("tab-aaaaaa", `{"group":"`+room+`","choices":null}`); err != nil {
		t.Fatal(err)
	}
	if got := f.boxData(room); !reflect.DeepEqual(got, map[string]any{"name": "Room", "leader": leader, "owner": "tab-aaaaaa"}) {
		t.Fatalf("null left the box %v", got)
	}
	if got := f.headerChoices(); got != nil {
		t.Fatalf("the header draws the removed choices %v", got)
	}
	if err := choose(`{"group":"` + room + `","choice":"탭으로"}`); err == nil || err.Error() != "group "+room+" offers no choices" {
		t.Fatalf("a group without choices took a choice with %v", err)
	}
	// The release of the group removes the owner with the choices.
	if err := set("tab-aaaaaa", `{"group":"`+room+`","choices":`+choices+`,"choice":"탭으로"}`); err != nil {
		t.Fatal(err)
	}
	f.run(t, "core.tab.close", `{"tab":"tab-aaaaaa"}`)
	if got := f.headerChoices(); got != nil {
		t.Fatalf("the header of the released group draws %v", got)
	}
	noOwner := "group " + room + " has no owner"
	if err := set("tab-bbbbbb", `{"group":"`+room+`","choices":`+choices+`,"choice":"탭으로"}`); err == nil || err.Error() != noOwner {
		t.Fatalf("the choices of a released group failed with %v", err)
	}
	if err := choose(`{"group":"` + room + `","choice":"탭으로"}`); err == nil || err.Error() != noOwner {
		t.Fatalf("the choice of a released group failed with %v", err)
	}
	if got := host.asked("tab-aaaaaa"); !reflect.DeepEqual(got, want) {
		t.Fatalf("the owner received %v", got)
	}
}

// headerAndChoices returns the drawn rectangles of the header of the group card id and of its choices, read from the element tree.
func (f *tabShell) headerAndChoices(id string) (ui.Rect, ui.Rect) {
	f.t.Helper()
	tree := f.tester.ElementTree()
	var header, choices ui.Rect
	for _, node := range exposedNodesOf(tree, "core.group.header") {
		if node.Key.(workbench.Exposed).Item == id {
			header = node.Bounds
		}
	}
	for _, node := range exposedNodesOf(tree, "core.group.choices") {
		if node.Key.(workbench.Exposed).Item == id {
			choices = node.Bounds
		}
	}
	return header, choices
}

// headerOverlaps returns what the header of the group card id draws out of place: a head button that starts before the end of the
// choices or ends after the header. It reports the stage of the tools of the header.
func (f *tabShell) headerOverlaps(id string) ([]string, any) {
	f.t.Helper()
	tree := f.tester.ElementTree()
	var header, choices ui.Rect
	for _, node := range exposedNodesOf(tree, "core.group.header") {
		if node.Key.(workbench.Exposed).Item == id {
			header = node.Bounds
		}
	}
	for _, node := range exposedNodesOf(tree, "core.group.choices") {
		if node.Key.(workbench.Exposed).Item == id {
			choices = node.Bounds
		}
	}
	if header.W == 0 {
		f.t.Fatalf("%s draws no header", id)
	}
	// A header too narrow for the grab width of the name and ⋯ beside the choices folds them into the ⋯ menu, so its buttons need only
	// stay inside the header (docs/spec/groups.md#owned-groups).
	folded := choices.W == 0
	if folded {
		choices = ui.Rect{X: header.X, Y: header.Y}
	}
	var out []string
	var names []string
	var walk func(nodes []ui.ElementNode)
	walk = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			walk(node.Children)
			exposed, ok := node.Key.(workbench.Exposed)
			box := node.Bounds
			if !ok || exposed.Item != id || box.W == 0 || box.Y+box.H/2 < header.Y || box.Y+box.H/2 > header.Y+header.H {
				continue
			}
			names = append(names, exposed.Name)
			switch exposed.Name {
			case "core.group.header", "core.group.name", "core.group.choices", "core.activity.group":
				continue
			}
			if box.X < choices.X+choices.W || box.X+box.W > header.X+header.W {
				out = append(out, fmt.Sprintf("%s at %v beside the choices %v in the header %v", exposed.Name, box, choices, header))
			}
		}
	}
	walk(tree)
	// A group card has no acts in core.grid, so the stage is read from the header: the menu stage draws the card tools button of the
	// card, the bar stage draws the buttons in a row without it (docs/spec/groups.md#owned-groups).
	for _, node := range exposedNodesOf(tree, "core.card.tools") {
		if node.Key.(workbench.Exposed).Item == id && node.Bounds.W > 0 {
			if folded {
				return out, "folded"
			}
			return out, "menu"
		}
	}
	if folded {
		f.t.Fatalf("the header %v of %s folds its choices without the ⋯ button", header, id)
	}
	return out, "bar"
}

// contract: layout.group-choice.fold
func TestTheHeaderFitOfAnOwnedGroupCountsItsChoices(t *testing.T) {
	f := newTabShell(t, &storedHost{installed: layoutPlugins, projects: []map[string]any{gridProject(treeSpace("spc-aaaaaa",
		cutNode("x", kidNode(0.3, cardNode("a", tab("tab-aaaaaa", "plain"))), kidNode(0.7, cardNode("b", tab("tab-bbbbbb", "plain"))))))}})
	f.open(t)
	tree := `{"direction":"column","children":[{"tabs":[{"tab":"tab-bbbbbb"}]},{"tabs":[{"plugin":"notes"}]}]}`
	applied, err := f.applyAs("tab-aaaaaa", "core.layout.apply", `{"group":{"name":"Room","card":"b"},"tree":`+tree+`,"owner":true}`)
	if err != nil {
		t.Fatal(err)
	}
	room, _ := applied["group"].(string)
	if _, err := f.applyAs("tab-aaaaaa", "core.group.choices", `{"group":"`+room+`","choices":["탭으로","펼치기","레이어로"],"choice":"탭으로"}`); err != nil {
		t.Fatal(err)
	}
	// From a window in which the header holds the choices and its head buttons in one row to one in which it folds them, every head
	// button stands after the choices and inside the header, and a header too narrow for them folds them into ⋯ (docs/spec/groups.md#owned-groups).
	// host-contract.md:2557 (layout.group-choice.fold) promises the fold only for a header that holds the name and the head buttons in one
	// row but not the choices beside them. So the overlap is checked while the header is at least as wide as the choices with the head
	// gap that leads the name, the head gap before ⋯, the ⋯ button and the two paddings of the header, as the fit counts them
	// (docs/spec/groups.md#owned-groups); below that width the contract makes no promise and the loop stops.
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	gap := declared.ChromeNumber("card-head-gap", "px")
	more := declared.ChromeNumber("card-button", "px")
	pad := declared.ChromeNumber("card-head-pad", "px")
	stages := map[any]bool{}
	for width := float32(1400); width >= 500; width -= 10 {
		f.tester.SetSize(int(width), 700)
		f.settle()
		header, choices := f.headerAndChoices(room)
		if float64(header.W) < float64(choices.W)+2*gap+more+2*pad {
			break
		}
		out, stage := f.headerOverlaps(room)
		stages[stage] = true
		if len(out) > 0 {
			t.Fatalf("at the window width %v the header in the stage %v draws %v", width, stage, out)
		}
	}
	if !stages["bar"] || !stages["menu"] || !stages["folded"] {
		t.Fatalf("the widths reach the stages %v, not bar, menu and folded", stages)
	}
}

// contract: layout.group-owner.service
func TestTheServiceOfThePluginOfTheOwnerTabActsForThatTab(t *testing.T) {
	host := &choicesHost{}
	extra := host.table()
	extra["viewReload"] = func(context.Context, json.RawMessage) (any, error) { return nil, nil }
	f := newTabShell(t, &storedHost{installed: layoutServicePlugins, extra: extra, projects: []map[string]any{gridProject(treeSpace("spc-aaaaaa",
		cutNode("x", kidNode(0.3, cardNode("a", tab("tab-aaaaaa", "plain"))), kidNode(0.4, cardNode("b", tab("tab-bbbbbb", "plain"))),
			kidNode(0.3, cardNode("c", tab("tab-cccccc", "notes"))))))}})
	f.open(t)
	tree := `{"direction":"column","children":[{"tabs":[{"tab":"tab-bbbbbb"}]},{"tabs":[{"plugin":"notes"}]}]}`
	applied, err := f.applyAs(plainService, "core.layout.apply", `{"group":{"name":"Room","card":"b"},"tree":`+tree+`,"owner":"tab-aaaaaa"}`)
	if err != nil {
		t.Fatal(err)
	}
	room, _ := applied["group"].(string)
	cards, _ := applied["cards"].([]any)
	member, _ := cards[0].(map[string]any)["card"].(string)
	if _, err := f.applyAs(plainService, "core.group.choices", `{"group":"`+room+`","choices":["탭으로","펼치기"],"choice":"탭으로"}`); err != nil {
		t.Errorf("the choices of the service failed with %v", err)
	}
	if _, err := f.applyAs(plainService, "core.card.badge", `{"card":"`+member+`","text":"2/4"}`); err != nil {
		t.Errorf("the badge of the service failed with %v", err)
	}
	if t.Failed() {
		return
	}
	stored, badge := f.boxData(room), map[string]any{"text": "2/4", "tone": "acc"}
	if !reflect.DeepEqual(stored["choices"], []any{"탭으로", "펼치기"}) || !reflect.DeepEqual(f.badgeOf(member), badge) {
		t.Fatalf("the service stored %v and the badge %v", stored, f.badgeOf(member))
	}
	// Every other surface stays refused: another tab of the plugin, the service of another plugin, and a service of another window.
	for _, caller := range []string{"tab-bbbbbb", "tab-cccccc", "service/" + windowName + "/notes", "service/other/plain"} {
		want := "group " + room + " belongs to tab-aaaaaa; only its owner changes it"
		if _, err := f.applyAs(caller, "core.group.choices", `{"group":"`+room+`","choices":null}`); err == nil || err.Error() != want {
			t.Errorf("the choices of %s failed with %v, want %s", caller, err, want)
		}
		want = "card " + member + " belongs to the group " + room + " of tab-aaaaaa; only its owner changes it"
		if _, err := f.applyAs(caller, "core.card.badge", `{"card":"`+member+`","text":null}`); err == nil || err.Error() != want {
			t.Errorf("the badge of %s failed with %v, want %s", caller, err, want)
		}
	}
	if !reflect.DeepEqual(f.boxData(room), stored) || !reflect.DeepEqual(f.badgeOf(member), badge) {
		t.Fatal("a refused surface changed the group")
	}
	// The press of a person reaches the service that subscribed, as it reaches the owner tab.
	for id, surface := range []string{plainService, "tab-aaaaaa", "tab-bbbbbb"} {
		f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": "plain", "generation": 1, "id": id + 1, "command": "runtime.native.on", "params": map[string]any{"name": "group-choice"}}})
		f.settle()
		if got := host.replyError(float64(id + 1)); got != "" {
			t.Fatalf("runtime.native.on group-choice of %s answered %q", surface, got)
		}
	}
	f.click("core.group.choice", room+":펼치기")
	want := []any{map[string]any{"group": room, "choice": "펼치기"}}
	for surface, want := range map[string][]any{plainService: want, "tab-aaaaaa": want, "tab-bbbbbb": {}} {
		if got := host.asked(surface); !reflect.DeepEqual(got, want) {
			t.Errorf("%s received %v, want %v", surface, got, want)
		}
	}
}
