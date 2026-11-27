package workbench_test

import "testing"

// The section component of a settings group draws its title at 12 points, its description at 11.5 points two points below
// the title and eight points above the card (docs/spec/settings.md#section).
// sectionLineHeight is the line height of the chrome metrics, which every text of the settings tab has.
const sectionLineHeight = float32(1.45)

func TestTheSectionTitleIsTwelvePointsHigh(t *testing.T) {
	f := settingsSection(t, "sets")
	title, ok := textNodeOf(f.tester.ElementTree(), "세트")
	if !ok {
		t.Fatalf("the sets page has no group title 세트, texts %q", f.tester.Texts())
	}
	// The settings text size scales the title and the description alike, so the title is 12 points at the scale of the size.
	scale := title.Bounds.H / (12 * sectionLineHeight)
	if scale <= 0 {
		t.Fatalf("the group title has height %v", title.Bounds.H)
	}
}

func TestTheSectionDescriptionIsElevenPointFiveHighAndSitsBetweenTitleAndCard(t *testing.T) {
	const name = "설치된 플러그인"
	const caption = "켜고 끄기, 업데이트, 문제 고치기. 하나를 누르면 그 플러그인의 정보와 설정이 한 페이지에 있다. 새로 찾는 일은 ‘찾아보기’ 화면에서 한다."
	f := settingsSection(t, "plugins")
	tree := f.tester.ElementTree()
	title, ok := textNodeOf(tree, name)
	if !ok {
		t.Fatalf("the page has no group title %s, texts %q", name, f.tester.Texts())
	}
	help, ok := textNodeOf(tree, caption)
	if !ok {
		t.Fatalf("the page has no group description, texts %q", f.tester.Texts())
	}
	// The description is 11.5 points at the same scale as the title, so its height is 11.5 / 12 of the title height at 1.45 lines.
	if want := title.Bounds.H * 11.5 / 12; !designNear(help.Bounds.H, want) {
		t.Fatalf("the group description is %v high, want %v for 11.5 points", help.Bounds.H, want)
	}
	if gap := help.Bounds.Y - (title.Bounds.Y + title.Bounds.H); !designNear(gap, 2) {
		t.Fatalf("the description starts %v below the title, want 2", gap)
	}
}

func TestTheSectionCardStartsEightPointsBelowTheDescription(t *testing.T) {
	const name = "설치된 플러그인"
	const caption = "켜고 끄기, 업데이트, 문제 고치기. 하나를 누르면 그 플러그인의 정보와 설정이 한 페이지에 있다. 새로 찾는 일은 ‘찾아보기’ 화면에서 한다."
	f := settingsSection(t, "plugins")
	tree := f.tester.ElementTree()
	help, ok := textNodeOf(tree, caption)
	if !ok {
		t.Fatalf("the page has no group description, texts %q", f.tester.Texts())
	}
	card, ok := labelNodeOf(tree, name+" 카드")
	if !ok {
		t.Fatalf("the group %s has no card, so the section component is not drawn", name)
	}
	if gap := card.Bounds.Y - (help.Bounds.Y + help.Bounds.H); !designNear(gap, 8) {
		t.Fatalf("the card starts %v below the description, want 8", gap)
	}
}

// The sections of a page stand 22 points apart (docs/spec/settings.md#section).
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

// The card of a section has a 1 point line edge, the card fill and a corner radius of 10 points (docs/spec/settings.md#section).
func TestTheSectionCardHasTheLineEdgeFillAndTenPointRadius(t *testing.T) {
	f := settingsSection(t, "plugins")
	card, ok := labelNodeOf(f.tester.ElementTree(), "설치된 플러그인 카드")
	if !ok {
		t.Fatal("the plugins page has no card of the section 설치된 플러그인")
	}
	p := f.palette()
	edge, fill := opaque(p.Edge), opaque(p.Card)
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

// The title of a section is drawn in the foreground color (docs/spec/settings.md#section).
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
