package workbench

import (
	"context"
	"encoding/json"
	"fmt"
	"maps"
	"slices"
	"strings"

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

// specLayoutKinds is the kinds table of the engine: whether each kind holds children, whether a look of it scrolls, and the tokens that
// its looks name.
type specLayoutKinds struct {
	holder  map[string]bool
	scrolls map[string]bool
	tokens  []string
}

// readSpecLayoutKinds reads the kinds table that the engine embeds.
func readSpecLayoutKinds(table []byte) (specLayoutKinds, error) {
	var file struct {
		Tokens []string `json:"tokens"`
		Kinds  map[string]struct {
			Holder    bool           `json:"holder"`
			Look      specLayoutLook `json:"look"`
			Modifiers []struct {
				Look specLayoutLook `json:"look"`
			} `json:"modifiers"`
		} `json:"kinds"`
	}
	if err := json.Unmarshal(table, &file); err != nil {
		return specLayoutKinds{}, fmt.Errorf("the kinds table of the layout engine: %w", err)
	}
	kinds := specLayoutKinds{holder: map[string]bool{}, scrolls: map[string]bool{}, tokens: file.Tokens}
	for name, kind := range file.Kinds {
		kinds.holder[name] = kind.Holder
		kinds.scrolls[name] = kind.Look.Scroll != ""
		for _, modifier := range kind.Modifiers {
			kinds.scrolls[name] = kinds.scrolls[name] || modifier.Look.Scroll != ""
		}
	}
	return kinds, nil
}

// specLayoutLook is the part of a look of the kinds table that mygo reads.
type specLayoutLook struct {
	Scroll string `json:"scroll"`
}

// specLayoutInput is one call of the engine on a drawn tree (docs/spec/spec-layout.md#the-drawn-tree).
type specLayoutInput struct {
	Drawn   []specLayoutDrawn     `json:"drawn"`
	Seat    specLayoutSeat        `json:"seat"`
	Lengths map[string]float32    `json:"lengths"`
	Measure map[string][2]float32 `json:"measure"`
	Heights map[string][2]float32 `json:"heights"`
}

// specLayoutSeat is the size of the seat of a surface.
type specLayoutSeat struct {
	W float32 `json:"w"`
	// H is nil for a region, whose height is that of its content.
	H *float32 `json:"h"`
}

// specPlacement is the last placement of a surface, which the status core.ui.layout reports
// (docs/spec/spec-layout.md#the-recorded-placement): the input of the engine, its answer or its refusal, and the box of each path.
type specPlacement struct {
	input  specLayoutInput
	answer LayoutAnswer
	drawn  map[string]specDrawnBox
}

// specContentPath is the path of the space of the content of the scroll at path: the boxes in a scroll are absolute and give it no
// height, so a space of the content height of the engine stands in it, as on the page and in gpuikit.
func specContentPath(path string) string { return path + "/content" }

// specContent draws the space of the content of the scroll at path of the surface under way.
func (s *Shell) specContent(c *ui.Context, boxes *specBoxes, path string) {
	if boxes == nil {
		return
	}
	s.genericListSpace(c, 0, func() {})
	boxes.record(specContentPath(path), specContentKind, c.Last())
}

// specContentKind is the kind of the box of the space of the content of a scroll, which is no node of the engine.
const specContentKind = "content"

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

// specLayoutLengths is the length in points of each token of the kinds table on mygo: a step of the scale, a chrome metric or
// a theme length of the palette.
func (s *Shell) specLayoutLengths(tokens []string) map[string]float32 {
	lengths := map[string]float32{}
	for _, name := range tokens {
		if value, ok := s.specLayoutLength(name); ok {
			lengths[name] = value
		}
	}
	return lengths
}

// specLayoutLength is the length of the token name: a theme length (bw, gutter), a step of the scale (u-k), else a chrome
// metric in points.
func (s *Shell) specLayoutLength(name string) (float32, bool) {
	if value, ok := s.specThemeLength(name); ok {
		return value, true
	}
	if value, ok := s.steps()[name]; ok {
		return float32(value), true
	}
	if value, ok := s.options.Declared.Metric(name); ok {
		return float32(value), true
	}
	return 0, false
}

// specPlace places the drawn nodes of the surface id at the rects of the engine in the seat of width and height, and returns a refusal of
// the engine, by the one measuring procedure of every host (docs/spec/spec-layout.md#leaves): the natural box of each leaf, then the
// height of each leaf that the engine asks for at its width. The space of a windowed list has the height of the rows that it stands for
// (spaces). With content the seat has no height, and the returned height is that of the content.
func (s *Shell) specPlace(id string, engine *LayoutEngine, kinds specLayoutKinds, nodes []SpecDrawn, boxes *specBoxes, seat ui.Rect, spaces map[string]float32, content bool) (float32, error) {
	var leaves []string
	input := specLayoutInput{Seat: specLayoutSeat{W: seat.W, H: &seat.H}, Lengths: s.specLayoutLengths(kinds.tokens),
		Measure: map[string][2]float32{}, Heights: map[string][2]float32{}}
	input.Drawn = specDrawnOf(kinds, nodes, boxes, &leaves)
	for _, path := range leaves {
		if height, ok := spaces[path]; ok {
			input.Measure[path] = [2]float32{0, height}
			continue
		}
		w, h := boxes.elements[path].element.Measure(0)
		input.Measure[path] = [2]float32{w, h}
	}
	if content {
		input.Seat.H = nil
	}
	answer, err := engine.Solve(context.Background(), input)
	for err == nil && answer.Error == "" && len(answer.Ask) > 0 {
		for path, width := range answer.Ask {
			_, h := boxes.elements[path].element.Measure(width)
			input.Heights[path] = [2]float32{width, h}
		}
		answer, err = engine.Solve(context.Background(), input)
	}
	if err != nil {
		answer.Error = err.Error()
	}
	placement := s.spec.placements[id]
	placement.input, placement.answer = input, answer
	if answer.Error != "" {
		return 0, fmt.Errorf("%s", answer.Error)
	}
	s.specPlaceAt(nodes, boxes, answer.Rects, answer.Rects[""])
	specPlaceContent(boxes, answer.Rects)
	var height float32
	for _, node := range nodes {
		rect := answer.Rects[node.Path]
		height = max(height, rect.Y+rect.H)
	}
	return height, nil
}

// specPlaceContent gives the space of the content of each box that scrolls the content height of the engine. The scroll places its boxes
// by their rects, so its padding gives no room: the content height holds it.
func specPlaceContent(boxes *specBoxes, rects map[string]LayoutEngineRect) {
	for path, box := range boxes.elements {
		if box.kind != specContentKind {
			continue
		}
		scroll := strings.TrimSuffix(path, specContentPath(""))
		if rect := rects[scroll]; rect.Content > 0 {
			boxes.elements[scroll].element.Padding(0, 0, 0, 0)
			box.element.Height(rect.Content - rect.Inset[1])
		}
	}
}

// specDrawnBoxes is the box of the last frame of each placed path of boxes relative to the seat, at no scroll: the space of the content of
// a scroll stands at the top of its content, so it tells how far the scroll is.
func specDrawnBoxes(boxes *specBoxes, seat ui.Rect, rects map[string]LayoutEngineRect) map[string]specDrawnBox {
	drawn := map[string]specDrawnBox{}
	for path, box := range boxes.elements {
		if box.kind == specContentKind {
			continue
		}
		b := box.element.LayoutBounds()
		drawn[path] = specDrawnBox{kind: box.kind, rect: ui.Rect{X: b.X - seat.X, Y: b.Y - seat.Y, W: b.W, H: b.H}}
	}
	for path, box := range boxes.elements {
		if box.kind != specContentKind {
			continue
		}
		scroll := strings.TrimSuffix(path, specContentPath(""))
		if rects[scroll].Content == 0 {
			// The box scrolls in another state alone, so its padding still stands before the space.
			continue
		}
		offset := box.element.LayoutBounds().Y - boxes.elements[scroll].element.LayoutBounds().Y - rects[scroll].Inset[1]
		if offset == 0 {
			continue
		}
		// The scroll of a windowed list at <list>/scroll holds the list itself and its other parts.
		list, windowed := strings.CutSuffix(scroll, "/scroll")
		for inner, each := range drawn {
			if inner != scroll && (windowed && inner == list || strings.HasPrefix(inner, scroll+"/") || windowed && strings.HasPrefix(inner, list+"/")) {
				each.rect.Y -= offset
				drawn[inner] = each
			}
		}
	}
	return drawn
}

// specLayoutState is the value of core.ui.layout: the last placement of each drawn spec surface, ordered by surface
// (docs/spec/spec-layout.md#the-recorded-placement).
func (s *Shell) specLayoutState() any {
	surfaces := []map[string]any{}
	if s.spec != nil {
		for _, id := range slices.Sorted(maps.Keys(s.spec.placements)) {
			placement := s.spec.placements[id]
			if placement.input.Drawn == nil {
				continue
			}
			answer := map[string]any{"error": placement.answer.Error}
			if placement.answer.Error == "" {
				answer = map[string]any{"rects": placement.answer.Rects}
			}
			drawn := map[string][4]float32{}
			for path, box := range placement.drawn {
				drawn[path] = [4]float32{box.rect.X, box.rect.Y, box.rect.W, box.rect.H}
			}
			surfaces = append(surfaces, map[string]any{"surface": id, "input": placement.input, "answer": answer, "drawn": drawn})
		}
	}
	return map[string]any{"surfaces": surfaces}
}

// specPlaceRoot gives the root of a region the height of its content.
func specPlaceRoot(root ui.Element, height float32) { root.Height(height) }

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
