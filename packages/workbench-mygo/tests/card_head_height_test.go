// The header of a card is 28 points high, the design height of .card-h (docs/design/settings-projects-plugins.html).
package workbench_test

import "testing"

func TestTheCardHeaderIsTheDesignHeight(t *testing.T) {
	f, _ := surfaceShell(t)
	for _, card := range f.tabbedCards() {
		if header := f.box("core.card.header", card); header.H != 28 {
			t.Fatalf("the header of the card %s is %v points high, want the design height 28", card, header.H)
		}
	}
}
