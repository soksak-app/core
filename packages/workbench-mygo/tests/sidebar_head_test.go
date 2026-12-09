// The head of each window sidebar shows its placement number, and the edge of a hidden side with a choice shows its + <side> button
// (docs/spec/external-sidebars.md#sidebar-head-and-edge).
package workbench_test

import (
	"image/color"
	"math"
	"slices"
	"strconv"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// headRow is the height of the head row of a window sidebar, the chrome metric head-h that the head shares with a card header.
func headRow(t *testing.T) float32 {
	t.Helper()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	head, ok := declared.Metric("head-h")
	if !ok {
		t.Fatal("the chrome metric head-h is not declared")
	}
	return float32(head)
}

// headBadge is the order badge of the head of a window sidebar as a test reads it: its text and its box.
type headBadge struct {
	Text   string
	Bounds ui.Rect
}

// orderBadge returns the order badge of the head of the window sidebar side through the declared element core.sidebar.head, as the
// exposure declares no element of the badge (packages/workbench/exposure.json): the badge is the first item of the head, so its text
// leads the text of the head, and its box starts at the padding card-head-pad of the head, order-badge-min high and centered in the
// head. One digit at size-caption with the padding u-2 on each side is narrower than order-badge-min, so the box is order-badge-min wide
// (the generated sidebarHeadOrder of docs/spec/components/sidebar.json; docs/spec/external-sidebars.md#sidebar-head-and-edge).
func orderBadge(t *testing.T, tt *ui.Tester, side string) headBadge {
	t.Helper()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	pad, ok := declared.Metric("card-head-pad")
	if !ok {
		t.Fatal("the chrome metric card-head-pad is not declared")
	}
	minimum, ok := declared.Metric("order-badge-min")
	if !ok {
		t.Fatal("the chrome metric order-badge-min is not declared")
	}
	head := element(t, tt, "core.sidebar.head", side)
	digits := 0
	for digits < len(head.Text) && head.Text[digits] >= '0' && head.Text[digits] <= '9' {
		digits++
	}
	if digits == 0 {
		t.Fatalf("the text of the head of the %s sidebar is %q, which no order number leads", side, head.Text)
	}
	size := float32(minimum)
	box := ui.Rect{X: head.Bounds.X + float32(pad), Y: head.Bounds.Y + (head.Bounds.H-size)/2, W: size, H: size}
	return headBadge{Text: head.Text[:digits], Bounds: box}
}

// The head of each drawn window sidebar shows the position of its side in sidebarOrder, counted from 1.
func TestTheHeadOfAWindowSidebarShowsItsPlacementNumber(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"sidebarOrder": []string{"right", "bottom", "left", "top"}}, "scope": "common"})
	if text := orderBadge(t, f.tester, "left").Text; text != "3" {
		t.Fatalf("the head of the left sidebar shows %q, want its place 3", text)
	}
	if text := orderBadge(t, f.tester, "right").Text; text != "1" {
		t.Fatalf("the head of the right sidebar shows %q, want its place 1", text)
	}
}

// The order number of the head is drawn in the text color fg, as the design shows the badge (docs/spec/external-sidebars.md#sidebar-head-and-edge).
func TestTheHeadNumberIsDrawnInTheTextColor(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.settle()
	fg := themeToken(t, "midnight", "dark", "fg")
	box := orderBadge(t, f.tester, "left").Bounds
	near := func(a, b color.RGBA) bool {
		d := func(x, y uint8) bool { return int(x)-int(y) < 24 && int(y)-int(x) < 24 }
		return d(a.R, b.R) && d(a.G, b.G) && d(a.B, b.B)
	}
	for y := box.Y; y < box.Y+box.H; y++ {
		for x := box.X; x < box.X+box.W; x++ {
			if near(f.pixelOf(x, y), fg) {
				return
			}
		}
	}
	t.Fatalf("no pixel of the head number of the left sidebar is the text color %v", fg)
}

// closeTo reports whether every channel of a and b differs by at most tolerance.
func closeTo(a, b color.RGBA, tolerance int) bool {
	d := func(x, y uint8) bool { return int(x)-int(y) <= tolerance && int(y)-int(x) <= tolerance }
	return d(a.R, b.R) && d(a.G, b.G) && d(a.B, b.B)
}

