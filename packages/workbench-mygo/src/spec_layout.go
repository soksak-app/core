package workbench

import (
	"encoding/json"
	"fmt"
)

// The solver of the places of the nodes of a spec surface (docs/spec/spec-layout.md, F2183): a pure function of the layout tree, the
// size of the seat and the measures of its leaves, which gives the rectangle of each node relative to the seat. The page
// (packages/workbench/spec-layout.js) and gpuikit (spec_layout.rs) run the same steps; the shared cases are
// docs/spec/cases/spec-layout-solver.json.

// SpecLayoutSize is the size of a node on one axis: a fixed length (Px), its content (Content) or a share of weight Fill of the room
// that its holder leaves on its main axis.
type SpecLayoutSize struct {
	Px      *float64
	Fill    *float64
	Content bool
}

// UnmarshalJSON reads a size of a layout tree: {"px": n}, "content" or {"fill": weight}; another form is refused.
func (s *SpecLayoutSize) UnmarshalJSON(data []byte) error {
	var word string
	if json.Unmarshal(data, &word) == nil {
		if word != "content" {
			return fmt.Errorf("layout size %q is not content", word)
		}
		*s = SpecLayoutSize{Content: true}
		return nil
	}
	var object struct {
		Px   *float64 `json:"px"`
		Fill *float64 `json:"fill"`
	}
	if err := json.Unmarshal(data, &object); err != nil {
		return fmt.Errorf("layout size %s: %w", data, err)
	}
	if (object.Px == nil) == (object.Fill == nil) {
		return fmt.Errorf("layout size %s names neither or both of px and fill", data)
	}
	*s = SpecLayoutSize{Px: object.Px, Fill: object.Fill}
	return nil
}

// SpecLayoutAnchor places a node out of the flow of its holder, at Offset from Edge inside the padding of the holder.
type SpecLayoutAnchor struct {
	Edge   string  `json:"edge"`
	Offset float64 `json:"offset"`
}

// SpecLayoutNode is the layout of one node: every field is written by the generator, none is left to a host.
type SpecLayoutNode struct {
	ID       string            `json:"id"`
	Axis     string            `json:"axis"`
	Padding  [4]float64        `json:"padding"`
	Gap      float64           `json:"gap"`
	Cross    string            `json:"cross"`
	Width    SpecLayoutSize    `json:"width"`
	Height   SpecLayoutSize    `json:"height"`
	Min      [2]float64        `json:"min"`
	Scroll   string            `json:"scroll"`
	Anchor   *SpecLayoutAnchor `json:"anchor"`
	Leaf     bool              `json:"leaf"`
	Children []SpecLayoutNode  `json:"children"`
}

// SpecLayoutRect is the solved rectangle of a node relative to the seat; Content is the content height of a holder of scroll y.
type SpecLayoutRect struct {
	X, Y, W, H float64
	Content    float64
}

// SpecLayoutMeasure gives the content size of a leaf laid out at most width wide.
type SpecLayoutMeasure func(node *SpecLayoutNode, width float64) (w, h float64)

// layoutSide is the size of a node on one axis and the least size of the node on it.
func (n *SpecLayoutNode) side(width bool) (SpecLayoutSize, float64) {
	if width {
		return n.Width, n.Min[0]
	}
	return n.Height, n.Min[1]
}

// SolveSpecLayout returns the rectangle of each node of tree in a seat of w by h by the steps of docs/spec/spec-layout.md#the-solver, by
// the id of each node.
func SolveSpecLayout(tree *SpecLayoutNode, w, h float64, measure SpecLayoutMeasure) map[string]SpecLayoutRect {
	rects := map[string]SpecLayoutRect{}
	specLayoutPlace(tree, SpecLayoutRect{W: w, H: h}, measure, rects)
	return rects
}

// specLayoutContent is the content size of n at most width wide (step 4).
func specLayoutContent(n *SpecLayoutNode, width float64, measure SpecLayoutMeasure) (float64, float64) {
	padX, padY := n.Padding[1]+n.Padding[3], n.Padding[0]+n.Padding[2]
	if len(n.Children) == 0 {
		if !n.Leaf {
			return padX, padY
		}
		w, h := measure(n, max(0, width-padX))
		return w + padX, h + padY
	}
	inner := max(0, width-padX)
	var along, across float64
	count := 0
	for i := range n.Children {
		child := &n.Children[i]
		if child.Anchor != nil {
			continue
		}
		count++
		w, h := specLayoutSizeOn(child, inner, measure)
		if n.Axis == "row" {
			along, across = along+w, max(across, h)
		} else {
			along, across = along+h, max(across, w)
		}
	}
	along += n.Gap * float64(max(0, count-1))
	if n.Axis == "row" {
		return along + padX, across + padY
	}
	return across + padX, along + padY
}

// specLayoutSizeOn is the size that child takes of itself in a room of width room: its px, else its content.
func specLayoutSizeOn(child *SpecLayoutNode, room float64, measure SpecLayoutMeasure) (float64, float64) {
	width := room
	if child.Width.Px != nil {
		width = *child.Width.Px
	}
	cw, ch := specLayoutContent(child, width, measure)
	if child.Width.Px != nil {
		cw = *child.Width.Px
	}
	if child.Height.Px != nil {
		ch = *child.Height.Px
	}
	return max(child.Min[0], cw), max(child.Min[1], ch)
}

