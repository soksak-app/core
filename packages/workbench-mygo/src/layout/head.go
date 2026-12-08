package layout

import (
	"cmp"
	"math"
	"slices"
)

// The fold stage of a card head (docs/spec/example-model.md#card-tabs), as packages/workbench/head-fit.js decides it. The shared
// layout cases of docs/spec/cases/layout/head.json state it, so both workbenches fold a head at the same widths.

// Head is the measured widths of a card head and the two chrome metrics that bound its stages.
type Head struct {
	// Width is the width of the head, and PaddingLeft and PaddingRight are its padding.
	Width        float64 `json:"width"`
	PaddingLeft  float64 `json:"paddingLeft"`
	PaddingRight float64 `json:"paddingRight"`
	// Lead is the width of the elements at the start of the head, and Gap is the gap between the elements of the head.
	Lead float64 `json:"lead"`
	Gap  float64 `json:"gap"`
	// OverlaysWidth is the width of the row of the overlay toggles of the shown tab, and 0 for a tab without one
	// (docs/spec/plugins.md#tab-overlays).
	OverlaysWidth float64 `json:"overlaysWidth"`
	// ToolsWidth is the width of the tools, MoreWidth is the width of the ⋯ button that holds them in the menu stage, and KeptWidth is
	// the width of the tools that the menu stage keeps beside ⋯ with their gaps: the fullscreen toggle and the leader mark.
	ToolsWidth float64 `json:"toolsWidth"`
	MoreWidth  float64 `json:"moreWidth"`
	KeptWidth  float64 `json:"keptWidth"`
	// TabWidths are the widths of the tabs and TabGap is the gap between them. Each stage takes the widest tabs in place of the tabs
	// that it keeps, so it is the same whichever tab is active (docs/spec/example-model.md#card-tabs).
	TabWidths []float64 `json:"tabWidths"`
	TabGap    float64   `json:"tabGap"`
	// TabMoreWidth is the width of the chip +N at its widest text, + and the number of the tabs less one.
	TabMoreWidth float64 `json:"tabMoreWidth"`
	// MinTab is the chrome metric tab-min-w: the width under which the kept tools fold into the menu. Grab is the chrome metric
	// tab-grab-w: the width under which the active tab drops, the part of a tab that a press grabs to drag it.
	MinTab float64 `json:"minTab"`
	Grab   float64 `json:"grab"`
}

// HeadFit is the stage of a card head: Fit is strip (every tab), some (the kept tabs and the chip +N of the others), one (the active
// tab) or ham (no tab), Tools is bar, menu (⋯ with the kept tools beside it) or all (⋯ alone), Overlays is bar (the overlay toggles
// stand in the head with the lead) or menu (they fold into the ⋯ menu), and Kept is the number of the tabs that the head shows.
type HeadFit struct {
	Fit      string `json:"fit"`
	Tools    string `json:"tools"`
	Overlays string `json:"overlays"`
	Kept     int    `json:"kept"`
}

// FitHead returns the stage of a card head. The head folds in this order: the other tabs into the chip +N, then every other tab, the
// tools into the ⋯ menu beside the kept tools down to the minimum width of the title, the kept tools into the menu down to the grab
// width of the title, the overlay toggles into the menu, then the title. The first stage whose condition holds is used.
func FitHead(head Head) HeadFit {
	// The toggles stand with the lead and the head gap after them in every stage that holds them (docs/spec/plugins.md#tab-overlays).
	toggles := 0.0
	if head.OverlaysWidth > 0 {
		toggles = head.OverlaysWidth + head.Gap
	}
	stage := foldStage(head, head.Lead+toggles)
	if toggles == 0 || stage.Fit != "ham" {
		stage.Overlays = "bar"
		return stage
	}
	// The grab width of the tab and ⋯ do not fit beside the toggles, so the toggles fold into the menu before the tab drops.
	if foldStage(head, head.Lead).Fit == "ham" {
		return HeadFit{Fit: "ham", Tools: "all", Overlays: "menu"}
	}
	return HeadFit{Fit: "one", Tools: "all", Overlays: "menu", Kept: min(1, len(head.TabWidths))}
}

