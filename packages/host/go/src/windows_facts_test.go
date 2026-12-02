package host

import (
	"reflect"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// steppedFactsPlatform answers the window facts and records whether each part of the read ran inside a main-thread step.
type steppedFactsPlatform struct {
	pageFactsPlatform
	inside              *bool
	beganIn, finishedIn []bool
}

func (p *steppedFactsPlatform) WindowFactsBegin(window platform.Window) (platform.WindowFactsRead, error) {
	p.beganIn = append(p.beganIn, *p.inside)
	return p.pageFactsPlatform.WindowFactsBegin(window)
}

func (p *steppedFactsPlatform) WindowFactsFinish(read platform.WindowFactsRead) (string, error) {
	p.finishedIn = append(p.finishedIn, *p.inside)
	return p.pageFactsPlatform.WindowFactsFinish(read)
}

// host.window reads the AppKit facts of the window in a main-thread step and the order of the window from the window server after
// that step: the read of the window list holds the main thread for milliseconds, and an answer of a preparation that waits for the
// main thread waits behind it (docs/spec/hosts.md).
// contract: exposure.window.order-read-after-the-main-thread-step
func TestTheWindowStatusAsksTheWindowServerAfterItsMainThreadStep(t *testing.T) {
	savedFramework, savedSystem := framework, system
	t.Cleanup(func() { framework, system = savedFramework, savedSystem })
	window := &elementWindow{}
	window.native = platform.Window(1)
	surfaces := &Surfaces{host: &Host{quit: &Quit{}}, window: window, images: NewImages(), documents: NewDocuments(), invoke: func(task func()) { task() }}
	inside := false
	facts := &steppedFactsPlatform{pageFactsPlatform: pageFactsPlatform{process: 501}, inside: &inside}
	framework, system = markedStepFramework{inside: &inside}, facts
	if _, err := surfaces.windowState(); err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(facts.beganIn, []bool{true}) || !reflect.DeepEqual(facts.finishedIn, []bool{false}) {
		t.Fatalf("the facts were begun in a step %v and finished in a step %v, want begun once inside and finished once after it",
			facts.beganIn, facts.finishedIn)
	}
}
