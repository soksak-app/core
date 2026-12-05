package layout

import (
	"fmt"
	"math"
	"slices"
	"sort"
	"strconv"
)

// The coordinates of the plane. xs and ys hold every position, normalised 0..1 over the slots that share the remaining space; a slot
// with a px size is drawn at that size whatever its span. A card is a span of indices into them. Every function here is pure and
// takes the plane as an argument.

// plane is everything a coordinate depends on. The line slices share their elements with the grid.
type plane struct {
	xs, ys    []float64
	cards     []*Card
	width     float64
	height    float64
	gap       float64
	minWidth  float64
	minHeight float64
	// frames is the frames of each card by id; a card without an entry has none.
	frames map[string]Frames
	// unit is the corridor of each axis that the grid laid its tree with; without it, the gap capped at what the plane holds.
	unit *perAxis
	// linesAt is the px position of each line per axis, as the grid laid its tree; without it, each line at its fraction of the extent.
	linesAt map[Axis][]float64
	// read keeps the last frame of a plane, for a plane of a grid.
	read *frameRead
}

// opt is a number or none, the number | null of the model.
type opt struct {
	v  float64
	ok bool
}

func some(v float64) opt { return opt{v: v, ok: true} }

var none = opt{}

// lineSet is the set of line indices that at least one card references.
type lineSet map[int]struct{}

func (s lineSet) has(i int) bool {
	_, ok := s[i]
	return ok
}

func (p *plane) lines(axis Axis) []float64 {
	if axis == "x" {
		return p.xs
	}
	return p.ys
}

func (p *plane) extent(axis Axis) float64 {
	if axis == "x" {
		return p.width
	}
	return p.height
}

// corridorOf is the gap a slot holds: half a gap for every card edge that insets into it. A run of lines at one position takes the
// largest value rather than the sum.
func corridorOf(p *plane, axis Axis, slot int, read lineSet) float64 {
	a := p.lines(axis)
	if blank(p, axis, slot) {
		return 0
	}
	lo := inset(p, axis, slot, "lo", read)
	for k := slot - 1; k >= 0 && blank(p, axis, k); k-- {
		lo = math.Max(lo, inset(p, axis, k, "lo", read))
	}
	hi := inset(p, axis, slot+1, "hi", read)
	for k := slot + 2; k < len(a) && blank(p, axis, k-1); k++ {
		hi = math.Max(hi, inset(p, axis, k, "hi", read))
	}
	return lo + hi + slotFrames(p, axis, slot)*corridor(p, axis, read)
}

// slotFrames is the number of frames a slot carries: the most frames of a card that starts on its lower line on that side, and the
// most of a card that ends on its upper line on that side, a run of lines at one position counting as its slot.
func slotFrames(p *plane, axis Axis, slot int) float64 {
	if len(p.frames) == 0 {
		return 0
	}
	a := p.lines(axis)
	lo, hi := span(axis)
	from, to := slot, slot+1
	for from > 0 && blank(p, axis, from-1) {
		from--
	}
	for to < len(a)-1 && blank(p, axis, to) {
		to++
	}
	low, high := 0.0, 0.0
	for _, card := range p.cards {
		f := p.frames[card.ID]
		if start := card.get(lo); start >= from && start <= slot {
			low = max(low, f.side(axis, "lo"))
		}
		if end := card.get(hi); end >= slot+1 && end <= to {
			high = max(high, f.side(axis, "hi"))
		}
	}
	return low + high
}

// cardInset is how far the edge of card on side stands from its line: the corridor of the line on that side and one gap for each
// frame of the card on that side.
func cardInset(p *plane, axis Axis, card *Card, side string, read lineSet) float64 {
	lo, hi := span(axis)
	line := card.get(hi)
	if side == "lo" {
		line = card.get(lo)
	}
	return inset(p, axis, line, side, read) + p.frames[card.ID].side(axis, side)*corridor(p, axis, read)
}

