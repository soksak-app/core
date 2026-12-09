package workbench_test

import (
	"bytes"
	"encoding/json"
	"os"
	"reflect"
	"strings"
	"testing"
)

// gridSizeCases is the file of the shared cases of core.grid.size (docs/spec/cases/grid-size.json,
// docs/spec/example-model.md#card-tools): the stored tree of the space without card data and the steps with the stored sizes after each.
type gridSizeCases struct {
	Description string         `json:"description"`
	Root        map[string]any `json:"root"`
	Steps       []struct {
		Name   string         `json:"name"`
		Params map[string]any `json:"params"`
		Error  *string        `json:"error"`
		Sizes  map[string]any `json:"sizes"`
	} `json:"steps"`
}

// gridSizeNode is the node of the case tree as the stored tree of the fixture: each card holds one tab of the plugin plain, whose id
// repeats the card id, and each cut holds its kids.
func gridSizeNode(t *testing.T, node map[string]any) map[string]any {
	t.Helper()
	if kids, ok := node["kids"].([]any); ok {
		typed := make([]map[string]any, 0, len(kids))
		for _, kid := range kids {
			kid := kid.(map[string]any)
			typed = append(typed, kidNode(kid["share"].(float64), gridSizeNode(t, kid["node"].(map[string]any))))
		}
		return cutNode(node["cut"].(string), typed...)
	}
	id := node["card"].(string)
	return cardNode(id, tab("tab-"+strings.Repeat(id, 6), "plain"))
}

// storedSizes is the width and the height of each card of the stored layout of the active space, nil for a size that the card does not
// store.
func (f *tabShell) storedSizes(t *testing.T) map[string]any {
	t.Helper()
	var projects []map[string]any
	if err := json.Unmarshal([]byte(f.stored()), &projects); err != nil {
		t.Fatal(err)
	}
	project := projects[0]
	var root map[string]any
	for _, space := range project["spaces"].([]any) {
		space := space.(map[string]any)
		if space["id"] == project["activeSpaceId"] {
			root = space["layout"].(map[string]any)["state"].(map[string]any)["root"].(map[string]any)
		}
	}
	sizes := map[string]any{}
	var visit func(node map[string]any)
	visit = func(node map[string]any) {
		if kids, ok := node["kids"].([]any); ok {
			for _, kid := range kids {
				visit(kid.(map[string]any)["node"].(map[string]any))
			}
			return
		}
		// A visible window sidebar is a card of its side in the stored tree (docs/spec/external-sidebars.md), and its size is
		// kept in windowSidebars, so it is no card of the space.
		if card := node["card"].(string); card == "left" || card == "right" || card == "top" || card == "bottom" {
			return
		}
		sizes[node["card"].(string)] = map[string]any{"width": node["width"], "height": node["height"]}
	}
	visit(root)
	return sizes
}

// contract: grid.size.sizes-the-card-itself
func TestEachSharedGridSizeStepSizesTheCardItself(t *testing.T) {
	text, err := os.ReadFile("../../../docs/spec/cases/grid-size.json")
	if err != nil {
		t.Fatal(err)
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	var file gridSizeCases
	if err := decoder.Decode(&file); err != nil {
		t.Fatalf("grid-size.json: %v", err)
	}
	f := layoutShell(t, treeSpace("spc-aaaaaa", gridSizeNode(t, file.Root)))
	for _, step := range file.Steps {
		params, err := json.Marshal(step.Params)
		if err != nil {
			t.Fatal(err)
		}
		_, failure := f.apply("core.grid.size", string(params))
		switch {
		case step.Error == nil && failure != nil:
			t.Fatalf("%s: the size failed with %v", step.Name, failure)
		case step.Error != nil && (failure == nil || failure.Error() != *step.Error):
			t.Fatalf("%s: the size answered %v, want the failure %q", step.Name, failure, *step.Error)
		}
		if got := f.storedSizes(t); !reflect.DeepEqual(got, step.Sizes) {
			t.Fatalf("%s: the stored sizes are %v, want %v", step.Name, got, step.Sizes)
		}
	}
}
