package host

import (
	"context"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// appearancePlatform answers the application appearance with the flag it holds and no other operation of the platform.
type appearancePlatform struct {
	platform.Platform
	dark bool
}

func (p appearancePlatform) ApplicationAppearanceDark() (bool, error) { return p.dark, nil }

// The call appearance answers the mode of the system appearance (docs/spec/hosts.md#application-appearance).
func TestAppearanceCallAnswersTheSystemMode(t *testing.T) {
	previous := system
	system = appearancePlatform{dark: true}
	t.Cleanup(func() { system = previous })
	reply, err := (&Host{}).Appearance(context.Background(), nil)
	if err != nil {
		t.Fatal(err)
	}
	if reply.Mode != "dark" {
		t.Fatalf("Appearance mode = %q, want dark", reply.Mode)
	}
}

// Each change reaches every listener of the process once, and a listener registered later receives only later changes.
func TestAppearanceChangeReachesEachListenerOnce(t *testing.T) {
	previous := appearanceListeners.changed
	appearanceListeners.changed = nil
	t.Cleanup(func() { appearanceListeners.changed = previous })
	var first, second []bool
	if err := WatchSystemAppearance(func(dark bool) { first = append(first, dark) }); err != nil {
		t.Fatal(err)
	}
	(&Host{}).notifyAppearance(true)
	if err := WatchSystemAppearance(func(dark bool) { second = append(second, dark) }); err != nil {
		t.Fatal(err)
	}
	(&Host{}).notifyAppearance(false)
	if len(first) != 2 || first[0] != true || first[1] != false {
		t.Fatalf("first listener got %v, want [true false]", first)
	}
	if len(second) != 1 || second[0] != false {
		t.Fatalf("second listener got %v, want [false]", second)
	}
}