// corridorWhenWide is the corridor a slot holds once it has a width.
func corridorWhenWide(p *plane, axis Axis, slot int, read lineSet) float64 {
	if !blank(p, axis, slot) {
		return corridorOf(p, axis, slot, read)
	}
	a := p.lines(axis)
	half := halfCorridor(p, axis, read)
	edge := func(k int, border bool) float64 {
		if border || !read.has(k) {
			return 0
		}
		return half
	}
	lo := edge(slot, slot == 0)
	hi := edge(slot+1, slot+1 == len(a)-1)
	for k := slot - 1; k >= 0 && blank(p, axis, k); k-- {
		lo = math.Max(lo, edge(k, k == 0))
	}
	for k := slot + 2; k < len(a) && blank(p, axis, k-1); k++ {
		hi = math.Max(hi, edge(k, k == len(a)-1))
	}
	return lo + hi + slotFrames(p, axis, slot)*corridor(p, axis, read)
}

// blank is true when a slot draws at zero width: no span to take a share with and no px size.
func blank(p *plane, axis Axis, slot int) bool {
	a := p.lines(axis)
	if a[slot+1]-a[slot] >= 1e-9 {
		return false
	}
	lo := low(axis)
	for _, card := range p.cards {
		if card.get(lo) == slot && spanOf(card, axis) == 1 && fixedSize(card, axis) != nil {
			return false
		}
	}
	return true
}

// heldSizes is the px size each slot declares: the largest value any card in it sets.
func heldSizes(p *plane, axis Axis) []opt {
	lo := low(axis)
	held := make([]opt, len(p.lines(axis))-1)
	for _, card := range p.cards {
		// A cell declares a size only when a card spans exactly it; a card that spans more keeps its size in its node of the tree.
		size := fixedSize(card, axis)
		if spanOf(card, axis) != 1 {
			size = nil
		}
		if size == nil {
			continue
		}
		at := card.get(lo)
		was := 0.0
		if held[at].ok {
			was = held[at].v
		}
		held[at] = some(math.Max(was, *size))
	}
	return held
}

// slotWidths is the drawn width of every slot, gap removed.
func slotWidths(p *plane, axis Axis) []float64 {
	read := linesRead(p, axis)
	sizes := slotSizes(p, axis)
	out := make([]float64, len(sizes))
	for i, size := range sizes {
		out[i] = size - corridorOf(p, axis, i, read)
	}
	return out
}

// demand is what the slots on an axis ask of the plane.
func demand(p *plane, axis Axis) (asked, taken, sharedSpan, floor float64) {
	a := p.lines(axis)
	count := len(a) - 1
	read := linesRead(p, axis)
	held := heldSizes(p, axis)
	for i := 0; i < count; i++ {
		if held[i].ok {
			asked += held[i].v
			taken += corridorOf(p, axis, i, read)
		} else {
			sharedSpan += a[i+1] - a[i]
			floor += corridorOf(p, axis, i, read)
		}
	}
	if sharedSpan > 1e-9 {
		if axis == "x" {
			floor += p.minWidth
		} else {
			floor += p.minHeight
		}
	}
	return
}

// holdsSizes is whether the plane holds what the slots on this axis declare.
func holdsSizes(p *plane, axis Axis) bool {
	asked, taken, sharedSpan, floor := demand(p, axis)
	return sharedSpan > 1e-9 && p.extent(axis)-asked-taken >= floor
}

// slotSizes is the width in px of every slot on an axis.
func slotSizes(p *plane, axis Axis) []float64 {
	// silent: a caller of this function reads the sizes and not the worth of a unit of shared span.
	size, _ := divide(p, axis)
	return size
}

// sharePerSpan is the px a sharing slot is drawn at per unit of its span.
func sharePerSpan(p *plane, axis Axis) float64 {
	_, each := divide(p, axis)
	return each
}

// divide is the size of every slot on an axis, and what one unit of span is worth. The grid derives its lines from the tree laid in px,
// each line at its px over the extent of the plane, so a slot is its span of the extent: the px sizes, the corridors, the frames and the
// heads are costs that the tree lays before it gives the kids of a cut their fractions (packages/soksak/docs/layout.md#the-model).
func divide(p *plane, axis Axis) ([]float64, float64) {
	a := p.lines(axis)
	each := math.Max(0, p.extent(axis))
	at := p.linesAt[axis]
	size := make([]float64, len(a)-1)
	for i := range size {
		if at != nil {
			size[i] = at[i+1] - at[i]
		} else {
			size[i] = (a[i+1] - a[i]) * each
		}
	}
	return size, each
}