// softTokenOf returns the color of a theme token written with an alpha channel, as #rrggbbaa, and its alpha as a fraction.
func softTokenOf(t *testing.T, name, mode, token string) (color.RGBA, float64) {
	t.Helper()
	for _, theme := range declaredThemes(t) {
		if theme["name"] == name {
			hex := theme[mode].(map[string]any)[token].(string)
			if len(hex) != 9 {
				t.Fatalf("the token %s is %q, not #rrggbbaa", token, hex)
			}
			channel := func(at int) uint8 {
				v, err := strconv.ParseUint(hex[at:at+2], 16, 8)
				if err != nil {
					t.Fatal(err)
				}
				return uint8(v)
			}
			alpha, _ := strconv.ParseUint(hex[7:9], 16, 8)
			return color.RGBA{channel(1), channel(3), channel(5), 255}, float64(alpha) / 255
		}
	}
	t.Fatalf("no theme %s", name)
	return color.RGBA{}, 0
}

// The box of the order number is filled with the accent-soft token over the card, as the order badge of the design
// (docs/spec/external-sidebars.md#sidebar-head-and-edge).
func TestTheHeadNumberBoxIsFilledWithTheAccentSoftToken(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.settle()
	card := themeToken(t, "midnight", "dark", "card")
	soft, alpha := softTokenOf(t, "midnight", "dark", "acc-soft")
	mix := func(under, over uint8) uint8 { return uint8(float64(under)*(1-alpha) + float64(over)*alpha + 0.5) }
	want := color.RGBA{mix(card.R, soft.R), mix(card.G, soft.G), mix(card.B, soft.B), 255}
	box := orderBadge(t, f.tester, "left").Bounds
	if at := f.pixelOf(box.X+1, box.Y+box.H/2); !closeTo(at, want, 6) {
		t.Fatalf("the box of the head number is %v, want the accent-soft token over the card %v", at, want)
	}
}

// The box of the order number is the declared minimum height, and its corner is rounded: the fill covers the straight top and bottom
// edges of the box, the card shows above and below them and at the corner outside the radius.
func TestTheHeadNumberBoxHasTheDeclaredHeightAndRadius(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	f.run("core.settings.theme", map[string]any{"name": "midnight", "mode": "dark"})
	f.settle()
	card := themeToken(t, "midnight", "dark", "card")
	box := orderBadge(t, f.tester, "left").Bounds
	edge := box.X + box.W/4
	for _, y := range []float32{box.Y, box.Y + box.H - 1} {
		if at := f.pixelOf(edge, y); closeTo(at, card, 6) {
			t.Fatalf("the head number box is not filled at %v of its %v points height: %v is the card", y-box.Y, box.H, at)
		}
	}
	for _, y := range []float32{box.Y - 1, box.Y + box.H} {
		if at := f.pixelOf(edge, y); !closeTo(at, card, 6) {
			t.Fatalf("the head number box is filled at %v outside its declared height %v: %v, want the card %v", y-box.Y, box.H, at, card)
		}
	}
	if corner := f.pixelOf(box.X, box.Y); !closeTo(corner, card, 6) {
		t.Fatalf("the corner of the head number box is %v, want the card %v outside the rounded corner", corner, card)
	}
}

// The × of the head shows while the pointer is over its sidebar, and it turns the sidebar off.
func TestTheFoldOfTheHeadShowsOverItsSidebarAndTurnsItOff(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	left, right := f.box("core.card", "left"), f.box("core.card", "right")
	if f.has("core.sidebar.fold", "left") {
		t.Fatal("the fold of the left sidebar shows while the pointer is elsewhere")
	}
	f.tester.Move(left.X+left.W/2, left.Y+left.H/2)
	f.settle()
	if !f.has("core.sidebar.fold", "left") {
		t.Fatal("the fold of the left sidebar does not show while the pointer is over it")
	}
	f.tester.Move(right.X+right.W/2, right.Y+right.H/2)
	f.settle()
	if f.has("core.sidebar.fold", "left") {
		t.Fatal("the fold of the left sidebar stays while the pointer is over another sidebar")
	}
	f.tester.Move(left.X+left.W/2, left.Y+left.H/2)
	f.settle()
	f.click("core.sidebar.fold", "left")
	if f.has("core.card", "left") {
		t.Fatal("the left sidebar still stands after its fold")
	}
	if !f.has("core.card", "right") {
		t.Fatal("the right sidebar went with the left one")
	}
}

