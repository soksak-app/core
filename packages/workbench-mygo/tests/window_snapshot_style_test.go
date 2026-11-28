package workbench_test

import (
	"encoding/json"
	"testing"

	"github.com/egoist/mygo/ui"
)

// firstTextNode returns the first element of the tree whose text content is text, in tree order.
func firstTextNode(nodes []ui.ElementNode, text string) (ui.ElementNode, bool) {
	for _, n := range nodes {
		if n.Text == text {
			return n, true
		}
		if got, ok := firstTextNode(n.Children, text); ok {
			return got, true
		}
	}
	return ui.ElementNode{}, false
}

// The items of the window snapshot tell the font size, the font weight and the corner radius that an element is drawn with, as the element
// tree reports them (docs/spec/exposure.md#window-snapshot).
func TestWindowSnapshotItemsTellTheFontSizeWeightAndRadiusOfAnElement(t *testing.T) {
	f := settingsMetricsPage(t, "look")
	node, ok := firstTextNode(f.tester.ElementTree(), "모양")
	if !ok {
		t.Fatal("the look page holds no element with the text 모양")
	}
	var answer any
	var answerErr error
	answered := false
	f.shell.Registry().Reply("exposure.snapshot", json.RawMessage(`{"window": "main"}`), nil, func(result any, err error) {
		answer, answerErr, answered = result, err, true
	})
	f.settle()
	if !answered || answerErr != nil {
		t.Fatalf("the snapshot answered %v, error %v", answer, answerErr)
	}
	snapshot, err := json.Marshal(answer)
	if err != nil {
		t.Fatal(err)
	}
	var result struct {
		Groups []struct {
			Element []struct {
				Items []map[string]any `json:"items"`
			} `json:"element"`
		} `json:"groups"`
	}
	if err := json.Unmarshal(snapshot, &result); err != nil {
		t.Fatal(err)
	}
	var item map[string]any
	for _, group := range result.Groups {
		for _, row := range group.Element {
			for _, candidate := range row.Items {
				if candidate["text"] == "모양" && item == nil {
					item = candidate
				}
			}
		}
	}
	if item == nil {
		t.Fatal("the snapshot holds no item with the text 모양")
	}
	if got, ok := item["fontSize"].(float64); !ok || float32(got) != node.FontSize {
		t.Fatalf("the item reads fontSize %v, want %v", item["fontSize"], node.FontSize)
	}
	if got, ok := item["fontWeight"].(float64); !ok || int(got) != node.FontWeight {
		t.Fatalf("the item reads fontWeight %v, want %v", item["fontWeight"], node.FontWeight)
	}
	radius, ok := item["radius"].([]any)
	if !ok || len(radius) != 4 {
		t.Fatalf("the item reads radius %v, want four corner values", item["radius"])
	}
	for i, corner := range radius {
		if got, ok := corner.(float64); !ok || float32(got) != node.Radius[i] {
			t.Fatalf("the item reads radius %v, want %v", radius, node.Radius)
		}
	}
}