// linePositions is every line position in px, index for index with the line array.
func linePositions(p *plane, axis Axis) []float64 {
	// The positions that the layout drew are read as they are: summing their differences again adds a rounding per slot.
	if at, ok := p.linesAt[axis]; ok {
		return slices.Clone(at)
	}
	sizes := slotSizes(p, axis)
	out := make([]float64, 1, len(sizes)+1)
	for _, size := range sizes {
		out = append(out, out[len(out)-1]+size)
	}
	return out
}

// corridor is the gap width for this axis, capped at what the plane can hold.
func corridor(p *plane, axis Axis, read lineSet) float64 {
	if p.unit != nil {
		return p.unit.of(axis)
	}
	a := p.lines(axis)
	real := float64(len(read))
	if read.has(0) {
		real--
	}
	if read.has(len(a) - 1) {
		real--
	}
	for slot := 0; slot < len(a)-1; slot++ {
		if !blank(p, axis, slot) {
			real += slotFrames(p, axis, slot)
		}
	}
	if real <= 0 {
		return p.gap
	}
	return math.Min(p.gap, math.Max(0, p.extent(axis))/real)
}

// linesRead is the set of line indices that at least one card references.
func linesRead(p *plane, axis Axis) lineSet {
	lo, hi := span(axis)
	read := lineSet{}
	for _, card := range p.cards {
		read[card.get(lo)] = struct{}{}
		read[card.get(hi)] = struct{}{}
	}
	return read
}

// inset is how far a card's edge insets from the line it references.
func inset(p *plane, axis Axis, index int, side string, read lineSet) float64 {
	a := p.lines(axis)
	flush := index == len(a)-1
	if side == "lo" {
		flush = index == 0
	}
	if flush {
		return 0
	}
	if !read.has(index) {
		return 0
	}
	step, slot := -1, index-1
	if side == "lo" {
		step, slot = 1, index
	}
	for slot >= 0 && slot <= len(a)-2 && blank(p, axis, slot) {
		slot += step
	}
	if slot < 0 || slot > len(a)-2 {
		return 0
	}
	return corridor(p, axis, read) / 2
}

// halfCorridor is half the gap a referenced line takes, capped at what the plane can hold.
func halfCorridor(p *plane, axis Axis, read lineSet) float64 {
	return corridor(p, axis, read) / 2
}

// axle is the line positions and edge insets of one axis, and the gap that one frame takes on it.
type axle struct {
	at, lo, hi []float64
	unit       float64
}

// frame is the axles of both axes and the frames of the cards.
type frame struct {
	x, y   axle
	frames map[string]Frames
}

func (f *frame) of(axis Axis) *axle {
	if axis == "x" {
		return &f.x
	}
	return &f.y
}

// frameRead is a frame with every value of the plane that it was computed from, so that the same values give the same frame
// without knowing which change of the grid moved them.
type frameRead struct {
	held                                    bool
	xs, ys                                  []float64
	width, height, gap, minWidth, minHeight float64
	unit                                    *perAxis
	atX, atY                                []float64
	hasAt                                   bool
	spans                                   []cardSpan
	frame                                   frame
}

// cardSpan is what a coordinate reads of a card. It compares with ==, so a value added here counts. The frame keeps the frames of each
// card by its id, so the id counts: an exchange puts two cards into each other's cells, which keeps every span but moves the frames.
type cardSpan struct {
	id             string
	c0, c1, r0, r1 int
	width, height  opt
	fixed          bool
	frames         Frames
}

func cardSpanOf(p *plane, card *Card) cardSpan {
	span := cardSpan{id: card.ID, c0: card.C0, c1: card.C1, r0: card.R0, r1: card.R1, fixed: card.Fixed, frames: p.frames[card.ID]}
	if card.Width != nil {
		span.width = some(*card.Width)
	}
	if card.Height != nil {
		span.height = some(*card.Height)
	}
	return span
}

