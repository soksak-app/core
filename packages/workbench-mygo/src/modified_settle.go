package workbench

import (
	"fmt"
	"slices"
)

// The questions about modified surfaces before an operation of the window that ends them (docs/spec/plugins.md#tab-reports): closing the
// window, quitting, removing a space or a project, applying a plugin change and closing a card. The page and gpuikit workbenches order
// the same questions (docs/spec/cases/modified-settle.json).

// SettleSpace is a space of the window for the questions: its id, whether the window shows it, its content cards and the sidebars of
// its layout in the workbench order of the window. Only the shown space holds section surfaces.
type SettleSpace struct {
	ID       string          `json:"id"`
	Shown    bool            `json:"shown"`
	Cards    []SettleCard    `json:"cards"`
	Sidebars []SettleSidebar `json:"sidebars"`
}

// SettleCard is a content card and its tabs in their order.
type SettleCard struct {
	ID   string      `json:"id"`
	Tabs []SettleTab `json:"tabs"`
}

// SettleTab is a tab and the plugin of its surface.
type SettleTab struct {
	ID     string `json:"id"`
	Plugin string `json:"plugin"`
}

// SettleSidebar is a sidebar, a window side or `<card>:<side>`, and the section surfaces of its set in their order.
type SettleSidebar struct {
	ID       string          `json:"id"`
	Sections []SettleSection `json:"sections"`
}

// SettleSection is a section surface and the plugin of its section.
type SettleSection struct {
	Surface string `json:"surface"`
	Plugin  string `json:"plugin"`
}

// ModifiedQuestion is one question: the surface, its kind (tab or section), its space, its card for a tab or its sidebar for a
// section, whether 저장하고 닫기 is offered and the error of a save that leaves the surface modified.
type ModifiedQuestion struct {
	Surface string `json:"surface"`
	Kind    string `json:"kind"`
	Space   string `json:"space"`
	Card    string `json:"card,omitempty"`
	Sidebar string `json:"sidebar,omitempty"`
	Save    bool   `json:"save"`
	// Unsaved is the error that a save shows when it leaves the surface modified, or nil without a save.
	Unsaved *string `json:"unsaved"`
}

// ModifiedSettled is the questions in the order that the window asks them and whether the operation proceeds.
type ModifiedSettled struct {
	Questions []ModifiedQuestion `json:"questions"`
	Settled   bool               `json:"settled"`
}

// UnsavedText is the error that the save command save shows when it answers and leaves its surface of kind tab or section modified.
func UnsavedText(save, kind string) string {
	return fmt.Sprintf("저장하지 못했습니다 · %s left the %s modified", save, kind)
}

// settleOffer returns whether 저장하고 닫기 is offered for a surface of kind whose plugin is plugin, and the error of its save.
func settleOffer(saves map[string]string, plugin, kind string) (bool, *string) {
	save, ok := saves[plugin]
	if !ok {
		return false, nil
	}
	text := UnsavedText(save, kind)
	return true, &text
}

// ModifiedQuestions returns the questions about the modified surfaces of spaces in the order that the window asks them, up to and with
// the question about kept, and whether the operation proceeds: the tabs of the shown space, then its section surfaces by sidebar, then
// the tabs of the other spaces in their order. saves maps each plugin that declares surface.save to its command; kept is the surface
// whose question is answered with 닫지 않기, or "" when no question is.
func ModifiedQuestions(spaces []SettleSpace, saves map[string]string, modified []string, kept string) ModifiedSettled {
	changed := map[string]bool{}
	for _, surface := range modified {
		changed[surface] = true
	}
	questions := []ModifiedQuestion{}
	tabs := func(space SettleSpace) {
		for _, card := range space.Cards {
			for _, tab := range card.Tabs {
				if changed[tab.ID] {
					save, unsaved := settleOffer(saves, tab.Plugin, "tab")
					questions = append(questions, ModifiedQuestion{Surface: tab.ID, Kind: "tab", Space: space.ID, Card: card.ID, Save: save, Unsaved: unsaved})
				}
			}
		}
	}
	shown := slices.IndexFunc(spaces, func(space SettleSpace) bool { return space.Shown })
	if shown >= 0 {
		space := spaces[shown]
		tabs(space)
		// The sidebars of the space come in the workbench order of the window, which the questions keep
		// (docs/spec/example-model.md#example-model).
		for _, sidebar := range space.Sidebars {
			for _, section := range sidebar.Sections {
				if changed[section.Surface] {
					save, unsaved := settleOffer(saves, section.Plugin, "section")
					questions = append(questions, ModifiedQuestion{Surface: section.Surface, Kind: "section", Space: space.ID, Sidebar: sidebar.ID, Save: save, Unsaved: unsaved})
				}
			}
		}
	}
	for index, space := range spaces {
		if index != shown {
			tabs(space)
		}
	}
	if kept != "" {
		if stop := slices.IndexFunc(questions, func(question ModifiedQuestion) bool { return question.Surface == kept }); stop >= 0 {
			return ModifiedSettled{Questions: questions[:stop+1], Settled: false}
		}
	}
	return ModifiedSettled{Questions: questions, Settled: true}
}
