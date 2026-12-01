// Checks the order in which the surface synchronization places the window cover in the begun layout before its title bar and surfaces, and that a layout that started is not left when it fails.
package host_test

import (
	"errors"
	"reflect"
	"strings"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
)

// contract: surfaces.sync.failure-leaves-no-begun-layout
func TestRefusedWindowOverlayCancelsTheBegunLayout(t *testing.T) {
	var calls []string
	err := host.ApplyOrCancel(host.OverlaysThenTitlebar(func() error {
		calls = append(calls, "overlays")
		return errors.New("overlay refused")
	}, func() (func() error, error) {
		calls = append(calls, "titlebar")
		return func() error { return nil }, nil
	}), func() error {
		calls = append(calls, "steps")
		return nil
	}, func() error {
		calls = append(calls, "cancel")
		return nil
	})
	if err == nil || err.Error() != "overlay refused" || !reflect.DeepEqual(calls, []string{"overlays", "cancel"}) {
		t.Fatalf("a refused overlay in the begun layout = %v, calls %v", err, calls)
	}
	calls = nil
	if err := host.ApplyOrCancel(host.OverlaysThenTitlebar(func() error {
		calls = append(calls, "overlays")
		return nil
	}, func() (func() error, error) {
		calls = append(calls, "titlebar")
		return func() error { return nil }, nil
	}), func() error {
		calls = append(calls, "steps")
		return nil
	}, func() error {
		t.Fatal("a successful layout cancelled")
		return nil
	}); err != nil || !reflect.DeepEqual(calls, []string{"overlays", "titlebar", "steps"}) {
		t.Fatalf("the overlays of the begun layout = %v, calls %v", err, calls)
	}
}

// contract: surfaces.sync.failure-leaves-no-begun-layout
func TestFailedSurfaceStepCancelsBegunLayout(t *testing.T) {
	var calls []string
	err := host.ApplyOrCancel(func() (func() error, error) {
		calls = append(calls, "titlebar")
		return func() error {
			calls = append(calls, "restore")
			return nil
		}, nil
	}, func() error {
		calls = append(calls, "steps")
		return errors.New("surface failed")
	}, func() error {
		calls = append(calls, "cancel")
		return nil
	})
	if err == nil || err.Error() != "surface failed" || !reflect.DeepEqual(calls, []string{"titlebar", "steps", "restore", "cancel"}) {
		t.Fatalf("ApplyOrCancel = %v, calls %v", err, calls)
	}
	if err := host.ApplyOrCancel(func() (func() error, error) { return func() error { return nil }, nil }, func() error { return nil }, func() error {
		t.Fatal("a successful step cancelled the layout")
		return nil
	}); err != nil {
		t.Fatalf("ApplyOrCancel = %v", err)
	}
}

// contract: surfaces.sync.titlebar.set-in-begun-layout
func TestTitlebarIsSetInTheBegunLayoutBeforeTheSurfaces(t *testing.T) {
	var calls []string
	step := func(name string, err error) func() error {
		return func() error {
			calls = append(calls, name)
			return err
		}
	}
	titlebar := func(err, restoreErr error) func() (func() error, error) {
		return func() (func() error, error) {
			calls = append(calls, "titlebar")
			return step("restore", restoreErr), err
		}
	}
	if err := host.ApplyOrCancel(titlebar(nil, nil), step("surfaces", nil), step("cancel", nil)); err != nil {
		t.Fatalf("ApplyOrCancel = %v", err)
	}
	if want := []string{"titlebar", "surfaces"}; !reflect.DeepEqual(calls, want) {
		t.Fatalf("calls %v, want %v", calls, want)
	}
	calls = nil
	const refused = "the window has no standard buttons or content view for a title bar"
	err := host.ApplyOrCancel(titlebar(errors.New(refused), nil), step("surfaces", nil), step("cancel", nil))
	if err == nil || err.Error() != refused {
		t.Fatalf("ApplyOrCancel = %v, want %q", err, refused)
	}
	if want := []string{"titlebar", "cancel"}; !reflect.DeepEqual(calls, want) {
		t.Fatalf("a refused title bar made the calls %v, want %v", calls, want)
	}
	calls = nil
	err = host.ApplyOrCancel(titlebar(nil, nil), step("surfaces", errors.New("surface failed")), step("cancel", nil))
	if err == nil || err.Error() != "surface failed" {
		t.Fatalf("ApplyOrCancel = %v, want surface failed", err)
	}
	if want := []string{"titlebar", "surfaces", "restore", "cancel"}; !reflect.DeepEqual(calls, want) {
		t.Fatalf("a failed surface step made the calls %v, want %v", calls, want)
	}
	calls = nil
	err = host.ApplyOrCancel(titlebar(nil, errors.New("restore failed")), step("surfaces", errors.New("surface failed")), step("cancel", nil))
	if want := "surface failed; restoring the title bar: restore failed"; err == nil || err.Error() != want {
		t.Fatalf("ApplyOrCancel = %v, want %q", err, want)
	}
}

// contract: surface-layout.joins-root-views-before-awaiting-app-dom
func TestContinuousPreparationStartsRasterBeforeReply(t *testing.T) {
	var calls []string
	err := host.PrepareRasterUpdate(func() error {
		calls = append(calls, "configure")
		return nil
	}, func() error { t.Fatal("a valid preparation must not cancel"); return nil })
	calls = append(calls, "reply")
	if err != nil || !reflect.DeepEqual(calls, []string{"configure", "reply"}) {
		t.Fatalf("continuous preparation returned %v with steps %v; want configure before reply", err, calls)
	}
}

// contract: surface-layout.presentation-failure-stops-before-commit
func TestRasterPreparationFailureCancelsBeforeReply(t *testing.T) {
	failed := errors.New("raster configure failed")
	var calls []string
	err := host.PrepareRasterUpdate(func() error {
		calls = append(calls, "configure")
		return failed
	}, func() error { calls = append(calls, "cancel"); return nil })
	if !errors.Is(err, failed) || !reflect.DeepEqual(calls, []string{"configure", "cancel"}) {
		t.Fatalf("failed preparation returned %v with steps %v; want configure then cancel", err, calls)
	}
}

// contract: surface-layout.presentation-failure-stops-before-commit
func TestRasterPreparationRetainsCancellationSchedulingError(t *testing.T) {
	failed := errors.New("raster configure failed")
	err := host.PrepareRasterUpdate(func() error { return failed },
		func() error { return errors.New("cancel scheduling failed") })
	if !errors.Is(err, failed) || !strings.Contains(err.Error(), "cancel scheduling failed") {
		t.Fatalf("preparation lost an error: %v", err)
	}
}
