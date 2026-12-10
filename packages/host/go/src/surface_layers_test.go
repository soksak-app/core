package host

import (
	"errors"
	"fmt"
	"slices"
	"testing"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// layerPlatform records each layer that the host gives a surface host, and answers fail while it is set.
type layerPlatform struct {
	platform.Platform
	taken []string
	fail  error
}

func (p *layerPlatform) SetSurfaceLayer(surface unsafe.Pointer, layer int) error {
	p.taken = append(p.taken, fmt.Sprintf("%p:%d", surface, layer))
	return p.fail
}

func (p *layerPlatform) RaiseSurface(surface unsafe.Pointer) error {
	p.taken = append(p.taken, fmt.Sprintf("%p:raise", surface))
	return p.fail
}

// A surface host takes the layer of its surface when it has none and at each change of it, and a request that keeps the layer moves
// nothing; a failed call leaves the host without the new layer, so the next request gives it again
// (docs/spec/native-surfaces.md#surface-host-container).
// contract: surface-host.hosts-stand-in-the-order-of-their-layers
func TestASurfaceHostTakesTheLayerOfItsSurfaceAtEachChange(t *testing.T) {
	recorder := &layerPlatform{}
	saved := system
	system = recorder
	t.Cleanup(func() { system = saved })
	s := &Surfaces{}
	view := &nativeWebview{owner: s, handle: unsafe.Pointer(new(byte))}
	step := func(task func()) { task() }
	for _, layer := range []int{10, 10, 30, 30, 20} {
		if err := s.takeLayer(step, view, layer); err != nil {
			t.Fatalf("the layer %d answered %v", layer, err)
		}
	}
	at := func(layer int) string { return fmt.Sprintf("%p:%d", view.handle, layer) }
	if want := []string{at(10), at(30), at(20)}; !slices.Equal(recorder.taken, want) {
		t.Fatalf("the host gave the layers %v, want %v", recorder.taken, want)
	}
	recorder.taken, recorder.fail = nil, errors.New("refused")
	if err := s.takeLayer(step, view, 30); err == nil || err.Error() != "refused" {
		t.Fatalf("a refused layer answered %v", err)
	}
	recorder.fail = nil
	if err := s.takeLayer(step, view, 30); err != nil {
		t.Fatal(err)
	}
	if want := []string{at(30), at(30)}; !slices.Equal(recorder.taken, want) {
		t.Fatalf("after a refusal the host gave the layers %v, want %v", recorder.taken, want)
	}
}

// A surface host is raised when the raise of its surface changes and at no other request, and a host takes the raise of its surface
// with its layer without a raise, because the layer puts it at the top already; a failed raise keeps the earlier raise, so the next
// request raises the host again (docs/spec/native-surfaces.md#surface-host-container).
// contract: surface-host.a-raise-puts-a-host-at-the-top-of-its-layer
func TestASurfaceHostIsRaisedAtEachChangeOfTheRaiseOfItsSurface(t *testing.T) {
	recorder := &layerPlatform{}
	saved := system
	system = recorder
	t.Cleanup(func() { system = saved })
	s := &Surfaces{}
	view := &nativeWebview{owner: s, handle: unsafe.Pointer(new(byte))}
	step := func(task func()) { task() }
	for _, seat := range []struct {
		layer int
		raise float64
	}{{20, 3}, {20, 3}, {20, 4}, {20, 4}, {10, 5}, {20, 5}} {
		if err := s.takeSeat(step, view, seat.layer, seat.raise); err != nil {
			t.Fatalf("the seat %v answered %v", seat, err)
		}
	}
	at := func(what string) string { return fmt.Sprintf("%p:%s", view.handle, what) }
	if want := []string{at("20"), at("raise"), at("10"), at("20")}; !slices.Equal(recorder.taken, want) {
		t.Fatalf("the host gave %v, want %v", recorder.taken, want)
	}
	recorder.taken, recorder.fail = nil, errors.New("refused")
	if err := s.takeSeat(step, view, 20, 6); err == nil || err.Error() != "refused" {
		t.Fatalf("a refused raise answered %v", err)
	}
	recorder.fail = nil
	if err := s.takeSeat(step, view, 20, 6); err != nil {
		t.Fatal(err)
	}
	if want := []string{at("raise"), at("raise")}; !slices.Equal(recorder.taken, want) {
		t.Fatalf("after a refusal the host gave %v, want %v", recorder.taken, want)
	}
}
