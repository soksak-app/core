package workbench

import (
	"encoding/json"
	"testing"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

func TestSpecSectionProgressIsMountedAfterItsSpecMounts(t *testing.T) {
	const id = "spc-1/main:right/boxprobe.members"
	surface, err := NewSpecSurface("boxprobe", id, json.RawMessage(`{"kind":"statusText","props":{"color":"fg","text":"ready"}}`), sok.DefaultUICaps)
	if err != nil {
		t.Fatal(err)
	}
	s := &Shell{
		surfaces: newSurfaceState(),
		spec:     &specHost{surfaces: map[string]*SpecSurface{id: surface}},
	}
	s.surfaces.held[id] = &heldSurface{section: &sectionStart{ID: "boxprobe.members", Sidebar: "main:right"}}

	progress := s.sectionProgress(id)
	if !progress.Mounted {
		t.Fatalf("a mounted spec section reports mounted=false: %+v", progress)
	}
	if progress.Phase == nil || *progress.Phase != "ready" {
		t.Fatalf("a mounted spec section reports phase %v, want ready", progress.Phase)
	}
}
