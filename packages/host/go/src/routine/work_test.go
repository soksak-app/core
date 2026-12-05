package routine

import (
	"reflect"
	"testing"
	"time"
)

// withoutTime returns the totals of the routines that the tests name, reader and writer, without the time that the wakes took,
// which the test does not control; another routine of the process may count a wake of its own meanwhile.
func withoutTime(totals []WorkTotals) []WorkTotals {
	var named []WorkTotals
	for _, each := range totals {
		if each.Name != "reader" && each.Name != "writer" {
			continue
		}
		if each.Micros < 0 {
			panic("a routine worked for a negative time")
		}
		each.Micros = 0
		named = append(named, each)
	}
	return named
}

// While the counting is on, each wake of a routine adds to its totals, and a take returns the totals of every routine in the
// order of the names and starts them from zero (docs/spec/performance-trace.md).
// contract: performance.routine-work.counted-and-taken-in-the-order-of-the-names
func TestTheWorkOfEachRoutineIsCountedAndTakenInTheOrderOfTheNames(t *testing.T) {
	CountWork(true)
	t.Cleanup(func() { CountWork(false) })
	started := time.Now()
	Work("writer", started, 3)
	Work("reader", started, 10)
	Work("writer", started, 4)
	want := []WorkTotals{{Name: "reader", Wakes: 1, Bytes: 10}, {Name: "writer", Wakes: 2, Bytes: 7}}
	if got := withoutTime(TakeWork()); !reflect.DeepEqual(got, want) {
		t.Fatalf("the taken totals are %+v, want %+v", got, want)
	}
	if got := withoutTime(TakeWork()); len(got) != 0 {
		t.Fatalf("a second take returned %+v, want no totals", got)
	}
}

// While the counting is off a wake counts nothing, and turning the counting on starts the totals from zero.
// contract: performance.routine-work.counted-only-while-the-counting-is-on
func TestTheWorkIsCountedOnlyWhileTheCountingIsOn(t *testing.T) {
	CountWork(true)
	t.Cleanup(func() { CountWork(false) })
	Work("writer", time.Now(), 3)
	CountWork(true)
	if got := withoutTime(TakeWork()); len(got) != 0 {
		t.Fatalf("turning the counting on kept the totals %+v", got)
	}
	CountWork(false)
	Work("writer", time.Now(), 3)
	if got := withoutTime(TakeWork()); len(got) != 0 {
		t.Fatalf("a wake while the counting is off counted %+v", got)
	}
}
