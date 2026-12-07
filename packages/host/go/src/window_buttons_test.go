package host

import (
	"fmt"
	"reflect"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// buttonsFramework is a framework without a main page that draws the window buttons of its windows itself.
type buttonsFramework struct {
	pagelessFramework
	buttons *drawnButtons
}

func (f buttonsFramework) WindowButtons() WindowButtons { return f.buttons }

// drawnButtons is the title bar of buttonsFramework, which records what the library asks of it.
type drawnButtons struct {
	height float64
	calls  []string
}

func (b *drawnButtons) TitlebarHeight(Frontend) float64 { return b.height }

func (b *drawnButtons) SetTitlebarHeight(_ Frontend, height float64) {
	b.height = height
	b.calls = append(b.calls, fmt.Sprintf("height %v", height))
}

func (b *drawnButtons) WindowControls(Frontend) Rect { return Rect{X: 862, W: 138, H: b.height} }

func (b *drawnButtons) SetDark(_ Frontend, dark bool) {
	b.calls = append(b.calls, fmt.Sprintf("dark %v", dark))
}

// systemTitlebar is an operating system layer whose title bar fails the test: the window of a framework that draws its window
// buttons takes its title bar from the framework alone.
type systemTitlebar struct {
	platform.Platform
	t *testing.T
}

func (p systemTitlebar) TitlebarHeight(platform.Window) (float64, error) {
	p.t.Error("the library read the title bar of the operating system layer")
	return 0, nil
}

func (p systemTitlebar) SetTitlebarHeight(platform.Window, float64) error {
	p.t.Error("the library set the title bar of the operating system layer")
	return nil
}

func (p systemTitlebar) WindowControls(platform.Window) (platform.Rect, error) {
	p.t.Error("the library read the window controls of the operating system layer")
	return platform.Rect{}, nil
}

func (p systemTitlebar) StartPageTitlebar(platform.Window, uint64, float64, func(error)) error {
	p.t.Error("the library started a page title bar of the operating system layer")
	return nil
}

// A framework that draws the window buttons of its windows itself has them fill the first row of the page and take the scheme of
// its theme, so the library sets and reads the title bar and the window controls through the framework, refuses the heights that
// the operating system layer refuses, and gives the framework the scheme of each theme (docs/spec/hosts.md#window-buttons).
// contract: application.window.framework-buttons-own-the-title-bar
func TestAFrameworkThatDrawsTheWindowButtonsOwnsTheTitleBar(t *testing.T) {
	buttons := &drawnButtons{}
	previousFramework, previousSystem := framework, system
	framework, system = buttonsFramework{buttons: buttons}, systemTitlebar{t: t}
	t.Cleanup(func() { framework, system = previousFramework, previousSystem })
	window := &themeWindow{}
	s := &Surfaces{window: window, documents: NewDocuments()}
	s.elements.drawn = true

	if err := s.startTitlebar(Record{}); err != nil {
		t.Fatal(err)
	}
	chrome, err := s.WindowChrome()
	if err != nil {
		t.Fatal(err)
	}
	if want := (Chrome{Controls: Rect{X: 862, W: 138, H: initialTitlebarHeight}, Row: initialTitlebarHeight}); chrome != want {
		t.Fatalf("the chrome of the start is %+v, want %+v", chrome, want)
	}

	chrome, restore, err := titlebarChrome(window, 52)
	if err != nil {
		t.Fatal(err)
	}
	if want := (Chrome{Controls: Rect{X: 862, W: 138, H: 52}, Row: 52}); chrome != want {
		t.Fatalf("the chrome of a row of 52 is %+v, want %+v", chrome, want)
	}
	if err := restore(); err != nil {
		t.Fatal(err)
	}
	if _, _, err := titlebarChrome(window, 20); err == nil || err.Error() != "title bar height must be a finite number from 32 through 200 points" {
		t.Fatalf("a row of 20 answered %v, want the refusal of the height", err)
	}

	for _, scheme := range []string{"dark", "light"} {
		if err := s.SetTheme(Theme{Scheme: scheme, Tokens: map[string]string{}}); err != nil {
			t.Fatal(err)
		}
	}
	want := []string{
		fmt.Sprintf("height %v", initialTitlebarHeight), "height 52", fmt.Sprintf("height %v", initialTitlebarHeight),
		"dark true", "dark false",
	}
	if !reflect.DeepEqual(buttons.calls, want) {
		t.Fatalf("the buttons of the framework received %q, want %q", buttons.calls, want)
	}
}
