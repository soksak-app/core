package workbench

import (
	"encoding/json"
	"fmt"
	"slices"
	"strings"
	"unicode/utf8"

	"github.com/egoist/mygo/ui"
)

// CardBadge is the badge on the head of a content card that core.grid reports: its text and its tone.
type CardBadge struct {
	Text string `json:"text"`
	Tone string `json:"tone"`
}

// cardBadge is a badge that the owner of a group put on a member card, with the group and the owner that hold it.
type cardBadge struct {
	CardBadge
	group, owner string
}

// badgeTextLimit is the most characters of the text of a card badge, Unicode scalar values (docs/spec/groups.md#owned-groups).
const badgeTextLimit = 12

// badgeText returns the text of a card badge that raw gives: a string with the white space at both ends removed, which holds 1 to
// badgeTextLimit characters; another value is refused with badge text must be 1 to 12 characters (docs/spec/groups.md#owned-groups).
func badgeText(raw json.RawMessage) (string, error) {
	refused := fmt.Errorf("badge text must be 1 to %d characters", badgeTextLimit)
	var text string
	if err := json.Unmarshal(raw, &text); err != nil {
		return "", refused
	}
	text = strings.TrimSpace(text)
	if count := utf8.RuneCountInString(text); count < 1 || count > badgeTextLimit {
		return "", refused
	}
	return text, nil
}

// cardBadgeParam is the parameter of core.card.badge; Text and Tone stay raw, so a value of another type is refused by its own message.
type cardBadgeParam struct {
	Card string          `json:"card"`
	Text json.RawMessage `json:"text"`
	Tone json.RawMessage `json:"tone"`
}

// ownerOfCard returns the nearest owned group of the card id and its owner tab, or "" and "" for a card in no owned group.
func (s *Shell) ownerOfCard(id string) (string, string) {
	path := s.planes.Groups(id)
	for k := len(path) - 1; k >= 0; k-- {
		if owner := s.GroupOwner(path[k]); owner != "" {
			return path[k], owner
		}
	}
	return "", ""
}

// CardBadgeOf returns the badge on the head of the content card id, or nil. A badge holds while the card stays in the group whose owner
// put it and that owner holds the group; otherwise the card leaves it (docs/spec/groups.md#owned-groups).
func (s *Shell) CardBadgeOf(id string) *CardBadge {
	put, held := s.badges[id]
	if !held || s.planes == nil {
		return nil
	}
	if group, owner := s.ownerOfCard(id); group != put.group || owner != put.owner {
		delete(s.badges, id)
		return nil
	}
	return &put.CardBadge
}

// setCardBadge runs core.card.badge: it puts the badge on the head of a member card of an owned group, or removes it with null text. Only
// the owner tab of the nearest owned group of the card, as the caller, may (docs/spec/groups.md#owned-groups).
func (s *Shell) setCardBadge(value cardBadgeParam, caller json.RawMessage) error {
	if err := s.paneCard(value.Card); err != nil {
		return err
	}
	group, owner := s.ownerOfCard(value.Card)
	if group == "" {
		return fmt.Errorf("card %s is in no owned group", value.Card)
	}
	var from struct {
		Kind    string `json:"kind"`
		Surface string `json:"surface"`
	}
	if err := json.Unmarshal(caller, &from); err != nil {
		return fmt.Errorf("core.card.badge: the caller does not decode: %w", err)
	}
	if from.Kind != "surface" || from.Surface != owner {
		return fmt.Errorf("card %s belongs to the group %s of %s; only its owner changes it", value.Card, group, owner)
	}
	before := s.CardBadgeOf(value.Card)
	if strings.TrimSpace(string(value.Text)) == "null" {
		delete(s.badges, value.Card)
	} else {
		text, err := badgeText(value.Text)
		if err != nil {
			return err
		}
		// default: a badge without a tone takes the accent tone.
		tone := "acc"
		if len(value.Tone) > 0 {
			if err := json.Unmarshal(value.Tone, &tone); err != nil || !slices.Contains(badgeTones, tone) {
				return fmt.Errorf("badge tone must be ok, warn, err, acc or neutral")
			}
		}
		if s.badges == nil {
			s.badges = map[string]cardBadge{}
		}
		s.badges[value.Card] = cardBadge{CardBadge: CardBadge{Text: text, Tone: tone}, group: group, owner: owner}
	}
	if after := s.CardBadgeOf(value.Card); (before == nil) != (after == nil) || (before != nil && *before != *after) {
		s.options.Invalidate()
	}
	return nil
}

// registerCardBadge registers core.card.badge as a later command, so that it reads its caller.
func (s *Shell) registerCardBadge() {
	later(s, "core.card.badge", func(value cardBadgeParam, answer func(any, error)) {
		answer(nil, s.setCardBadge(value, s.registry.Caller()))
	})
}

// badgeWidth is the width of the badge of the card id on its head, 0 without one: the text at set-text-xs in weight 600 and set-badge-pad
// at each side, as drawBadge draws it.
func (s *Shell) badgeWidth(c *ui.Context, id string) float32 {
	badge := s.CardBadgeOf(id)
	if badge == nil {
		return 0
	}
	pane := s.readSettingsPane()
	return spanWidth(c, ui.Span{Text: badge.Text, Size: pane.textXs, Weight: 600}) + 2*pane.badgePadX
}

// drawCardBadge draws the badge of the card id at the end of its head, after the tabs and before the tools.
func (s *Shell) drawCardBadge(c *ui.Context, id string) {
	badge := s.CardBadgeOf(id)
	if badge == nil {
		return
	}
	s.drawBadge(c, ui.Box(c.Key("card-badge-"+id)), badge.Text, badge.Tone, "", s.readSettingsPane())
}
