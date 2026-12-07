package host

import "testing"

// contract: view.exposure.register
// The workbench relays a registration of a view while the close of its surface runs, after the layout removed the surface: the
// host discards that relay without an error, and still refuses the relay for a surface that never had a view
// (docs/spec/exposure.md#relay).
func TestTheRelayOfARemovedSurfaceIsDiscardedAndTheRelayOfAnUnknownSurfaceIsRefused(t *testing.T) {
	previous := framework
	framework = mainThreadFramework{}
	t.Cleanup(func() { framework = previous })
	window := &followWindow{id: 7}
	s := &Surfaces{window: window, views: map[string]*nativeWebview{}, endedSurfaces: map[string]struct{}{"tab-ended": {}}}
	if err := s.exposureRegister(7, SurfaceRegistration{Surface: "tab-ended", Kind: "status", Name: "probe.frame"}); err != nil {
		t.Fatalf("the relay for a removed surface failed: %v", err)
	}
	if got := s.registrations["tab-ended"]; len(got) != 0 {
		t.Fatalf("the relay for a removed surface was recorded: %v", got)
	}
	err := s.exposureRegister(7, SurfaceRegistration{Surface: "tab-unknown", Kind: "status", Name: "probe.frame"})
	if err == nil || err.Error() != `this document is not surface "tab-unknown"` {
		t.Fatalf("the relay for a surface that never had a view answered %v, want a surface mismatch error", err)
	}
}