// holds tells whether the frame of r is the frame of p.
func (r *frameRead) holds(p *plane) bool {
	if !r.held || r.width != p.width || r.height != p.height || r.gap != p.gap || r.minWidth != p.minWidth || r.minHeight != p.minHeight ||
		!slices.Equal(r.xs, p.xs) || !slices.Equal(r.ys, p.ys) || len(r.spans) != len(p.cards) {
		return false
	}
	if (r.unit == nil) != (p.unit == nil) || (r.unit != nil && *r.unit != *p.unit) || r.hasAt != (p.linesAt != nil) ||
		(r.hasAt && (!slices.Equal(r.atX, p.linesAt["x"]) || !slices.Equal(r.atY, p.linesAt["y"]))) {
		return false
	}
	for i, card := range p.cards {
		if r.spans[i] != cardSpanOf(p, card) {
			return false
		}
	}
	return true
}

// take keeps f as the frame of p.
func (r *frameRead) take(p *plane, f frame) {
	spans := r.spans[:0]
	for _, card := range p.cards {
		spans = append(spans, cardSpanOf(p, card))
	}
	*r = frameRead{held: true, xs: append(r.xs[:0], p.xs...), ys: append(r.ys[:0], p.ys...), width: p.width, height: p.height,
		gap: p.gap, minWidth: p.minWidth, minHeight: p.minHeight, spans: spans, frame: f, atX: append(r.atX[:0], p.linesAt["x"]...),
		atY: append(r.atY[:0], p.linesAt["y"]...), hasAt: p.linesAt != nil}
	if p.unit != nil {
		unit := *p.unit
		r.unit = &unit
	}
}

// frameOf is the frame of p. A frame is read and never changed, so the callers share it.
func frameOf(p *plane) frame {
	if p.read != nil && p.read.holds(p) {
		return p.read.frame
	}
	f := computeFrame(p)
	if p.read != nil {
		p.read.take(p, f)
	}
	return f
}

func computeFrame(p *plane) frame {
	axleOf := func(axis Axis) axle {
		a := p.lines(axis)
		read := linesRead(p, axis)
		sizes := slotSizes(p, axis)
		at := make([]float64, 1, len(sizes)+1)
		for _, size := range sizes {
			at = append(at, at[len(at)-1]+size)
		}
		lo := make([]float64, len(a))
		hi := make([]float64, len(a))
		for i := range a {
			lo[i] = inset(p, axis, i, "lo", read)
			hi[i] = inset(p, axis, i, "hi", read)
		}
		return axle{at: at, lo: lo, hi: hi, unit: corridor(p, axis, read)}
	}
	return frame{x: axleOf("x"), y: axleOf("y"), frames: p.frames}
}

func rectIn(f frame, card *Card) Rect {
	frames := f.frames[card.ID]
	x, w := spanIn(&f.x, card.C0, card.C1, frames.Left, frames.Right)
	y, h := spanIn(&f.y, card.R0, card.R1, frames.Top, frames.Bottom)
	return Rect{X: x, Y: y, W: w, H: h}
}

// spanIn is one axis of a rect: the card's start position and size, inset by one gap for each of its frames on each side. A card
// whose two edges cross is drawn at zero width in the middle of the slots it spans.
func spanIn(a *axle, lo, hi int, framesLo, framesHi float64) (float64, float64) {
	near := a.at[lo] + a.lo[lo] + framesLo*a.unit
	far := a.at[hi] - a.hi[hi] - framesHi*a.unit
	if far >= near-1e-6 {
		return near, math.Max(0, far-near)
	}
	return (a.at[lo] + a.at[hi]) / 2, 0
}

func rectOf(p *plane, card *Card) Rect {
	return rectIn(frameOf(p), card)
}

// crossing is the cards that span across a line.
func crossing(p *plane, axis Axis, line int) []*Card {
	lo, hi := span(axis)
	out := []*Card{}
	for _, c := range p.cards {
		if c.get(lo) < line && c.get(hi) > line {
			out = append(out, c)
		}
	}
	return out
}

