package workbench

import (
	"embed"
	"encoding/json"
	"strings"

	"github.com/egoist/mygo/ui"
	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// The regions of the workbench on mygo (docs/spec/spec-renderer.md#regions-of-the-workbench, F2190): a region is a surface spec of core,
// drawn by the renderer of the spec surfaces and placed by the layout engine, whose state the workbench gives and whose events run
// commands of core. Its elements are elements of core.

// regionSpecs are the region trees, the copies of docs/spec/regions that scripts/generate-regions.mjs writes.
//
//go:embed regions/*.json
var regionSpecs embed.FS

// specRegion is a mounted region: its surface, the element names that it declares, the JSON of its last state with its revision, and the
// problems of its tree that a report named.
type specRegion struct {
	surface  *SpecSurface
	names    map[string]bool
	state    string
	revision int64
	reported map[string]bool
}

// region mounts the region tree name under id on its first call and gives it state; the typed texts of its fields stay over a new state.
// It returns the drawn tree.
func (s *Shell) region(id, name string, state any) ([]SpecDrawn, error) {
	host := s.specs()
	held := host.regions[id]
	if held == nil {
		spec, err := regionSpecs.ReadFile("regions/" + name + ".json")
		if err != nil {
			return nil, err
		}
		surface, err := NewSpecSurface("core", id, spec, sok.DefaultUICaps)
		if err != nil {
			return nil, err
		}
		held = &specRegion{surface: surface, names: map[string]bool{}, reported: map[string]bool{}}
		for _, element := range surface.Elements() {
			held.names[element] = true
		}
		host.regions[id] = held
	}
	given, err := json.Marshal(state)
	if err != nil {
		return nil, err
	}
	if string(given) != held.state {
		message, err := json.Marshal(map[string]any{"surface": id, "revision": held.revision + 1, "state": json.RawMessage(given), "lists": map[string]any{}})
		if err != nil {
			return nil, err
		}
		var refused error
		held.surface.Offer("ui.state", message, func(_ SpecReply, err error) { refused = err })
		held.surface.Frame()
		if refused != nil {
			return nil, refused
		}
		held.state, held.revision = string(given), held.revision+1
	}
	tree := held.surface.Tree()
	for _, problem := range held.surface.Problems() {
		if !held.reported[problem] && s.options.Report != nil {
			held.reported[problem] = true
			s.options.Report(problem)
		}
	}
	return tree, nil
}

// drawRegion draws the mounted region id at the width of its place and the height of its content.
func (s *Shell) drawRegion(c *ui.Context, id string) {
	held := s.specs().regions[id]
	if held == nil {
		return // A region whose state failed is reported where the state is given and draws nothing.
	}
	s.drawSpecTree(c, id, held.surface, true)
}

// regionControls adds the elements of a region tree to the status of the settings tab, in the order of the tree: each with its row as its
// key, its text, the command of its event and the value that it holds (docs/spec/settings.md#status).
func regionControls(b *settingsBuilder, nodes []SpecDrawn) {
	for _, node := range nodes {
		if node.Expose != "" {
			b.add(regionControl(node))
		}
		regionControls(b, node.Children)
	}
}

// regionControl is the control of the drawn node n of an element name. A typed secret is never a value of the status.
func regionControl(n SpecDrawn) SettingsControl {
	control := SettingsControl{Name: n.Expose, kind: controlElement, Disabled: specFlag(n, "disabled"), Primary: specText(n, "variant") == "primary",
		Icon: specText(n, "icon"), Title: specText(n, "tip"), iconOnly: specFlag(n, "iconOnly"), mono: specFlag(n, "mono"), masked: specFlag(n, "secret")}
	if n.Item != "" {
		control.Key = text(n.Item)
	}
	for _, event := range []string{"press", "select"} {
		if call, ok := n.Events[event]; ok {
			control.Command = settingCommand(call.Command, call.Params)
		}
	}
	if n.commit != nil {
		control.Command = settingCommand(n.commit.Command, n.commit.Params)
	}
	_, field := generatedSpecFields[n.Kind]
	options, chooses := n.Props["options"].([]any)
	if field {
		control.Label = specText(n, "label")
	}
	switch {
	case field && control.masked:
		control.Value = text("")
	case field:
		control.Value = text(n.Draft)
	case chooses:
		control.Value = text(specText(n, "now"))
		for _, option := range options {
			if choice, ok := option.(map[string]any); ok {
				control.Options = append(control.Options, specText(SpecDrawn{Props: choice}, "value"))
			}
		}
	case control.iconOnly:
		control.Label = specText(n, "label")
	default:
		control.Label = regionText(n)
	}
	return control
}

// regionText is the text that the drawn node n shows with the nodes in it: its text, or the label of a button that draws one. The label
// of a button of an icon alone is its accessible name and no shown text.
func regionText(n SpecDrawn) string {
	var shown strings.Builder
	if n.Kind != "controlsSelect" {
		shown.WriteString(specText(n, "text"))
	}
	if _, pressed := n.Events["press"]; pressed && len(n.Children) == 0 && !specFlag(n, "iconOnly") {
		shown.WriteString(specText(n, "label"))
	}
	// A help line names the text of its children in its own text, so that text is written once.
	if shown.Len() == 0 {
		for _, child := range n.Children {
			shown.WriteString(regionText(child))
		}
	}
	return shown.String()
}
