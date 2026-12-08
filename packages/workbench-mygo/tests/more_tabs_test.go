package workbench_test

import (
	"encoding/json"
	"fmt"
	"testing"
)

// A head too narrow for every tab keeps the first tabs in their order and folds the others into the chip +N, reports them in
// core.grid, and a press of the chip opens the tab list of the card (docs/spec/example-model.md#card-tabs).
func TestAHeadFoldsTheTabsThatDoNotFitIntoTheChip(t *testing.T) {
	var tabs []map[string]any
	for n := 1; n <= 8; n++ {
		one := tab(fmt.Sprintf("t%d", n), "notes")
		one["title"] = fmt.Sprintf("a tab of a long title %d", n)
		tabs = append(tabs, one)
	}
	f := layoutShell(t, oneCard(tabs...))
	for width := 1600; width >= 400; width -= 10 {
		f.tester.SetSize(width, 600)
		f.settle()
		acts := f.gridCards()["main"]["acts"].(map[string]any)
		if acts["fit"] != "some" {
			continue
		}
		kept, _ := acts["kept"].([]any)
		more, _ := acts["more"].(map[string]any)
		if len(kept) < 1 || len(kept) >= len(tabs) || more == nil {
			t.Fatalf("at a window of %d the stage some keeps %v with the chip %v", width, acts["kept"], acts["more"])
		}
		if more["count"] != float64(len(tabs)-len(kept)) || more["alert"] != false {
			t.Fatalf("at a window of %d the chip is %v for %d kept tabs of %d", width, more, len(kept), len(tabs))
		}
		for index, id := range kept {
			if id != tabs[index]["id"] {
				t.Fatalf("at a window of %d the head keeps %v, not the first tabs in their order", width, kept)
			}
		}
		if !f.has("core.card.more-tabs", "main") {
			t.Fatalf("at a window of %d the head draws no chip", width)
		}
		for _, folded := range tabs[len(kept):] {
			if f.has("core.card.tab", folded["id"].(string)) {
				t.Fatalf("at a window of %d the folded tab %s is drawn", width, folded["id"])
			}
		}
		f.click("core.card.more-tabs", "main")
		var picker struct {
			Open  bool `json:"open"`
			Items []struct {
				Key string `json:"key"`
			} `json:"items"`
		}
		if err := json.Unmarshal([]byte(f.status("core.picker")), &picker); err != nil {
			t.Fatal(err)
		}
		if !picker.Open || len(picker.Items) != len(tabs) {
			t.Fatalf("the press of the chip opens %+v, not the tab list of the card", picker)
		}
		return
	}
	t.Fatal("no window from 1600 to 400 wide gives the head of eight tabs the stage some")
}