// A hidden side that has a choice shows its + <side> button while the pointer is over its edge, and the button shows the side.
func TestAHiddenSideWithAChoiceShowsItsEdgeButtonOverItsEdge(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	f.run("core.settings.set", map[string]any{"patch": map[string]any{"left": false}, "scope": "common"})
	if f.has("core.sidebar.edge", "left") {
		t.Fatal("the edge of the left side shows while the pointer is elsewhere")
	}
	f.tester.Move(4, 400)
	f.settle()
	if text := element(t, f.tester, "core.sidebar.edge", "left").Text; text != "왼쪽" {
		t.Fatalf("the edge button of the left side says %q", text)
	}
	if f.has("core.sidebar.edge", "right") || f.has("core.sidebar.edge", "top") {
		t.Fatal("an edge shows for a shown side or for a side without a choice")
	}
	f.click("core.sidebar.edge", "left")
	if !f.has("core.card", "left") {
		t.Fatal("the left sidebar does not stand after its edge button")
	}
	if f.has("core.sidebar.edge", "left") {
		t.Fatal("the edge of a shown side still shows")
	}
}

// The head is the top row of a window sidebar: it stands above the set, and it shows the name of the set and the layout badge Tab or
// List beside its place (docs/spec/external-sidebars.md#sidebar-head-and-edge).
func TestTheHeadOfAWindowSidebarStandsAtItsTopWithTheSetNameAndBadge(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	card, head := f.box("core.card", "left"), f.box("core.sidebar.head", "left")
	top := card.Y + cardBorder
	if head.Y < top || head.Y+head.H > top+headRow(t) {
		t.Fatalf("the head of the left sidebar is at y %v to %v, want inside the top row from y %v of %v", head.Y, head.Y+head.H, top, headRow(t))
	}
	texts := f.tester.Texts()
	if !slices.Contains(texts, "탐색기") {
		t.Fatalf("the head shows no set name 파일: %q", texts)
	}
	if !slices.Contains(texts, "목록") {
		t.Fatalf("the head shows no list badge 목록: %q", texts)
	}
}

// The head text of a window sidebar is the design text: the name is 11 px at the base size in the mono font at weight 600
// (docs/design/settings-projects-plugins.html, .sb-h). The layout word is the generated sidebarHeadLayout, which reads the scale.
func TestTheHeadTextDeclaresItsSizeWeightAndFont(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	if size, ok := declared.Metric("sidebar-head-at-base"); !ok || size != 11 {
		t.Fatalf("the chrome metric sidebar-head-at-base is %v (declared %v), want 11", size, ok)
	}
	if weight, ok := declared.Metric("sidebar-head-weight"); !ok || weight != 600 {
		t.Fatalf("the chrome metric sidebar-head-weight is %v (declared %v), want 600", weight, ok)
	}
	if font := declared.ChromeValue("sidebar-head-font"); font != "mono-system" {
		t.Fatalf("the head font is %q, want the font id mono-system", font)
	}
}

// The caption of a section in a list sidebar is the design caption: 10.5 px at the base size in the mono font at weight 600, in fg3
// (docs/design/settings-projects-plugins.html, .sb-sec).
func TestTheSectionCaptionDeclaresItsSizeWeightAndFont(t *testing.T) {
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	if size, ok := declared.Metric("sidebar-section-at-base"); !ok || size != 10.5 {
		t.Fatalf("the chrome metric sidebar-section-at-base is %v (declared %v), want 10.5", size, ok)
	}
	if weight, ok := declared.Metric("sidebar-section-weight"); !ok || weight != 600 {
		t.Fatalf("the chrome metric sidebar-section-weight is %v (declared %v), want 600", weight, ok)
	}
	if font := declared.ChromeValue("sidebar-section-font"); font != "mono-system" {
		t.Fatalf("the section caption font is %q, want the font id mono-system", font)
	}
}

// setNameWidth is the width of the text of a set name in the head of a window sidebar, measured with the size, weight and font
// that the head draws it with: the settings size scaled from sidebar-head-at-base, sidebar-head-weight and sidebar-head-font.
func setNameWidth(t *testing.T, f *shellFixture, name string) float32 {
	t.Helper()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	atBase, ok := declared.Metric("sidebar-head-at-base")
	if !ok {
		t.Fatal("the chrome metric sidebar-head-at-base is not declared")
	}
	base, ok := declared.Metric("text-base")
	if !ok {
		t.Fatal("the chrome metric text-base is not declared")
	}
	weight, ok := declared.Metric("sidebar-head-weight")
	if !ok {
		t.Fatal("the chrome metric sidebar-head-weight is not declared")
	}
	catalog, err := workbench.ReadSettingsCatalog()
	if err != nil {
		t.Fatal(err)
	}
	font, ok := catalog.FontStack(declared.ChromeValue("sidebar-head-font"))
	if !ok {
		t.Fatal("the sidebar head font is not in the font catalog")
	}
	size := status[map[string]any](t, f, "core.settings")["values"].(map[string]any)["size"].(float64)
	var width float32
	ui.NewTester(func(c *ui.Context) {
		width, _ = c.MeasureText(0, ui.Span{Text: name, Font: font, Size: float32(size * atBase / base), Weight: int(weight)})
	}, 400, 300).Frame()
	return width
}

