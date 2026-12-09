package layout

import "math"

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
	// ChoicesWidth is the width of the choices of an owned group in its header, and 0 for a head without them
	// (docs/spec/groups.md#owned-groups).
	ChoicesWidth float64 `json:"choicesWidth"`
	// ToolsWidth is the width of the tools, MoreWidth is the width of the ⋯ button that holds them in the menu stage, and KeptWidth is
	// the width of the tools that the menu stage keeps beside ⋯ with their gaps: the fullscreen toggle and the leader mark.
	ToolsWidth float64 `json:"toolsWidth"`
	MoreWidth  float64 `json:"moreWidth"`
	KeptWidth  float64 `json:"keptWidth"`
	// TabWidths are the widths of the tabs and TabGap is the gap between them. The stage takes the widest tab in place of the active
	// tab, so it is the same whichever tab is active (docs/spec/example-model.md#card-tabs).
	TabWidths []float64 `json:"tabWidths"`
	TabGap    float64   `json:"tabGap"`
	// Peek is the chrome metric tab-peek-w: the spare width beside the active tab that keeps every tab. MinTab is the chrome metric
	// tab-min-w: the width under which the kept tools fold into the menu. Grab is the chrome metric tab-grab-w: the width under which
	// the active tab drops, the part of a tab that a press grabs to drag it.
	Peek   float64 `json:"peek"`
	MinTab float64 `json:"minTab"`
	Grab   float64 `json:"grab"`
}

// HeadFit is the stage of a card head: Fit is strip (every tab), one (the active tab) or ham (no tab), Tools is bar, menu (⋯ with the
// kept tools beside it) or all (⋯ alone), and Overlays is bar (the overlay toggles stand in the head with the lead) or menu (they fold
// into the ⋯ menu).
type HeadFit struct {
	Fit      string `json:"fit"`
	Tools    string `json:"tools"`
	Overlays string `json:"overlays"`
	// Choices is bar (the choices of an owned group stand after the name with the lead) or menu (they fold into the ⋯ menu).
	Choices string `json:"choices"`
}

// FitHead returns the stage of a card head. The head folds in this order: the other tabs, the tools into the ⋯ menu beside the kept
// tools down to the minimum width of the title, the kept tools into the menu down to the grab width of the title, the overlay toggles
// into the menu, then the title. The first stage whose condition holds is used.
func FitHead(head Head) HeadFit {
	// The toggles stand with the lead and the head gap after them in every stage that holds them (docs/spec/plugins.md#tab-overlays).
	toggles := 0.0
	if head.OverlaysWidth > 0 {
		toggles = head.OverlaysWidth + head.Gap
	}
	// The choices of an owned group stand after the name with the head gap, counted with the lead (docs/spec/groups.md#owned-groups).
	choices := 0.0
	if head.ChoicesWidth > 0 {
		choices = head.ChoicesWidth + head.Gap
	}
	stage := foldStage(head, head.Lead+choices+toggles)
	if toggles == 0 && choices == 0 || stage.Fit != "ham" {
		stage.Overlays, stage.Choices = "bar", "bar"
		return stage
	}
	// The grab width of the name and ⋯ do not fit beside the choices, so the choices fold into the ⋯ menu first.
	if choices > 0 {
		if rest := foldStage(head, head.Lead+toggles); toggles == 0 || rest.Fit != "ham" {
			fit := "one"
			if rest.Fit == "ham" {
				fit = "ham"
			}
			return HeadFit{Fit: fit, Tools: "all", Overlays: "bar", Choices: "menu"}
		}
	}
	// The grab width of the tab and ⋯ do not fit beside the toggles, so the toggles fold into the menu before the tab drops.
	folded := "bar"
	if choices > 0 {
		folded = "menu"
	}
	if foldStage(head, head.Lead).Fit == "ham" {
		return HeadFit{Fit: "ham", Tools: "all", Overlays: "menu", Choices: folded}
	}
	return HeadFit{Fit: "one", Tools: "all", Overlays: "menu", Choices: folded}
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
	switch {
	case withTools >= math.Min(whole, widest+head.Peek):
		return HeadFit{Fit: "strip", Tools: "bar"}
	case withTools >= widest:
		return HeadFit{Fit: "one", Tools: "bar"}
	case withKept >= math.Min(widest, head.MinTab):
		return HeadFit{Fit: "one", Tools: "menu"}
	case withMore >= math.Min(widest, head.Grab):
		return HeadFit{Fit: "one", Tools: "all"}
	}
	return HeadFit{Fit: "ham", Tools: "all"}
}
