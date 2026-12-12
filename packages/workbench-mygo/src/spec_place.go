package workbench

import (
	"context"
	"encoding/json"
	"fmt"
	"sort"

	"github.com/egoist/mygo/ui"
)

// The placement of a spec surface on mygo by the one layout engine (packages/layout, docs/spec/spec-layout.md#placement, F2183), the
// structure of spec-place.js of the page: the dispatcher records the outermost element that the generated drawer of each node built
// (ui.Context.Last), a List the elements of its parts; the leaves are measured in the frame that builds them by their content
// (ui.Element.Measure), the drawn tree goes to the engine with the length of each token of the kinds table, and each element stands in an
// absolute box at its rect, relative to the box of its holder inside the border of the holder. No mygo flex places a spec node.

// specBoxes holds the element of each drawn node and part of one draw by its path, with its kind, and the order of the paths.
type specBoxes struct {
	elements map[string]specBox
}

type specBox struct {
	kind    string
	element ui.Element
}

// record holds element as the box of the node or part at path of kind, the first box of a path: a List records its parts before the
// dispatcher records the element that its drawer built.
func (b *specBoxes) record(path, kind string, element ui.Element) {
	if b == nil {
		return
	}
	if _, ok := b.elements[path]; ok {
		return
	}
	b.elements[path] = specBox{kind: kind, element: element}
}

// specLayoutKinds is the kinds table of the engine: whether each kind holds children, and the tokens that its looks name.
type specLayoutKinds struct {
	holder map[string]bool
	tokens []string
}

// readSpecLayoutKinds reads the kinds table that the engine embeds.
func readSpecLayoutKinds(table []byte) (specLayoutKinds, error) {
	var file struct {
		Kinds map[string]struct {
			Holder    bool `json:"holder"`
			Look      specLayoutLook
			Modifiers []struct {
				Look specLayoutLook `json:"look"`
			} `json:"modifiers"`
		} `json:"kinds"`
	}
	if err := json.Unmarshal(table, &file); err != nil {
		return specLayoutKinds{}, fmt.Errorf("the kinds table of the layout engine: %w", err)
	}
	kinds := specLayoutKinds{holder: map[string]bool{}}
	names := map[string]bool{"bw": true}
	for name, kind := range file.Kinds {
		kinds.holder[name] = kind.Holder
		kind.Look.tokens(names)
		for _, modifier := range kind.Modifiers {
			modifier.Look.tokens(names)
		}
	}
	delete(names, "u-0")
	for name := range names {
		kinds.tokens = append(kinds.tokens, name)
	}
	sort.Strings(kinds.tokens)
	return kinds, nil
}

// specLayoutLook is the part of a look of the kinds table that names tokens.
type specLayoutLook struct {
	Gap       string   `json:"gap"`
	Padding   []string `json:"padding"`
	MinHeight string   `json:"minHeight"`
	MinWidth  string   `json:"minWidth"`
}

func (l specLayoutLook) tokens(names map[string]bool) {
	for _, name := range append([]string{l.Gap, l.MinHeight, l.MinWidth}, l.Padding...) {
		if name != "" {
			names[name] = true
		}
	}
}

// specLayoutDrawn is a node of the drawn tree of the engine.
type specLayoutDrawn struct {
	Kind     string            `json:"kind"`
	Path     string            `json:"path"`
	Props    map[string]any    `json:"props"`
	Children []specLayoutDrawn `json:"children"`
	Windowed bool              `json:"windowed"`
}

// specDrawnOf is the drawn tree of the engine of the nodes that drew a box: a leaf of the engine holds none of its children; leaves gets
// the path of each leaf, and of the spaces of a windowed list.
func specDrawnOf(kinds specLayoutKinds, nodes []SpecDrawn, boxes *specBoxes, leaves *[]string) []specLayoutDrawn {
	out := []specLayoutDrawn{}
	for _, node := range nodes {
		if _, ok := boxes.elements[node.Path]; !ok {
			continue
		}
		_, windowed := boxes.elements[node.Path+"/scroll"]
		drawn := specLayoutDrawn{Kind: node.Kind, Path: node.Path, Props: specLayoutProps(node), Children: []specLayoutDrawn{}, Windowed: windowed}
		if kinds.holder[node.Kind] {
			drawn.Children = specDrawnOf(kinds, node.Children, boxes, leaves)
		} else {
			*leaves = append(*leaves, node.Path)
		}
		if windowed {
			*leaves = append(*leaves, node.Path+"/before", node.Path+"/after")
		}
		out = append(out, drawn)
	}
	return out
}

// specLayoutProps is the props of a drawn node that a modifier of the kinds table reads: its words, numbers and flags.
func specLayoutProps(node SpecDrawn) map[string]any {
	props := map[string]any{}
	for name, value := range node.Props {
		switch value.(type) {
		case string, bool, float64, int:
			props[name] = value
		}
	}
	return props
}

