//go:build linux && diagnostics

package linux

// The keyboard input source of the Linux module (src/platform/linux/input_source.go) against the library and the IBus daemon of the
// display session, which the display run gives the test in IBUS_ADDRESS; the library answers a selection through the diagnostic
// callback native_input_source_adopted on the main thread, where the main loop of the test runs.

import (
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// inputSources returns the input source operations of the Linux module.
func inputSources(t *testing.T) platform.InputSources {
	t.Helper()
	sources, ok := current(t).(platform.InputSources)
	if !ok {
		t.Fatal("the Linux module does not implement platform.InputSources")
	}
	return sources
}

// adopt starts a change in a main-thread step and waits for its adoption.
func adopt(start func(adopted func(error)) func(string)) error {
	answers := make(chan error, 1)
	onMainThread(func() { start(func(err error) { answers <- err }) })
	return <-answers
}

func expectCurrent(t *testing.T, sources platform.InputSources, role, source string) {
	t.Helper()
	var gotRole, gotSource string
	var err error
	onMainThread(func() { gotRole, gotSource, err = sources.InputSource() })
	if err != nil || gotRole != role || gotSource != source {
		t.Fatalf("the current input source is %q with %q and %v, want %q with %q", gotRole, gotSource, err, role, source)
	}
}

// A selection of each role makes its engine the global engine of IBus, a restoration selects the engine that a reply named, an
// engine that IBus does not know fails with its reason, and the end of a pending selection fails it with the held engine and the
// reason of the end.
// contract: platform.linux.input-source-role-goes-through-ibus
func TestARoleIsSelectedAndReadBackThroughIBus(t *testing.T) {
	sources := inputSources(t)
	for _, each := range []struct{ role, engine string }{{"korean", "hangul"}, {"japanese", "mozc-jp"}, {"latin", "xkb:us::eng"}} {
		if err := adopt(func(adopted func(error)) func(string) { return sources.SelectInputSource(each.role, adopted) }); err != nil {
			t.Fatalf("the selection of %s failed: %v", each.role, err)
		}
		expectCurrent(t, sources, each.role, each.engine)
	}
	if err := adopt(func(adopted func(error)) func(string) { return sources.RestoreInputSource("hangul", adopted) }); err != nil {
		t.Fatalf("the restoration of hangul failed: %v", err)
	}
	expectCurrent(t, sources, "korean", "hangul")
	unknown := adopt(func(adopted func(error)) func(string) { return sources.RestoreInputSource("soksak-no-engine", adopted) })
	if unknown == nil || unknown.Error() != "selecting soksak-no-engine failed: IBus has no engine with this name" {
		t.Fatalf("the restoration of an unknown engine answered %v", unknown)
	}
	answers := make(chan error, 2)
	onMainThread(func() {
		end := sources.SelectInputSource("latin", func(err error) { answers <- err })
		end("the test ended it")
	})
	ended := <-answers
	want := "the key view's text input context holds hangul, not xkb:us::eng, before the test ended it"
	if ended == nil || ended.Error() != want {
		t.Fatalf("the end of a pending selection answered %v, want %q", ended, want)
	}
	// IBus selects the engine of the ended selection; its answer calls no second adoption.
	if err := adopt(func(adopted func(error)) func(string) { return sources.SelectInputSource("latin", adopted) }); err != nil {
		t.Fatalf("the selection after the end failed: %v", err)
	}
	select {
	case late := <-answers:
		t.Fatalf("the ended selection answered again: %v", late)
	default:
	}
	expectCurrent(t, sources, "latin", "xkb:us::eng")
}
