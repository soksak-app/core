package workbench_test

import (
	"fmt"
	"strings"
	"testing"
)

// TestCoreGridReportsTheLeastSizeOfAContentCard reads minimum {width, height} of core.grid and splits a card to the right until the
// layout refuses the split: the refusal names the least size of a card, which core.grid reports (docs/spec/groups.md#minimum-size).
func TestCoreGridReportsTheLeastSizeOfAContentCard(t *testing.T) {
	f, _ := surfaceShell(t)
	f.settle()
	type grid struct {
		Minimum *struct {
			Width  float64 `json:"width"`
			Height float64 `json:"height"`
		} `json:"minimum"`
	}
	reported := status[grid](t, f, "core.grid").Minimum
	if reported == nil {
		t.Fatal("core.grid reports no minimum")
	}
	card := f.tabbedCards()[0]
	for range 40 {
		made, err := f.answer("core.card.split", map[string]string{"card": card, "side": "right", "plugin": "textprobe"})
		if err != nil {
			at := strings.LastIndex(err.Error(), "below its minimum ")
			if at < 0 {
				t.Fatalf("the split failed without naming the minimum: %v", err)
			}
			var width, height float64
			if _, scan := fmt.Sscanf(err.Error()[at:], "below its minimum %vx%v", &width, &height); scan != nil {
				t.Fatalf("cannot read the minimum of %q: %v", err, scan)
			}
			if reported.Width != width || reported.Height != height {
				t.Fatalf("core.grid reports the minimum %vx%v, the layout refuses below %vx%v", reported.Width, reported.Height, width, height)
			}
			return
		}
		f.settle()
		card = made["card"].(string)
	}
	t.Fatal("40 splits were never refused")
}
