package workbench

import (
	"bytes"
	"encoding/json"
	"fmt"
	"slices"
	"strings"
	"unicode/utf8"

	"github.com/egoist/mygo/ui"
)

// The choices of an owned group (docs/spec/groups.md#owned-groups): the owner offers the arrangements of its members in the header of its
// group with core.group.choices, the header draws them as the Segmented of the component kit, and a press of a segment runs
// core.group.choice, which asks the owner through the event group-choice and stores nothing.

// groupChoicesParam is the parameter of core.group.choices; Choices and Choice stay raw, so a value of another form is refused by its
// own message.
type groupChoicesParam struct {
	Group   string          `json:"group"`
	Choices json.RawMessage `json:"choices"`
	Choice  json.RawMessage `json:"choice"`
}

// groupChoiceParam is the parameter of core.group.choice.
type groupChoiceParam struct {
	Group  string          `json:"group"`
	Choice json.RawMessage `json:"choice"`
}

// choiceText is the JSON text of a raw value, the form of a value in a refusal of the choices of a group; an absent value is undefined, as
// JSON.stringify of the page writes it.
func choiceText(raw json.RawMessage) string {
	if len(raw) == 0 {
		return "undefined"
	}
	var compact bytes.Buffer
	if json.Compact(&compact, raw) != nil {
		return string(raw)
	}
	return compact.String()
}

// isNull tells whether a raw value is the JSON null.
func isNull(raw json.RawMessage) bool {
	return strings.TrimSpace(string(raw)) == "null"
}

// isGroupName tells whether a text is a group name as stored: 1 to 40 characters without white space at either end.
func isGroupName(text string) bool {
	count := utf8.RuneCountInString(text)
	return count >= 1 && count <= 40 && strings.TrimSpace(text) == text
}

// ownedGroup returns the members of the owner of the group card id of the shown space: an identifier that names no group card is refused
// with the texts of the group commands, and a group of the person with `group <id> has no owner`.
func (s *Shell) ownedGroup(id string) (map[string]json.RawMessage, error) {
	if err := s.groupCard(id); err != nil {
		return nil, err
	}
	if !s.isGroup(id) {
		return nil, fmt.Errorf("card %s is not a group", id)
	}
	if s.GroupOwner(id) == "" {
		return nil, fmt.Errorf("group %s has no owner", id)
	}
	return s.planes.Owned()[id], nil
}

// storedChoices returns the choices and the choice that the members of the owner of a group store, or nil for a group without choices.
func storedChoices(owned map[string]json.RawMessage) ([]string, string) {
	var choices []string
	var choice string
	// The reader of the stored layout accepted only a list of names and one of them.
	if json.Unmarshal(owned["choices"], &choices) != nil || json.Unmarshal(owned["choice"], &choice) != nil {
		return nil, ""
	}
	return choices, choice
}

// setGroupChoices runs core.group.choices: it stores the choices and the choice of the group card in the data of its box, or removes both
// with choices null. Only the owner tab, as the caller, may; values equal to the stored ones write nothing.
func (s *Shell) setGroupChoices(value groupChoicesParam, caller json.RawMessage) error {
	owned, err := s.ownedGroup(value.Group)
	if err != nil {
		return err
	}
	owner := s.GroupOwner(value.Group)
	var from struct {
		Kind    string `json:"kind"`
		Surface string `json:"surface"`
	}
	// default: a caller that is no surface, or none, is no owner.
	if json.Unmarshal(caller, &from) != nil {
		from.Kind = ""
	}
	if from.Kind != "surface" || from.Surface != owner {
		return fmt.Errorf("group %s belongs to %s; only its owner changes it", value.Group, owner)
	}
	var choices []string
	if !isNull(value.Choices) {
		named := json.Unmarshal(value.Choices, &choices) == nil && len(choices) >= 2
		for k, name := range choices {
			named = named && isGroupName(name) && !slices.Contains(choices[:k], name)
		}
		if !named {
			return fmt.Errorf("choices must be two or more different names of 1 to 40 characters")
		}
	}
	var choice string
	held := len(value.Choice) == 0 || isNull(value.Choice)
	if choices != nil {
		held = json.Unmarshal(value.Choice, &choice) == nil && slices.Contains(choices, choice)
	}
	if !held {
		return fmt.Errorf("choice %s is not one of the choices", choiceText(value.Choice))
	}
	next := map[string]json.RawMessage{}
	for key, member := range owned {
		if key != "choices" && key != "choice" {
			next[key] = member
		}
	}
	if choices != nil {
		texts, err := json.Marshal(choices)
		if err != nil {
			return fmt.Errorf("core.group.choices: the choices do not encode: %w", err)
		}
		text, err := json.Marshal(choice)
		if err != nil {
			return fmt.Errorf("core.group.choices: the choice does not encode: %w", err)
		}
		next["choices"], next["choice"] = texts, text
	}
	// json.Marshal writes the keys in order and compacts each member, so equal members have equal texts.
	before, err := json.Marshal(owned)
	if err != nil {
		return fmt.Errorf("core.group.choices: the stored members do not encode: %w", err)
	}
	after, err := json.Marshal(next)
	if err != nil {
		return fmt.Errorf("core.group.choices: the members do not encode: %w", err)
	}
	if bytes.Equal(before, after) {
		return nil
	}
	s.planes.SetOwned(value.Group, next)
	s.settle()
	return nil
}