func specLayoutPlace(n *SpecLayoutNode, rect SpecLayoutRect, measure SpecLayoutMeasure, rects map[string]SpecLayoutRect) {
	rects[n.ID] = rect
	if len(n.Children) == 0 {
		return
	}
	row := n.Axis == "row"
	top, right, bottom, left := n.Padding[0], n.Padding[1], n.Padding[2], n.Padding[3]
	// Step 1: the room of the holder.
	rx, ry, rw, rh := rect.X+left, rect.Y+top, max(0, rect.W-left-right), max(0, rect.H-top-bottom)
	main, crossRoom := rh, rw
	if row {
		main, crossRoom = rw, rh
	}
	scrolls := n.Scroll == "y"
	// Step 2: the flow children.
	var flow []*SpecLayoutNode
	for i := range n.Children {
		if n.Children[i].Anchor == nil {
			flow = append(flow, &n.Children[i])
		}
	}
	// Step 3: the cross size of each flow child.
	crosses := make([]float64, len(flow))
	for i, child := range flow {
		size, least := child.side(!row)
		switch {
		case size.Px != nil:
			crosses[i] = min(crossRoom, max(least, *size.Px))
		case size.Fill != nil || n.Cross == "stretch":
			crosses[i] = crossRoom
		default:
			width := crossRoom
			if row {
				width = main
				if child.Width.Px != nil {
					width = *child.Width.Px
				}
			}
			cw, ch := specLayoutContent(child, width, measure)
			content := cw
			if row {
				content = ch
			}
			crosses[i] = min(crossRoom, max(least, content))
		}
	}
	// Step 5: the main size of each fixed and content child; a fill of a scroll takes its content.
	mains := make([]float64, len(flow))
	filled := make([]bool, len(flow))
	used := n.Gap * float64(max(0, len(flow)-1))
	for i, child := range flow {
		size, least := child.side(row)
		switch {
		case size.Px != nil:
			mains[i] = max(least, *size.Px)
		case size.Fill != nil && !scrolls:
			filled[i] = true
			continue
		default:
			width := crosses[i]
			if row {
				width = main
			}
			cw, ch := specLayoutContent(child, width, measure)
			content := ch
			if row {
				content = cw
			}
			mains[i] = max(least, content)
		}
		used += mains[i]
	}
	// Step 6: the fill children share the free room by weight from 0.
	free := 0.0
	if !scrolls {
		free = max(0, main-used)
	}
	weights := 0.0
	for i, child := range flow {
		if filled[i] {
			size, _ := child.side(row)
			weights += *size.Fill
		}
	}
	for i, child := range flow {
		if filled[i] {
			size, least := child.side(row)
			share := 0.0
			if weights > 0 {
				share = free * *size.Fill / weights
			}
			mains[i] = max(least, share)
		}
	}
	// Steps 7 and 8: along the main axis from the start of the room, across by the cross alignment of the holder.
	at, content := 0.0, 0.0
	for i, child := range flow {
		size, _ := child.side(!row)
		offset := 0.0
		if size.Fill == nil && n.Cross != "stretch" {
			switch n.Cross {
			case "center":
				offset = (crossRoom - crosses[i]) / 2
			case "end":
				offset = crossRoom - crosses[i]
			}
		}
		placed := SpecLayoutRect{X: rx + offset, Y: ry + at, W: crosses[i], H: mains[i]}
		if row {
			placed = SpecLayoutRect{X: rx + at, Y: ry + offset, W: mains[i], H: crosses[i]}
		}
		specLayoutPlace(child, placed, measure, rects)
		at += mains[i] + n.Gap
		content = at - n.Gap
	}
	// Step 9: the children of an anchor stand at their offset from their edge inside the padding of the holder.
	for i := range n.Children {
		child := &n.Children[i]
		if child.Anchor == nil {
			continue
		}
		w, h := specLayoutSizeOn(child, rw, measure)
		if child.Width.Fill != nil {
			w = rw
		}
		if child.Height.Fill != nil {
			h = rh
		}
		aligned := func(start, length, size float64) float64 {
			switch n.Cross {
			case "center":
				return start + (length-size)/2
			case "end":
				return start + length - size
			}
			return start
		}
		x, y := aligned(rx, rw, w), aligned(ry, rh, h)
		switch child.Anchor.Edge {
		case "left":
			x = rx + child.Anchor.Offset
		case "right":
			x = rx + rw - child.Anchor.Offset - w
		case "top":
			y = ry + child.Anchor.Offset
		case "bottom":
			y = ry + rh - child.Anchor.Offset - h
		}
		specLayoutPlace(child, SpecLayoutRect{X: x, Y: y, W: w, H: h}, measure, rects)
	}
	// Step 10: a scroll keeps its rectangle and records its content height.
	if scrolls {
		placed := rects[n.ID]
		placed.Content = content + top + bottom
		rects[n.ID] = placed
	}
}
