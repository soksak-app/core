package workbench

import (
	"encoding/json"
	"fmt"
	"slices"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// TabAction is an action that a plugin puts on the tabs of the plugins of a category, as tabActions of plugin.json declares it
// (docs/spec/plugins.md#tab-actions). The readers of the manifest have checked its form.
type TabAction struct {
	ID    string `json:"id"`
	Label string `json:"label"`
	On    struct {
		Category string `json:"category"`
		// Apps are the program names whose tabs the action matches, and nil for every tab of the category.
		Apps []string `json:"apps"`
	} `json:"on"`
	Open struct {
		// Params maps each tab parameter to "$tab", which stands for the id of the tab that the action is on.
		Params map[string]string `json:"params"`
	} `json:"open"`
}

// tabActionStatus is an action of a tab as core.grid reports it and as the tab draws it.
type tabActionStatus struct {
	Action string `json:"action"`
	Label  string `json:"label"`
}

// tabActionParam is the params of core.tab.action and of the button of an action.
type tabActionParam struct {
	Tab    string `json:"tab"`
	Action string `json:"action"`
}

// tabActions returns the actions of tab: the actions of the loaded plugins whose category the plugin of the tab lists and whose apps,
// when declared, hold the app of the program state of the tab, in the order of the plugin ids and of each list. A tab without one has
// an empty list, so core.grid reports [].
func (s *Shell) tabActions(tab layout.Tab) []tabActionStatus {
	actions := []tabActionStatus{}
	owner := s.loadedPlugin(tab.Plugin)
	if owner == nil {
		return actions
	}
	// s.plugins is sorted by id (readLoadedPlugins), so the actions follow the order of the plugin ids.
	for _, plugin := range s.plugins {
		for _, action := range plugin.TabActions {
			if s.tabActionMatches(action, owner, tab.ID) {
				actions = append(actions, tabActionStatus{Action: plugin.ID + "." + action.ID, Label: action.Label})
			}
		}
	}
	return actions
}

// tabActionMatches tells whether action matches the tab id of the plugin owner: owner lists the category of the action, and the
// program state of the tab has an app that the action lists, unless it lists none.
func (s *Shell) tabActionMatches(action TabAction, owner *LoadedPlugin, id string) bool {
	if !slices.Contains(owner.Categories, action.On.Category) {
		return false
	}
	if action.On.Apps == nil {
		return true
	}
	program := s.activity.Programs()[id]
	return program != nil && program.App != nil && slices.Contains(action.On.Apps, *program.App)
}

// registerTabActions registers core.tab.action, which opens the tab of the declaring plugin of an action in the card of the tab
// (docs/spec/plugins.md#tab-actions).
func (s *Shell) registerTabActions() {
	command(s, "core.tab.action", func(value tabActionParam) (any, error) {
		if err := s.requirePlane(); err != nil {
			return nil, err
		}
		return s.runTabAction(value)
	})
}

// runTabAction runs the action of value on its tab: the tab is named as core.layout.select names it, and an action that does not
// match the tab is refused with the resolved id of the tab.
func (s *Shell) runTabAction(value tabActionParam) (map[string]string, error) {
	card, id, err := s.layoutTab(value.Tab)
	if err != nil {
		return nil, err
	}
	tab, err := s.tabOf(id)
	if err != nil {
		return nil, err
	}
	refused := fmt.Errorf("tab action %s does not match tab %s", value.Action, id)
	if !slices.ContainsFunc(s.tabActions(tab), func(shown tabActionStatus) bool { return shown.Action == value.Action }) {
		return nil, refused
	}
	for _, plugin := range s.plugins {
		for _, action := range plugin.TabActions {
			if plugin.ID+"."+action.ID != value.Action {
				continue
			}
			params := map[string]string{}
			// The readers of the manifest checked that each value is "$tab", which stands for the id of the tab.
			for name := range action.Open.Params {
				params[name] = id
			}
			raw, err := json.Marshal(params)
			if err != nil {
				return nil, err
			}
			pluginID := plugin.ID
			return s.layoutOpenWithSession(layoutOpenParam{Card: card, Plugin: &pluginID, Params: raw})
		}
	}
	return nil, refused
}

// tabActionsWidth is the width that the buttons of actions take in a tab: each label at the size of the tab text, its padding and
// the gap before it.
func (s *Shell) tabActionsWidth(c *ui.Context, actions []tabActionStatus, size float32) float32 {
	var width float32
	for _, action := range actions {
		width += s.tabActionWidth(c, action, size) + s.metrics.tabGap
	}
	return width
}

// tabActionWidth is the width of the button of action: its label at size and the padding of the close button on each side.
func (s *Shell) tabActionWidth(c *ui.Context, action tabActionStatus, size float32) float32 {
	return spanWidth(c, ui.Span{Text: action.Label, Size: size, Font: s.fontFamily()}) + 2*s.metrics.tabXPad
}

// drawTabActions draws the buttons of the actions of tab in their order before its close button, which stands right at the padding of
// the tab: each takes the size, padding and opacity of the close button and runs core.tab.action.
func (s *Shell) drawTabActions(c *ui.Context, tab layout.Tab, actions []tabActionStatus, size, line float32, color ui.Color) {
	m := s.metrics
	// The right edge of each button, counted from the right edge of the tab: the last button stands before the close button.
	rights := make([]float32, len(actions))
	right := m.tabPadX + spanWidth(c, ui.Span{Text: tabCloseMark, Size: size, Font: s.fontFamily()}) + 2*m.tabXPad + m.tabGap
	for i := len(actions) - 1; i >= 0; i-- {
		rights[i] = right
		right += s.tabActionWidth(c, actions[i], size) + m.tabGap
	}
	for i, action := range actions {
		button := s.binder.Press(c, "core.tab.action", "core.tab.action", tab.ID+"/"+action.Action, tabActionParam{Tab: tab.ID, Action: action.Action})
		button.Absolute().Top(m.tabPadY + (line-lineBox(size, m.lineHeightTight))/2).Right(rights[i]).PaddingX(m.tabXPad).Radius(s.radiusSmall()).
			Label(action.Label).Tooltip(action.Label)
		// A hovered button is opaque; it takes no hover background, since the error color belongs to the close button and the errors.
		if !button.Hovered() {
			button.Opacity(m.tabXOpacity)
		}
		button.Children(func() {
			s.tabActionText(c, action.Label, size, color)
		})
	}
}