// chooseGroupChoice runs core.group.choice: it asks the owner of the group card for the arrangement choice, one of the choices of its
// header, and stores nothing. It sends the event group-choice {group, choice} to the view of the owner tab when that view subscribed to
// it, and a choice equal to the stored one sends nothing.
func (s *Shell) chooseGroupChoice(value groupChoiceParam) error {
	owned, err := s.ownedGroup(value.Group)
	if err != nil {
		return err
	}
	if _, offered := owned["choices"]; !offered {
		return fmt.Errorf("group %s offers no choices", value.Group)
	}
	choices, stored := storedChoices(owned)
	var choice string
	if json.Unmarshal(value.Choice, &choice) != nil || !slices.Contains(choices, choice) {
		return fmt.Errorf("choice %s is not one of the choices", choiceText(value.Choice))
	}
	if choice == stored {
		return nil
	}
	owner := s.GroupOwner(value.Group)
	if view := s.surfaces.views[owner]; view != nil && view.events["group-choice"] {
		s.pushView(owner, view, "group-choice", map[string]string{"group": value.Group, "choice": choice})
	}
	return nil
}

// registerGroupChoices registers core.group.choices as a later command, so that it reads its caller, and core.group.choice.
func (s *Shell) registerGroupChoices() {
	later(s, "core.group.choices", func(value groupChoicesParam, answer func(any, error)) {
		answer(nil, s.setGroupChoices(value, s.registry.Caller()))
	})
	command(s, "core.group.choice", func(value groupChoiceParam) (any, error) {
		return nil, s.chooseGroupChoice(value)
	})
}

// drawGroupChoices draws the choices of the header of the group card id when its owner offers them: the Segmented of the component kit,
// the element core.group.choices of the accessible name 배치, with one segment core.group.choice per choice in their order, the stored
// choice pressed, whose press runs core.group.choice (docs/spec/groups.md#owned-groups).
func (s *Shell) drawGroupChoices(c *ui.Context, id string) {
	choices, stored := storedChoices(s.planes.Owned()[id])
	if choices == nil {
		return
	}
	options := make([]RadioChoice, 0, len(choices))
	for _, choice := range choices {
		options = append(options, RadioChoice{Value: choice, Text: choice})
	}
	// The choices are the generated Segmented of the spec, as gpuikit draws them with ControlsSegmented.
	s.controlsSegmented(c, "core.group.choices", "core.group.choice", "배치", id, options, &stored, false, "core.group.choice",
		func(value string) map[string]any { return map[string]any{"group": id, "choice": value} })
}

// groupChoicesWidth is the width of the choices that drawGroupChoices draws in the header of the group card id, 0 for a group that offers
// none: the border and the padding of the box, each segment with its label, in the weight weight-strong for the stored choice, and its side
// padding, and the padding between the segments. The header fit counts it with the elements that lead the name
// (docs/spec/groups.md#owned-groups).
func (s *Shell) groupChoicesWidth(c *ui.Context, id string) float32 {
	choices, stored := storedChoices(s.planes.Owned()[id])
	if choices == nil {
		return 0
	}
	// The metrics, the font and the weights are those that controlsSegmented draws the box and its segments with.
	size, family := s.metrics.setTextSm, s.options.Declared.ChromeValue("ui-font")
	width := 2*s.palette.BorderWidth + 2*s.metrics.setSegPad + float32(len(choices)-1)*s.metrics.setSegPad
	for _, choice := range choices {
		span := ui.Span{Text: choice, Size: size, Font: family}
		if choice == stored {
			span.Weight = s.weight("weight-strong")
		}
		width += spanWidth(c, span) + 2*s.metrics.setSegBPad
	}
	return width
}
