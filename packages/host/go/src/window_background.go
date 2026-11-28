package host

import (
	"encoding/json"
	"errors"
	"fmt"
	"strings"
)

// windowBackground returns the bg1 token of the stored theme and mode of the snapshot, from the embedded declaration. A stored
// setting that is absent takes its declared default (settings.defaults). A stored theme that the declaration does not hold, a mode
// other than dark or light, and a theme without bg1 are errors, and no colour is substituted for them.
func windowBackground(snapshot any) (string, error) {
	record, ok := snapshot.(Record)
	if !ok {
		return "", fmt.Errorf("the workspace snapshot is %T, not a record", snapshot)
	}
	common, ok := record["common"].(Record)
	if !ok {
		return "", errors.New("the workspace snapshot has no common settings")
	}
	var declaration struct {
		Settings struct {
			Defaults Record `json:"defaults"`
		} `json:"settings"`
		Themes []struct {
			Name  string            `json:"name"`
			Dark  map[string]string `json:"dark"`
			Light map[string]string `json:"light"`
		} `json:"themes"`
	}
	if err := json.Unmarshal(workbenchDeclaration, &declaration); err != nil {
		return "", fmt.Errorf("workbench.json: %w", err)
	}
	name, err := storedSetting(common, declaration.Settings.Defaults, "theme")
	if err != nil {
		return "", err
	}
	mode, err := storedSetting(common, declaration.Settings.Defaults, "mode")
	if err != nil {
		return "", err
	}
	for _, theme := range declaration.Themes {
		if theme.Name != name {
			continue
		}
		var palette map[string]string
		switch mode {
		case "dark":
			palette = theme.Dark
		case "light":
			palette = theme.Light
		default:
			return "", fmt.Errorf("common setting mode %q is neither dark nor light", mode)
		}
		background, ok := palette["bg1"]
		if !ok || background == "" {
			return "", fmt.Errorf("workbench.json theme %s declares no bg1 for mode %s", name, mode)
		}
		if err := CheckHexColour(background); err != nil {
			return "", err
		}
		return background, nil
	}
	return "", fmt.Errorf("common setting theme %q is not a theme of workbench.json", name)
}

// CheckHexColour refuses a colour that is not of the form #rrggbb. Every window port calls it before the window changes (the Frontend
// port of each language host library). The messages are those of parse_hex in the Rust host, so both hosts name the same value the
// same way (host parity).
func CheckHexColour(text string) error {
	digits, ok := strings.CutPrefix(text, "#")
	if !ok || len(digits) != 6 {
		return fmt.Errorf("colour %q is not of the form #rrggbb", text)
	}
	for i := range len(digits) {
		c := digits[i]
		if !('0' <= c && c <= '9' || 'a' <= c && c <= 'f' || 'A' <= c && c <= 'F') {
			return fmt.Errorf("colour %q: invalid digit found in string", text)
		}
	}
	return nil
}

// storedSetting returns the string value of a common setting, or its declared default when the setting is absent.
func storedSetting(common, defaults Record, key string) (string, error) {
	value, ok := common[key]
	if !ok {
		value, ok = defaults[key]
		if !ok {
			return "", fmt.Errorf("workbench.json declares no default for %s", key)
		}
	}
	text, ok := value.(string)
	if !ok {
		return "", fmt.Errorf("common setting %s must be a string, not %T", key, value)
	}
	return text, nil
}

// windowStart is the workspace snapshot that a window reads before its creation, the window background of its stored theme and
// the error of the read or of the background (docs/spec/host-contract.md#contract-cases).
type windowStart struct {
	snapshot   any
	background string
	err        error
}

// startSnapshot returns the workspace snapshot of a start of the window. The first start takes the snapshot that the window read
// before it was created and clears it, so the window and its page share one reading; each later start reads the snapshot again.
func (s *Surfaces) startSnapshot(h *Host) (any, error) {
	s.mu.Lock()
	start := s.firstStart
	s.firstStart = nil
	s.mu.Unlock()
	if start != nil {
		return start.snapshot, start.err
	}
	return h.runWorkspace(WorkspaceRequest{Kind: "snapshot"})
}

// readWindowStart reads the workspace snapshot once before a window is created and resolves the background of the stored theme from
// it. A failed read leaves the window without a background colour and carries the error to the start document; a failed resolution
// does the same, and keeps the snapshot.
func (h *Host) readWindowStart() windowStart {
	snapshot, err := h.runWorkspace(WorkspaceRequest{Kind: "snapshot"})
	if err != nil {
		return windowStart{err: err}
	}
	background, err := windowBackground(snapshot)
	if err != nil {
		return windowStart{snapshot: snapshot, err: err}
	}
	return windowStart{snapshot: snapshot, background: background}
}
