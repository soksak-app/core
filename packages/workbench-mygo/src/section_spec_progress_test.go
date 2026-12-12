package workbench

import "testing"

// A section of a spec composition has no view: the window draws its tree in the body of the section, so it is mounted once its spec
// surface mounted, as its phase is ready then (docs/spec/spec-renderer.md#seats-without-a-view, #F2181). core.sidebars of the room card
// reported the members section of mygo with phase ready and mounted false, while the page and the window drew it.
func TestASpecSectionIsMountedOnceItsSpecSurfaceMounted(t *testing.T) {
	const id = "spc-aaaaaa/main:right/probe.members"
	s := &Shell{}
	s.surfaces.held = map[string]*heldSurface{id: {}}
	s.spec = &specHost{surfaces: map[string]*SpecSurface{}}
	if progress := s.sectionProgress(id); progress.Mounted || progress.Phase == nil || *progress.Phase != "loading" {
		t.Fatalf("a spec section whose spec did not mount is %+v, want loading and not mounted", progress)
	}
	s.spec.surfaces[id] = &SpecSurface{}
	progress := s.sectionProgress(id)
	if progress.Phase == nil || *progress.Phase != "ready" {
		t.Fatalf("a spec section whose spec mounted has the phase %v, want ready", progress.Phase)
	}
	if !progress.Mounted {
		t.Fatalf("a spec section whose spec mounted is not mounted: %+v", progress)
	}
}