// touchingCards is the cards indexed by the line they end at and the line they start at.
type touchingCards struct {
	ends, starts map[int][]*Card
}

func touching(p *plane, axis Axis) touchingCards {
	lo, hi := span(axis)
	t := touchingCards{ends: map[int][]*Card{}, starts: map[int][]*Card{}}
	for _, card := range p.cards {
		t.ends[card.get(hi)] = append(t.ends[card.get(hi)], card)
		t.starts[card.get(lo)] = append(t.starts[card.get(lo)], card)
	}
	return t
}

// boundarySpans is the index stretches where cards actually break on a line.
func boundarySpans(p *plane, axis Axis, line int, meet touchingCards) [][2]int {
	o0, o1 := span(other(axis))
	before := cover(meet.ends[line], o0, o1)
	after := cover(meet.starts[line], o0, o1)
	out := [][2]int{}
	i, j := 0, 0
	for i < len(before) && j < len(after) {
		start := max(before[i][0], after[j][0])
		end := min(before[i][1], after[j][1])
		if end > start {
			out = append(out, [2]int{start, end})
		}
		if before[i][1] < after[j][1] {
			i++
		} else {
			j++
		}
	}
	return out
}

// cover is the spans a set of cards covers on the other axis, sorted and merged.
func cover(cards []*Card, o0, o1 spanKey) [][2]int {
	if len(cards) == 0 {
		return nil
	}
	spans := make([][2]int, len(cards))
	for i, c := range cards {
		spans[i] = [2]int{c.get(o0), c.get(o1)}
	}
	sort.SliceStable(spans, func(a, b int) bool { return spans[a][0] < spans[b][0] })
	out := [][2]int{spans[0]}
	for _, s := range spans {
		last := &out[len(out)-1]
		if s[0] <= last[1] {
			last[1] = max(last[1], s[1])
		} else {
			out = append(out, s)
		}
	}
	return out
}

func isVirtual(read lineSet, line int) bool { return !read.has(line) }

// interiorLines is the interior line indices. The two borders are excluded.
func interiorLines(p *plane, axis Axis) []int {
	a := p.lines(axis)
	out := []int{}
	for k := 1; k < len(a)-1; k++ {
		out = append(out, k)
	}
	return out
}

// Rule is a boundary to draw: one virtual rule per line, plus its solid stretches.
type Rule struct {
	Key     string  `json:"key"`
	Axis    Axis    `json:"axis"`
	Line    int     `json:"line"`
	Virtual bool    `json:"virtual"`
	X       float64 `json:"x"`
	Y       float64 `json:"y"`
	W       float64 `json:"w"`
	H       float64 `json:"h"`
}

// Divider is the hit area for dragging a boundary.
type Divider struct {
	Key  string  `json:"key"`
	Axis Axis    `json:"axis"`
	Line int     `json:"line"`
	X    float64 `json:"x"`
	Y    float64 `json:"y"`
	W    float64 `json:"w"`
	H    float64 `json:"h"`
}

func rules(p *plane) []Rule {
	out := []Rule{}
	f := frameOf(p)
	for _, axis := range axes {
		along := f.of(axis).at
		across := p.width
		if axis == "x" {
			across = p.height
		}
		down := other(axis)
		half := halfCorridor(p, down, linesRead(p, down))
		meet := touching(p, axis)
		read := linesRead(p, axis)
		hold := func(v float64) float64 { return math.Min(math.Max(v, 0), across) }
		for _, line := range interiorLines(p, axis) {
			if isVirtual(read, line) {
				continue
			}
			at := along[line] - 0.5
			name := strconv.Itoa(line)
			if axis == "x" {
				out = append(out, Rule{Key: "vx:" + name, Axis: axis, Line: line, Virtual: true, X: at, Y: 0, W: 1, H: across})
			} else {
				out = append(out, Rule{Key: "vy:" + name, Axis: axis, Line: line, Virtual: true, X: 0, Y: at, W: across, H: 1})
			}
			d := f.of(down)
			for _, s := range boundarySpans(p, axis, line, meet) {
				from, to := s[0], s[1]
				start := hold(d.at[from] + d.lo[from] - half)
				end := hold(d.at[to] - d.hi[to] + half)
				key := ":" + name + ":" + strconv.Itoa(from)
				if axis == "x" {
					out = append(out, Rule{Key: "sx" + key, Axis: axis, Line: line, X: at, Y: start, W: 1, H: end - start})
				} else {
					out = append(out, Rule{Key: "sy" + key, Axis: axis, Line: line, X: start, Y: at, W: end - start, H: 1})
				}
			}
		}
	}
	return out
}

