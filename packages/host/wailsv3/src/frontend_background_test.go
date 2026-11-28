package adapter

import "testing"

// The Wails Frontend port refuses each value that the shared check refuses, before the window changes, and the window colour of an
// accepted value is the colour of its digits.
// contract: window.background.port-refuses-non-rrggbb
func TestTheWailsFrontendRefusesEachValueThatIsNotHex(t *testing.T) {
	for _, color := range []string{"red", "rgb(1,2,3)", "#fff", "#gg0000", "light-dark(#000000,#ffffff)"} {
		if _, err := backgroundRGBA(color); err == nil {
			t.Errorf("background %q was accepted, want a refusal", color)
		}
	}
	rgba, err := backgroundRGBA("#1a2b3c")
	if err != nil {
		t.Fatalf("background #1a2b3c was refused: %v", err)
	}
	if rgba.Red != 0x1a || rgba.Green != 0x2b || rgba.Blue != 0x3c {
		t.Fatalf("background #1a2b3c became %+v", rgba)
	}
}
