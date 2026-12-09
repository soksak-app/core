package workbench_test

import (
	"context"
	"encoding/json"
	"errors"
	"slices"
	"sync"
	"sync/atomic"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// The rules of the composition of a view that every workbench holds (docs/spec/native-surfaces.md#view-surfaces, regions): the region
// record drops a region when the host answers its detach, a composition report is the record of its place, and a refused delivery of a
// region event is a shown error.

// queryRecord holds the document of each documentQuery that the host received; each host call runs on a goroutine of its own.
type queryRecord struct {
	mu        sync.Mutex
	documents []string
}

func (r *queryRecord) add(document string) {
	r.mu.Lock()
	defer r.mu.Unlock()
	r.documents = append(r.documents, document)
}

func (r *queryRecord) taken() []string {
	r.mu.Lock()
	defer r.mu.Unlock()
	documents := r.documents
	r.documents = nil
	return documents
}

// queried returns the document of each documentQuery that the memory saver sends for surface, one for each region of the record.
func queried(f *shellFixture, surface string, record *queryRecord) []string {
	f.t.Helper()
	record.taken()
	workbench.SurfacesOf(f.shell).Regions(surface, func([]string, error) {})
	f.settle()
	return record.taken()
}

// A detach that the host refuses keeps the region in the region record, because the host still holds the region, and a detach that the
// host answers drops it, so the memory saver queries the region until the host answered its detach.
func TestTheRegionRecordDropsARegionWhenTheHostAnswersItsDetach(t *testing.T) {
	stored := &surfaceHost{}
	record := &queryRecord{}
	var refuse atomic.Bool
	refuse.Store(true)
	stored.calls = map[string]workbench.HostCall{
		"documentQuery": func(_ context.Context, argument json.RawMessage) (any, error) {
			var request struct{ Document string }
			if err := json.Unmarshal(argument, &request); err != nil {
				return nil, err
			}
			record.add(request.Document)
			return map[string]any{}, nil
		},
		"documentDetach": func(context.Context, json.RawMessage) (any, error) {
			if refuse.Load() {
				return nil, errors.New("the document region page is busy")
			}
			return nil, nil
		},
	}
	f := surfaceShellOn(t, installedDocument, stored)
	surface := anySurface(t, stored)
	if reply := viewCall(t, f, stored, surface, "document.attach", map[string]any{"name": "page"}); reply["error"] != nil {
		t.Fatalf("the attach is refused: %v", reply)
	}
	reply := viewCall(t, f, stored, surface, "document.detach", map[string]any{"name": "page"})
	if failure, _ := reply["error"].(map[string]any); failure == nil || failure["message"] != "the document region page is busy" {
		t.Fatalf("the refused detach replies %v", reply)
	}
	if got := queried(f, surface, record); !slices.Equal(got, []string{"page"}) {
		t.Fatalf("after a refused detach the memory saver queries %v", got)
	}
	refuse.Store(false)
	if reply := viewCall(t, f, stored, surface, "document.detach", map[string]any{"name": "page"}); reply["error"] != nil {
		t.Fatalf("the detach is refused: %v", reply)
	}
	if got := queried(f, surface, record); len(got) != 0 {
		t.Fatalf("after an answered detach the memory saver queries %v", got)
	}
}

// A composition report is the error record of the place before its first ": ", or of the place workbench for a text without one, as the
// page records a line, and shows nothing; a report that is no non-empty text is refused with the text of the specification.
func TestACompositionReportIsTheRecordOfItsPlace(t *testing.T) {
	stored := &surfaceHost{}
	f := surfaceShellOn(t, installedDocument, stored)
	surface := anySurface(t, stored)
	for _, line := range []string{"region page: no frame", "lost"} {
		f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": "textprobe", "generation": 1, "id": 5, "command": "composition.report", "params": line}})
		records := f.shownRecords()
		if reply := viewReply(t, stored, surface, "composition.report"); reply["error"] != nil {
			t.Fatalf("the report %q is refused: %v", line, reply)
		}
		want := map[string]shownRecord{"region page: no frame": {"region page", "no frame"}, "lost": {"workbench", "lost"}}[line]
		if len(records) != 1 || records[0] != want {
			t.Fatalf("the report %q is recorded as %v, want only %v", line, records, want)
		}
	}
	for _, params := range []any{"", 3} {
		reply := viewCall(t, f, stored, surface, "composition.report", params)
		if failure, _ := reply["error"].(map[string]any); failure == nil || failure["message"] != "view call composition.report requires a non-empty text" {
			t.Fatalf("the report %v replies %v", params, reply)
		}
	}
}

// A region event whose delivery the host refuses to the current view of a held surface is the shown error view event <name>: <reason>.
func TestARefusedDeliveryOfARegionEventIsAShownError(t *testing.T) {
	stored := &surfaceHost{}
	stored.calls = map[string]workbench.HostCall{
		"viewEvent": func(context.Context, json.RawMessage) (any, error) { return nil, errors.New("the view is gone") },
	}
	f := surfaceShellOn(t, installedDocument, stored)
	surface := anySurface(t, stored)
	if reply := viewCall(t, f, stored, surface, "runtime.native.on", map[string]any{"name": "document-state"}); reply["error"] != nil {
		t.Fatalf("the subscription is refused: %v", reply)
	}
	f.shell.Event("document-state", []any{map[string]any{"surface": surface, "document": "page", "state": map[string]any{}}})
	records := f.shownRecords()
	if want := (shownRecord{"workbench", "view event document-state: the view is gone"}); !slices.Contains(records, want) {
		t.Fatalf("the refused delivery is recorded as %v, want %v", records, want)
	}
}