// specLayoutLengths is the length in points of each token of the kinds table on mygo: a step of the scale, a chrome metric, bw the
// border width of the palette.
func (s *Shell) specLayoutLengths(tokens []string) map[string]float32 {
	lengths := map[string]float32{}
	for _, name := range tokens {
		if name == "bw" {
			lengths[name] = s.palette.BorderWidth
			continue
		}
		if value, ok := s.specLayoutLength(name); ok {
			lengths[name] = value
		}
	}
	return lengths
}

// specLayoutLength is the length of the token name: a step of the scale (u-k), else a chrome metric in points.
func (s *Shell) specLayoutLength(name string) (float32, bool) {
	if value, ok := s.steps()[name]; ok {
		return float32(value), true
	}
	if value, ok := s.options.Declared.Metric(name); ok {
		return float32(value), true
	}
	return 0, false
}

// specPlace places the drawn nodes of a surface at the rects of the engine in the seat of width and height, and reports a refusal of the
// engine. The space of a windowed list has the height of the rows that it stands for (spaces).
func (s *Shell) specPlace(engine *LayoutEngine, kinds specLayoutKinds, nodes []SpecDrawn, boxes *specBoxes, seat ui.Rect, spaces map[string]float32) error {
	var leaves []string
	drawn := specDrawnOf(kinds, nodes, boxes, &leaves)
	lengths := s.specLayoutLengths(kinds.tokens)
	measure := map[string][2]float32{}
	for _, path := range leaves {
		if height, ok := spaces[path]; ok {
			measure[path] = [2]float32{0, height}
			continue
		}
		w, h := boxes.elements[path].element.Measure(0)
		measure[path] = [2]float32{w, h}
	}
	input := map[string]any{"drawn": drawn, "seat": map[string]float32{"w": seat.W, "h": seat.H}, "lengths": lengths, "measure": measure}
	answer, err := engine.Solve(context.Background(), input)
	if err != nil {
		return err
	}
	if answer.Error != "" {
		return fmt.Errorf("%s", answer.Error)
	}
	// A leaf whose height follows its width takes the height of its box at the width of its rect.
	again := false
	for _, path := range leaves {
		if _, ok := spaces[path]; ok {
			continue
		}
		if rect, ok := answer.Rects[path]; ok && rect.W < measure[path][0] {
			_, h := boxes.elements[path].element.Measure(rect.W)
			if h != measure[path][1] {
				measure[path] = [2]float32{measure[path][0], h}
				again = true
			}
		}
	}
	if again {
		if answer, err = engine.Solve(context.Background(), input); err != nil {
			return err
		}
		if answer.Error != "" {
			return fmt.Errorf("%s", answer.Error)
		}
	}
	s.specPlaceAt(nodes, boxes, answer.Rects, answer.Rects[""])
	s.spec.placed = answer.Rects
	return nil
}

// specPlaceAt puts the element of each drawn node and of its parts in the absolute box of its rect, relative to the rect at of the box that
// holds it, inside the border of that box.
func (s *Shell) specPlaceAt(nodes []SpecDrawn, boxes *specBoxes, rects map[string]LayoutEngineRect, at LayoutEngineRect) {
	place := func(path string, within LayoutEngineRect) (LayoutEngineRect, bool) {
		box, okBox := boxes.elements[path]
		rect, ok := rects[path]
		if !okBox || !ok {
			return rect, false
		}
		box.element.Absolute().Left(rect.X-within.X-within.Inset[0]).Top(rect.Y-within.Y-within.Inset[1]).Size(rect.W, rect.H)
		return rect, true
	}
	for _, node := range nodes {
		// The parts of a list stand between it and its holder: the scroll, the spaces and the list in the scroll, a row of each child.
		within := at
		if scroll, ok := place(node.Path+"/scroll", within); ok {
			place(node.Path+"/before", scroll)
			place(node.Path+"/after", scroll)
			within = scroll
		}
		rect, ok := place(node.Path, within)
		if !ok {
			continue
		}
		if rows := boxes.rowsOf(node.Path); len(rows) > 0 {
			for i, row := range rows {
				if rowRect, ok := place(row, rect); ok && i < len(node.Children) {
					s.specPlaceAt(node.Children[i:i+1], boxes, rects, rowRect)
				}
			}
			continue
		}
		s.specPlaceAt(node.Children, boxes, rects, rect)
	}
}

// rowsOf is the paths of the rows of the List at path, in their order.
func (b *specBoxes) rowsOf(path string) []string {
	var rows []string
	for i := 0; ; i++ {
		row := fmt.Sprintf("%s/row/%d", path, i)
		if _, ok := b.elements[row]; !ok {
			return rows
		}
		rows = append(rows, row)
	}
}