// sidebarHeadGap is the gap between the items of the head of a window sidebar, the chrome metric sidebar-head-gap of the design .sb-h.
func sidebarHeadGap(t *testing.T) float32 {
	t.Helper()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	gap, ok := declared.Metric("sidebar-head-gap")
	if !ok {
		t.Fatal("the chrome metric sidebar-head-gap is not declared")
	}
	return float32(gap)
}

// The set name of the head is drawn at its text width, so the space after it stays free for the layout word and the spacer
// (docs/design/settings-projects-plugins.html, .sb-h: the name is a flex item of its natural width).
func TestTheSetNameOfTheHeadIsDrawnAtItsTextWidth(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	name, ok := f.tester.Find("탐색기")
	if !ok {
		t.Fatalf("the head shows no set name 탐색기: %q", f.tester.Texts())
	}
	if want := setNameWidth(t, f, "탐색기"); !designNear(name.W, want) {
		t.Fatalf("the set name is %v wide, want its text width %v: the name takes the space of the layout word and the spacer", name.W, want)
	}
}

// The layout word follows the set name at the head gap, as the design places the word after the name and before the spacer
// (docs/design/settings-projects-plugins.html, .c-desc).
func TestTheLayoutWordFollowsTheSetNameAtTheHeadGap(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	name, _ := f.tester.Find("탐색기")
	word, ok := f.tester.Find("목록")
	if !ok {
		t.Fatalf("the head shows no layout word 목록: %q", f.tester.Texts())
	}
	want := name.X + setNameWidth(t, f, "탐색기") + sidebarHeadGap(t)
	if !designNear(word.X, want) {
		t.Fatalf("the layout word starts at x %v, want x %v: the word follows the text of the set name at the head gap", word.X, want)
	}
}

// The hide button stands at the end of the head with the spacer before it, so the space between the layout word and the button
// is more than the head gap (docs/design/settings-projects-plugins.html, .sp{flex:1}).
func TestTheSpacerLeavesFreeSpaceBeforeTheHideButton(t *testing.T) {
	f, _ := surfaceShellOf(t, sidebarsInstalled)
	left := f.box("core.card", "left")
	f.tester.Move(left.X+left.W/2, left.Y+left.H/2)
	f.settle()
	fold := f.box("core.sidebar.fold", "left")
	word, ok := f.tester.Find("목록")
	if !ok {
		t.Fatalf("the head shows no layout word 목록: %q", f.tester.Texts())
	}
	if free := fold.X - (word.X + word.W); free <= sidebarHeadGap(t) {
		t.Fatalf("the hide button starts %v after the layout word, want more than the head gap %v: the spacer adds no free space", free, sidebarHeadGap(t))
	}
}

// sectionCaption is the height of the caption of a section of a list set at the base size: the design .sb-sec margins
// sidebar-section-mt and sidebar-section-mb around one line of sidebar-section-at-base at sidebar-section-line, a line box of whole
// points as WebKit lays it out.
func sectionCaption(t *testing.T) float32 {
	t.Helper()
	declared, err := workbench.Declared()
	if err != nil {
		t.Fatal(err)
	}
	line, err := strconv.ParseFloat(declared.ChromeValue("sidebar-section-line"), 64)
	if err != nil {
		t.Fatalf("the chrome metric sidebar-section-line is no number: %v", err)
	}
	size, err := strconv.ParseFloat(declared.ChromeValue("sidebar-section-at-base"), 64)
	if err != nil {
		t.Fatalf("the chrome metric sidebar-section-at-base is no number: %v", err)
	}
	return float32(declared.ChromeNumber("sidebar-section-mt", "px") + math.Floor(size*line+1e-3) + declared.ChromeNumber("sidebar-section-mb", "px"))
}