// foldStage returns the stage of the tabs and of the tools of a head whose elements before the tabs take lead.
func foldStage(head Head, lead float64) HeadFit {
	inner := head.Width - head.PaddingLeft - head.PaddingRight - (lead + head.Gap)
	whole, widest := 0.0, 0.0
	for _, w := range head.TabWidths {
		whole += w
		widest = math.Max(widest, w)
	}
	// float64 rounds each product before it is added, as JavaScript does; without it Go may fuse them (number.go).
	whole += float64(float64(max(0, len(head.TabWidths)-1)) * head.TabGap)
	withTools := inner - head.ToolsWidth - head.Gap
	withKept := inner - head.MoreWidth - head.KeptWidth - head.Gap
	withMore := inner - head.MoreWidth - head.Gap
	count := len(head.TabWidths)
	if withTools >= whole {
		return HeadFit{Fit: "strip", Tools: "bar", Kept: count}
	}
	// The widest tabs stand for the kept ones, so the number is the same whichever tabs the head keeps: each kept tab takes a tab gap
	// after it, the last one before the chip.
	wide := slices.Clone(head.TabWidths)
	slices.SortFunc(wide, func(a, b float64) int { return cmp.Compare(b, a) })
	sum := 0.0
	for _, w := range wide[:max(0, count-1)] {
		sum += w
	}
	for kept := count - 1; kept >= 1; kept-- {
		if sum+float64(float64(kept)*head.TabGap)+head.TabMoreWidth <= withTools {
			return HeadFit{Fit: "some", Tools: "bar", Kept: kept}
		}
		sum -= wide[kept-1]
	}
	one := min(1, count)
	switch {
	case withTools >= widest:
		return HeadFit{Fit: "one", Tools: "bar", Kept: one}
	case withKept >= math.Min(widest, head.MinTab):
		return HeadFit{Fit: "one", Tools: "menu", Kept: one}
	case withMore >= math.Min(widest, head.Grab):
		return HeadFit{Fit: "one", Tools: "all", Kept: one}
	}
	return HeadFit{Fit: "ham", Tools: "all"}
}

// HeadTab is a tab of a card head for TabRow: its id and its activity, empty without one (docs/spec/activity.md).
type HeadTab struct {
	ID       string `json:"id"`
	Activity string `json:"activity"`
}

// TabMore is the chip +N of a head in the stage some: Count is the number of the folded tabs, and Alert is true while a folded tab
// needs the person (activity attention).
type TabMore struct {
	Count int  `json:"count"`
	Alert bool `json:"alert"`
}

// TabsShown is the row of a card head: Shown holds the ids of the tabs that the head draws in their order, and More the chip of the
// others in the stage some, nil in every other stage.
type TabsShown struct {
	Shown []string `json:"shown"`
	More  *TabMore `json:"more"`
}

// TabRow returns the tabs that a head of the stage fit with kept shown tabs draws, as packages/workbench/head-fit.js tabRow does: the
// first kept tabs, or the first kept - 1 and the active tab when it is not among them, in their order, and no tab in the stage ham.
func TabRow(tabs []HeadTab, active, fit string, kept int) TabsShown {
	at := slices.IndexFunc(tabs, func(tab HeadTab) bool { return tab.ID == active })
	shown := make([]string, 0, kept)
	drawn := make(map[string]bool, kept)
	for index, tab := range tabs {
		// An active tab among the first kept ones keeps them as they are; otherwise it takes the place of the last one.
		if kept > 0 && ((at < kept && index < kept) || (at >= kept && (index < kept-1 || index == at))) {
			shown = append(shown, tab.ID)
			drawn[tab.ID] = true
		}
	}
	if fit != "some" {
		return TabsShown{Shown: shown}
	}
	more := &TabMore{}
	for _, tab := range tabs {
		if !drawn[tab.ID] {
			more.Count++
			more.Alert = more.Alert || tab.Activity == "attention"
		}
	}
	return TabsShown{Shown: shown, More: more}
}

// StripBox is the drawn box of a tab in its strip: its left edge and its width.
type StripBox struct {
	Left  float64 `json:"left"`
	Width float64 `json:"width"`
}

// StripTab is a tab of a tab strip: its id and its drawn box, nil for a tab that the chip +N folds.
type StripTab struct {
	ID    string    `json:"id"`
	Drawn *StripBox `json:"drawn"`
}

// StripIndex is the index in the tab list at which a tab dropped at the point x of a tab strip joins it, as
// packages/workbench/head-fit.js stripIndex reads it (docs/spec/groups.md#target-search): the place of the first drawn tab, the moving
// tab left out, whose middle lies at or after x, or the end of the list when no drawn tab does, so a point after the drawn tabs places
// the tab after the folded tabs as well.
func StripIndex(tabs []StripTab, tab string, x float64) int {
	index := 0
	for _, other := range tabs {
		if other.ID == tab {
			continue
		}
		if other.Drawn != nil && other.Drawn.Left+other.Drawn.Width/2 >= x {
			return index
		}
		index++
	}
	return index
}
