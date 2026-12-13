package workbench

import (
	"encoding/json"
	"fmt"
	"os"
	"reflect"
	"testing"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

type a2uiNode struct {
	Kind     string         `json:"kind"`
	Name     string         `json:"name"`
	Props    map[string]any `json:"props"`
	Events   map[string]any `json:"events"`
	Children []a2uiNode     `json:"children"`
}

// The mygo replay of the trees of the official resolver of A2UI (docs/spec/cases/a2ui-trees.json, F2190): each spec with its state
// draws the wanted tree, and a typed text stays with its field.
func TestTheTreesOfTheOfficialA2UIResolver(t *testing.T) {
	data, err := os.ReadFile("../../../docs/spec/cases/a2ui-trees.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Roles map[string]string `json:"roles"`
		Cases []struct {
			Name  string `json:"name"`
			Steps []struct {
				Spec  json.RawMessage `json:"spec"`
				State json.RawMessage `json:"state"`
				Want  []a2uiNode      `json:"want"`
				Texts []string        `json:"texts"`
			} `json:"steps"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(data, &file); err != nil {
		t.Fatal(err)
	}
	clean := func(value any) any {
		object, ok := value.(map[string]any)
		if !ok {
			return value
		}
		out := map[string]any{}
		for name, each := range object {
			if each != nil {
				out[name] = each
			}
		}
		return out
	}
	// shown are the nodes as their components draw them, without the flags when flags is false.
	var shown func(nodes []SpecDrawn, flags bool) []a2uiNode
	shown = func(nodes []SpecDrawn, flags bool) []a2uiNode {
		out := []a2uiNode{}
		for _, node := range nodes {
			props := map[string]any{}
			for name, value := range node.Props {
				switch file.Roles[node.Kind+"."+name] {
				case "DynamicString":
					// A value that is no word is drawn as no text, which the check below leaves out.
					if text, ok := specWord(value); ok {
						value = text
					} else {
						value = nil
					}
				case "DynamicBoolean":
					value = flags && value == true
				}
				if value != nil && value != "" && value != false {
					props[name] = value
				}
			}
			var events map[string]any
			if press, ok := node.Events["press"]; ok {
				params := press.Params
				if params == nil {
					params = map[string]any{}
				}
				events = map[string]any{"press": map[string]any{"command": press.Command, "params": clean(map[string]any(params))}}
			}
			out = append(out, a2uiNode{Kind: node.Kind, Name: node.Expose, Props: props, Events: events, Children: shown(node.Children, flags)})
		}
		return out
	}
	var bare func(nodes []a2uiNode) []a2uiNode
	bare = func(nodes []a2uiNode) []a2uiNode {
		out := []a2uiNode{}
		for _, node := range nodes {
			props := map[string]any{}
			for name, value := range node.Props {
				if file.Roles[node.Kind+"."+name] != "DynamicBoolean" {
					props[name] = value
				}
			}
			node.Props, node.Children = props, bare(node.Children)
			out = append(out, node)
		}
		return out
	}
	var full func(nodes []a2uiNode) []a2uiNode
	full = func(nodes []a2uiNode) []a2uiNode {
		out := []a2uiNode{}
		for _, node := range nodes {
			node.Children = full(node.Children)
			out = append(out, node)
		}
		return out
	}
	var fields func(nodes []SpecDrawn) []SpecDrawn
	fields = func(nodes []SpecDrawn) []SpecDrawn {
		var out []SpecDrawn
		for _, node := range nodes {
			if node.Kind == "TextArea" {
				out = append(out, node)
			}
			out = append(out, fields(node.Children)...)
		}
		return out
	}
	trees, differ, flagged, refused, right, lost, moved := 0, 0, 0, 0, 0, 0, 0
	var first []string
	for _, each := range file.Cases {
		var surface *SpecSurface
		last, revision := "", 0
		for i, step := range each.Steps {
			if string(step.Spec) == "null" {
				surface, last = nil, "null"
				continue
			}
			if string(step.Spec) != last {
				last, revision = string(step.Spec), 0
				if surface, err = NewSpecSurface("probe", "tab-1", step.Spec, sok.DefaultUICaps); err != nil {
					t.Fatalf("%s: %v", each.Name, err)
				}
			}
			revision++
			surface.Offer("ui.state", json.RawMessage(fmt.Sprintf(`{"surface":"tab-1","revision":%d,"state":%s}`, revision, step.State)), func(_ SpecReply, err error) {
				if err != nil {
					refused++
				}
			})
			surface.Frame()
			if i == 0 {
				for j, field := range fields(surface.Tree()) {
					surface.SetDraft(field.Expose, field.Item, step.Texts[j])
				}
			}
			trees++
			tree := surface.Tree()
			if got, want := bare(shown(tree, true)), bare(step.Want); !reflect.DeepEqual(got, want) {
				differ++
				a, errA := json.Marshal(got)
				b, errB := json.Marshal(want)
				if errA != nil || errB != nil {
					t.Fatal(errA, errB)
				}
				if len(first) < 3 {
					first = append(first, fmt.Sprintf("%s step %d\n  got  %.600s\n  want %.600s", each.Name, i, a, b))
				}
			} else if !reflect.DeepEqual(shown(tree, true), full(step.Want)) {
				flagged++
			}
			for j, field := range fields(tree) {
				switch {
				case j >= len(step.Texts):
				case field.Draft == step.Texts[j]:
					right++
				case field.Draft == "":
					lost++
				default:
					moved++
				}
			}
		}
	}
	if differ+flagged+refused+lost+moved > 0 {
		t.Errorf("%d trees: %d differ, %d differ only in a flag, %d refused; texts: %d right, %d lost, %d in another row or back\n%v", trees, differ, flagged, refused, right, lost, moved, first)
	}
}
