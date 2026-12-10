package workbench_test

import (
	"math"
	"testing"

	"github.com/egoist/mygo/ui"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The section component of a settings group draws its title at 12 points, its description at 11.5 points two points below
// the title and eight points above the card (docs/spec/settings.md#rows).
// sectionLineHeight is the line height of the chrome metrics, which every text of the settings tab has.
const sectionLineHeight = float32(1.45)

// sectionTextGaps returns the bottom paddings of the title and of the description of a section, set-grp-t-gap and set-grp-d-gap: the
// components hold the gap below their text as their padding, so the box of each text is its lines and that gap (controlsSectionTitle,
// controlsSectionDescription of docs/spec/components/controls.json).
func sectionTextGaps(t *testing.T) (title, description float32) {
	t.Helper()
	declared, err := workbench.ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	return float32(declared.ChromeNumber("set-grp-t-gap", "px")), float32(declared.ChromeNumber("set-grp-d-gap", "px"))
}

// sectionGroupOf returns the group column of a section: the element named name that holds the card of the section, so the title and the
// description of the section are read inside it, not the heading of the page that repeats the same text.
func sectionGroupOf(nodes []ui.ElementNode, name string) (ui.ElementNode, bool) {
	for _, node := range nodes {
		if node.Label == name && len(node.Children) > 0 {
			if _, ok := labelNodeOf(node.Children, name+" 카드"); ok {
				return node, true
			}
		}
		if found, ok := sectionGroupOf(node.Children, name); ok {
			return found, true
		}
	}
	return ui.ElementNode{}, false
}

func TestTheSectionTitleIsTwelvePointsHigh(t *testing.T) {
	const name = "프로젝트 폴더"
	f := settingsSection(t, "workspace")
	group, ok := sectionGroupOf(f.tester.ElementTree(), name)
	if !ok {
		t.Fatalf("the sets page has no section %s with a card, texts %q", name, f.tester.Texts())
	}
	title, ok := textNodeOf(group.Children, name)
	if !ok {
		t.Fatalf("the section %s has no title", name)
	}
	// The title is 12 points at the chrome line height of 1.45, above its gap.
	titleGap, _ := sectionTextGaps(t)
	if want := 12 * sectionLineHeight; !designNear(title.Bounds.H-titleGap, want) {
		t.Fatalf("the section title is %v high above its gap %v, want %v for 12 points", title.Bounds.H-titleGap, titleGap, want)
	}
}

func TestTheSectionDescriptionIsElevenPointFiveHighAndSitsBetweenTitleAndCard(t *testing.T) {
	const name = "설치된 플러그인"
	const caption = "켜고 끄기, 업데이트, 문제 고치기. 하나를 누르면 그 플러그인의 정보와 설정이 한 페이지에 있다. 새로 찾는 일은 ‘찾아보기’ 화면에서 한다."
	f := settingsSection(t, "plugins")
	group, ok := sectionGroupOf(f.tester.ElementTree(), name)
	if !ok {
		t.Fatalf("the plugins page has no section %s with a card, texts %q", name, f.tester.Texts())
	}
	title, ok := textNodeOf(group.Children, name)
	if !ok {
		t.Fatalf("the section %s has no title", name)
	}
	help, ok := textNodeOf(group.Children, caption)
	if !ok {
		t.Fatalf("the section %s has no description, texts %q", name, f.tester.Texts())
	}
	// The description is 11.5 points at the line height of 1.45, above its gap. It wraps at the description width, so each of its lines is
	// one line high.
	titleGap, descriptionGap := sectionTextGaps(t)
	text := help.Bounds.H - descriptionGap
	lines := float32(math.Round(float64(text / (11.5 * sectionLineHeight))))
	if lines < 1 {
		t.Fatalf("the description is %v high above its gap, less than one line of 11.5 points", text)
	}
	if want := 11.5 * sectionLineHeight; !designNear(text/lines, want) {
		t.Fatalf("each of the %v lines of the description is %v high, want %v for 11.5 points", lines, text/lines, want)
	}
	// The description starts 2 points below the lines of the title: the box of the title ends with that gap.
	if gap := help.Bounds.Y - (title.Bounds.Y + title.Bounds.H - titleGap); !designNear(gap, 2) || !designNear(titleGap, 2) {
		t.Fatalf("the description starts %v below the title, want 2", gap)
	}
}

// The first part of a section starts 8 points below its description. On Installed that part is the tool row, which stands before the card
// of the rows, and the card starts under the tool row (docs/spec/settings.md#installed).
func TestTheSectionCardStartsEightPointsBelowTheDescription(t *testing.T) {
	const name = "설치된 플러그인"
	const caption = "켜고 끄기, 업데이트, 문제 고치기. 하나를 누르면 그 플러그인의 정보와 설정이 한 페이지에 있다. 새로 찾는 일은 ‘찾아보기’ 화면에서 한다."
	f := settingsSection(t, "plugins")
	group, ok := sectionGroupOf(f.tester.ElementTree(), name)
	if !ok {
		t.Fatalf("the plugins page has no section %s with a card, texts %q", name, f.tester.Texts())
	}
	help, ok := textNodeOf(group.Children, caption)
	if !ok {
		t.Fatalf("the section %s has no description, texts %q", name, f.tester.Texts())
	}
	card, ok := labelNodeOf(group.Children, name+" 카드")
	if !ok {
		t.Fatalf("the group %s has no card, so the section component is not drawn", name)
	}
	search := exposedNodeOf(f, "core.settings-tab.search-box", "core.settings-tab.search").Bounds
	// The box of the description ends with its gap of 8 points, so the tool row starts at its end, 8 points below its lines.
	_, descriptionGap := sectionTextGaps(t)
	if gap := search.Y - (help.Bounds.Y + help.Bounds.H - descriptionGap); !designNear(gap, 8) || !designNear(search.Y, help.Bounds.Y+help.Bounds.H) {
		t.Fatalf("the tool row starts %v below the description, want 8", gap)
	}
	if card.Bounds.Y < search.Y+search.H {
		t.Fatalf("the card %+v starts above the end of the tool row %+v", card.Bounds, search)
	}
}

// The sections of a page stand 22 points apart (docs/spec/settings.md#rows).
func TestTheSectionsOfAPageStandTwentyTwoPointsApart(t *testing.T) {
	f := settingsSection(t, "workspace")
	tree := f.tester.ElementTree()
	first, ok := labelNodeOf(tree, "프로젝트 폴더")
	if !ok {
		t.Fatalf("the workspace page has no section 프로젝트 폴더, texts %q", f.tester.Texts())
	}
	second, ok := labelNodeOf(tree, "위치")
	if !ok {
		t.Fatal("the workspace page has no section 위치")
	}
	if gap := second.Bounds.Y - (first.Bounds.Y + first.Bounds.H); !designNear(gap, 22) {
		t.Fatalf("the section 위치 starts %v below 프로젝트 폴더, want 22", gap)
	}
}

// The card of a section has a 1 point edge in the rule color (.c-card of the design), the card fill and a corner radius of 10 points (docs/spec/settings.md#rows).
func TestTheSectionCardHasTheLineEdgeFillAndTenPointRadius(t *testing.T) {
	f := settingsSection(t, "plugins")
	card, ok := labelNodeOf(f.tester.ElementTree(), "설치된 플러그인 카드")
	if !ok {
		t.Fatal("the plugins page has no card of the section 설치된 플러그인")
	}
	p := f.palette()
	edge, fill := opaque(p.Rule), opaque(p.Card)
	if got := f.pixelOf(card.Bounds.X+0.5, card.Bounds.Y+card.Bounds.H/2); !near(got, edge) {
		t.Fatalf("the left edge of the card is %v, want the line %v", got, edge)
	}
	if got := f.pixelOf(card.Bounds.X+card.Bounds.W/2, card.Bounds.Y+4); !near(got, fill) {
		t.Fatalf("the fill of the card is %v, want %v", got, fill)
	}
	// A corner of radius 10 points passes its arc through three points in from each side on the diagonal, where the line is drawn, so that
	// point is not the fill; a corner of radius 6 would leave it filled. A point six points in is inside both arcs.
	if got := f.pixelOf(card.Bounds.X+3, card.Bounds.Y+3); near(got, fill) {
		t.Fatalf("the corner of the card is filled at three points in, so its radius is below 10: %v", got)
	}
	if got := f.pixelOf(card.Bounds.X+6, card.Bounds.Y+6); !near(got, fill) {
		t.Fatalf("the card is not filled at six points in: %v, want %v", got, fill)
	}
}

// The title of a section is drawn in the foreground color (docs/spec/settings.md#rows).
func TestTheSectionTitleIsDrawnInTheForeground(t *testing.T) {
	f := settingsSection(t, "plugins")
	title, ok := textNodeOf(f.tester.ElementTree(), "설치된 플러그인")
	if !ok {
		t.Fatal("the plugins page has no section title 설치된 플러그인")
	}
	fg := opaque(f.palette().Fg)
	brightest := 0
	for y := title.Bounds.Y; y < title.Bounds.Y+title.Bounds.H; y++ {
		for x := title.Bounds.X; x < title.Bounds.X+title.Bounds.W; x++ {
			brightest = max(brightest, int(f.pixelOf(x, y).R))
		}
	}
	if int(fg.R)-brightest > 7 {
		t.Fatalf("the brightest pixel of the title is red %d, want the foreground %d", brightest, fg.R)
	}
}
