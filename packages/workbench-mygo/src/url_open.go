package workbench

import (
	"encoding/json"
	"fmt"
	"net/url"
	"strings"
	"unicode"
)

// core.url.open opens a web address in a web plugin of the window of its caller (docs/spec/cli.md#opening-an-address), as a modal or a
// tab that its target chooses.

// urlMaxLength is the longest address that core.url.open takes.
const urlMaxLength = 8192

// callerCard names the card of the caller in a parsed place.
const callerCard = "caller"

// URLPlace is a place of a target: the card, callerCard for the card of the caller, and the side, nil for none.
type URLPlace struct {
	Card string  `json:"card"`
	Side *string `json:"side"`
}

// URLTarget is a parsed target of core.url.open: where is modal or tab, place is where the tab goes or the place of the modal, and
// plugin is the web plugin that the target names, nil for none.
type URLTarget struct {
	Where  string   `json:"where"`
	Place  URLPlace `json:"place"`
	Plugin *string  `json:"plugin"`
}

// CheckURL refuses an address that is not one absolute http or https address of at most 8192 characters with a host, without a space
// or a control character.
func CheckURL(address string) error {
	refused := fmt.Errorf("%s is not an http or https address", address)
	if address == "" || len([]rune(address)) > urlMaxLength || strings.IndexFunc(address, func(r rune) bool { return unicode.IsSpace(r) || unicode.IsControl(r) }) >= 0 {
		return refused
	}
	parsed, err := url.Parse(address)
	if err != nil {
		return refused
	}
	if scheme := strings.ToLower(parsed.Scheme); scheme != "http" && scheme != "https" || parsed.Opaque != "" || parsed.Host == "" || parsed.Hostname() == "" {
		return refused
	}
	return nil
}

// urlSides are the sides of a split place.
var urlSides = []string{"right", "left", "bottom", "top"}

// parsePlace parses one place, tab, card:<id> or split:<side>, and returns the reason of a refusal.
func parsePlace(part string) (URLPlace, string) {
	switch {
	case part == "tab":
		return URLPlace{Card: callerCard}, ""
	case strings.HasPrefix(part, "card:") && len(part) > len("card:"):
		return URLPlace{Card: strings.TrimPrefix(part, "card:")}, ""
	case strings.HasPrefix(part, "split:"):
		side := strings.TrimPrefix(part, "split:")
		for _, known := range urlSides {
			if side == known {
				return URLPlace{Card: callerCard, Side: &side}, ""
			}
		}
		return URLPlace{}, side + " is not right, left, bottom or top"
	}
	return URLPlace{}, part + " is not modal, tab, card:<id> or split:<side>"
}

// ParseURLTarget parses a target of core.url.open by its grammar; an empty target is modal. A refusal is target <value>: <reason>.
func ParseURLTarget(text string) (URLTarget, error) {
	right := "right"
	if text == "" {
		return URLTarget{Where: "modal", Place: URLPlace{Card: callerCard, Side: &right}}, nil
	}
	refuse := func(reason string) (URLTarget, error) { return URLTarget{}, fmt.Errorf("target %s: %s", text, reason) }
	parts := strings.Split(text, ",")
	var target URLTarget
	if parts[0] == "modal" {
		target = URLTarget{Where: "modal", Place: URLPlace{Card: callerCard, Side: &right}}
	} else {
		place, reason := parsePlace(parts[0])
		if reason != "" {
			return refuse(reason)
		}
		target = URLTarget{Where: "tab", Place: place}
	}
	given := map[string]bool{}
	for _, part := range parts[1:] {
		// default: a part without = names an option without a value, which the check below refuses by its text.
		name, value, _ := strings.Cut(part, "=")
		badOption := "option " + part + " is not tab=<place> or plugin=<id>"
		if !strings.Contains(part, "=") || name != "tab" && name != "plugin" {
			return refuse(badOption)
		}
		if given[name] {
			return refuse("option " + name + " is given twice")
		}
		given[name] = true
		switch name {
		case "plugin":
			if value == "" {
				return refuse(badOption)
			}
			plugin := value
			target.Plugin = &plugin
		case "tab":
			if value != "tab" && !strings.HasPrefix(value, "card:") && !strings.HasPrefix(value, "split:") {
				return refuse(badOption)
			}
			place, reason := parsePlace(value)
			if reason != "" {
				return refuse(reason)
			}
			if target.Where != "modal" {
				return refuse("tab= applies to modal only")
			}
			target.Place = place
		}
	}
	return target, nil
}

