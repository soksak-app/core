//go:build linux

package linux

// The callbacks of the layout transactions give each start and each end to the observer of ObserveLayout, and each end also to
// the watches of WatchLayoutEnds, because the library keeps one observer of the process.

import (
	"reflect"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// contract: platform.linux.layout-callbacks-reach-the-observer-and-the-watch
func TestTheLayoutCallbacksGiveEachStartAndEndToTheObserverAndEachEndToTheWatch(t *testing.T) {
	savedObserve, savedStarted, savedEnded, savedWatchers := nativeLayoutObserve, layoutStarted, layoutEnded, layoutEndWatchers
	t.Cleanup(func() {
		nativeLayoutObserve, layoutStarted, layoutEnded, layoutEndWatchers = savedObserve, savedStarted, savedEnded, savedWatchers
	})
	registrations := 0
	nativeLayoutObserve = func() { registrations++ }
	type report struct {
		what   string
		window platform.Window
	}
	var reports []report
	record := func(what string) func(platform.Window) {
		return func(window platform.Window) { reports = append(reports, report{what, window}) }
	}
	if err := (implementation{}).ObserveLayout(record("started"), record("ended")); err != nil {
		t.Fatal(err)
	}
	if err := (implementation{}).WatchLayoutEnds(record("watched")); err != nil {
		t.Fatal(err)
	}
	layoutStartedCallback(7)
	layoutEndedCallback(7)
	want := []report{{"started", 7}, {"ended", 7}, {"watched", 7}}
	if !reflect.DeepEqual(reports, want) {
		t.Fatalf("the callbacks gave %v, want %v", reports, want)
	}
	if registrations != 2 {
		t.Fatalf("the library received %d registrations of its observer, want one for each", registrations)
	}
}
