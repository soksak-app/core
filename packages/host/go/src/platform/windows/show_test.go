package windows

import "testing"

// contract: platform.windows.show.only-foreground-shows-with-activation
func TestOnlyTheForegroundShowsWithActivation(t *testing.T) {
	if got := showCommand(true); got != swShow {
		t.Fatalf("command %d, want %d", got, swShow)
	}
	if got := showCommand(false); got != swShowNoActivate {
		t.Fatalf("command %d, want %d", got, swShowNoActivate)
	}
}

// contract: platform.windows.minimize.asks-only-a-change
func TestMinimizeAsksOnlyTheChangeOfTheState(t *testing.T) {
	for _, c := range []struct {
		minimized, iconic bool
		want              int
	}{{true, false, swMinimize}, {false, true, swRestore}, {true, true, 0}, {false, false, 0}} {
		if got := minimizeCommand(c.minimized, c.iconic); got != c.want {
			t.Fatalf("minimized %v of an iconic %v window: command %d, want %d", c.minimized, c.iconic, got, c.want)
		}
	}
}