type urlOpenParam struct {
	URL    string `json:"url"`
	Target string `json:"target"`
}

// webPlugin chooses the web plugin of the window: the one that core.plugin-categories lists, or the listed plugin that named names.
func (s *Shell) webPlugin(named *string) (string, error) {
	listed := categoryStatus(s.plugins)["web"]
	ids := make([]string, 0, len(listed))
	for _, plugin := range listed {
		ids = append(ids, plugin.ID)
	}
	switch {
	case named != nil:
		for _, id := range ids {
			if id == *named {
				return id, nil
			}
		}
		return "", fmt.Errorf("plugin %s is not a web plugin of the window", *named)
	case len(ids) == 0:
		return "", fmt.Errorf("the window has no web plugin")
	case len(ids) > 1:
		return "", fmt.Errorf("the window has the web plugins %s; name one with plugin=<id>", strings.Join(ids, ", "))
	}
	return ids[0], nil
}

// callerCardOf returns the card of the caller: the card that holds the tab of its surface, or the tab that its tab overlay covers, and
// the focused card for a caller without one.
func (s *Shell) callerCardOf(surface string) (string, error) {
	tab := s.tabOfSurface(surface)
	// A tab overlay overlay/<tab>/<overlay> stands in the card of the tab that it covers.
	if rest, ok := strings.CutPrefix(surface, "overlay/"); ok {
		if end := strings.Index(rest, "/"); end > 0 {
			tab = rest[:end]
		}
	}
	if surface != "" {
		if card := s.cardOfTab(tab); card != "" && !isPlace(card) {
			return card, nil
		}
	}
	return s.layoutCard(currentTarget)
}

// openURL serves core.url.open for the caller.
func (s *Shell) openURL(value urlOpenParam, caller json.RawMessage) (any, error) {
	if err := CheckURL(value.URL); err != nil {
		return nil, err
	}
	var from struct {
		Kind    string `json:"kind"`
		Surface string `json:"surface"`
	}
	if json.Unmarshal(caller, &from) != nil || from.Kind != "surface" && from.Kind != "core" {
		return nil, fmt.Errorf("core.url.open opens an address for a surface or for core; the caller is outside every surface")
	}
	target, err := ParseURLTarget(value.Target)
	if err != nil {
		return nil, err
	}
	plugin, err := s.webPlugin(target.Plugin)
	if err != nil {
		return nil, err
	}
	card := target.Place.Card
	if card == callerCard {
		if card, err = s.callerCardOf(from.Surface); err != nil {
			return nil, err
		}
	}
	params, err := json.Marshal(map[string]string{"url": value.URL})
	if err != nil {
		return nil, err
	}
	open := layoutOpenParam{Card: card, Plugin: &plugin, Params: params, Side: target.Place.Side}
	if target.Place.Side != nil {
		neighbour := true
		open.Neighbour = &neighbour
	}
	var opened map[string]any
	if target.Where == "modal" {
		modal := "modal"
		open.Presentation = &modal
		result, err := s.openModal(open, caller)
		if err != nil {
			return nil, err
		}
		opened = result.(map[string]any)
	} else {
		result, err := s.openLayoutTab(open)
		if err != nil {
			return nil, err
		}
		opened = map[string]any{"card": result["card"], "tab": result["tab"]}
	}
	return map[string]any{"target": target.Where, "plugin": plugin, "card": opened["card"], "tab": opened["tab"]}, nil
}

// registerURLOpen registers core.url.open, which acts for its caller.
func (s *Shell) registerURLOpen() {
	s.registry.CommandLater("core.url.open", func(raw json.RawMessage, answer func(any, error)) {
		caller := s.registry.Caller()
		value, err := params[urlOpenParam](raw)
		if err != nil {
			answer(nil, fmt.Errorf("core.url.open: %w", err))
			return
		}
		if err := s.requirePlane(); err != nil {
			answer(nil, err)
			return
		}
		answer(s.openURL(value, caller))
	})
}