func dividers(p *plane, grabSize float64) []Divider {
	out := []Divider{}
	hit := math.Max(p.gap, grabSize)
	f := frameOf(p)
	for _, axis := range axes {
		along := f.of(axis).at
		down := other(axis)
		meet := touching(p, axis)
		for _, line := range interiorLines(p, axis) {
			d := f.of(down)
			for _, s := range boundarySpans(p, axis, line, meet) {
				from, to := s[0], s[1]
				start := d.at[from] + d.lo[from]
				end := d.at[to] - d.hi[to]
				run := math.Max(0, end-start)
				key := axis + ":" + strconv.Itoa(line) + ":" + strconv.Itoa(from)
				if axis == "x" {
					out = append(out, Divider{Key: key, Axis: axis, Line: line, X: along[line] - hit/2, Y: start, W: hit, H: run})
				} else {
					out = append(out, Divider{Key: key, Axis: axis, Line: line, X: start, Y: along[line] - hit/2, W: run, H: hit})
				}
			}
		}
	}
	return out
}

// ZoneHit is where a drop lands: which card, and which part of it ("centre" or a side).
type ZoneHit struct {
	ID   string `json:"id"`
	Zone string `json:"zone"`
}

// ZoneOptions are the chrome heights of a card, excluded from the drop sides, the fraction of the body each edge claims (default
// 0.25), and a card that always returns centre. A field that is nil is not given.
type ZoneOptions struct {
	HeaderPx   *float64 `json:"headerPx"`
	FooterPx   *float64 `json:"footerPx"`
	Edge       *float64 `json:"edge"`
	CentreOnly *string  `json:"centreOnly"`
}

// zoneAt is where a drop lands. The options are judged before the point: a chrome height that is not a finite number from 0 and an edge
// outside 0..0.5 are refused.
func zoneAt(p *plane, x, y float64, options ZoneOptions) (*ZoneHit, error) {
	header, err := option("headerPx", options.HeaderPx, 0)
	if err != nil {
		return nil, err
	}
	footer, err := option("footerPx", options.FooterPx, 0)
	if err != nil {
		return nil, err
	}
	edge := 0.25
	if options.Edge != nil {
		edge = *options.Edge
	}
	if !finite(edge) || edge < 0 || edge > 0.5 {
		return nil, fmt.Errorf("soksak: edge is %s; use a finite number from 0 to 0.5", jsString(edge))
	}
	if !finite(x) || !finite(y) {
		return nil, nil
	}
	f := frameOf(p)
	for _, card := range p.cards {
		r := rectIn(f, card)
		if x < r.X || x > r.X+r.W || y < r.Y || y > r.Y+r.H {
			continue
		}
		centre := &ZoneHit{ID: card.ID, Zone: "centre"}
		if options.CentreOnly != nil && card.ID == *options.CentreOnly {
			return centre, nil
		}
		top := r.Y + header
		bottom := r.Y + r.H - footer
		if bottom <= top || y < top || y > bottom {
			return centre, nil
		}
		if !(r.W > 0) {
			return centre, nil
		}
		px := (x - r.X) / r.W
		py := (y - top) / (bottom - top)
		if px > edge && px < 1-edge && py > edge && py < 1-edge {
			return centre, nil
		}
		nearest := math.Min(math.Min(px, 1-px), math.Min(py, 1-py))
		zone := "bottom"
		switch nearest {
		case px:
			zone = "left"
		case 1 - px:
			zone = "right"
		case py:
			zone = "top"
		}
		return &ZoneHit{ID: card.ID, Zone: zone}, nil
	}
	return nil, nil
}
