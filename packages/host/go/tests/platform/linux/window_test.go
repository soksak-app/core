//go:build linux

package linux

// The settled wait of a window of the Linux module (src/platform/linux/layout.go) against the shared native library and a real GTK
// window on the X server.

import (
	"errors"
	"reflect"
	"runtime"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// presentationRecord is held by the function of a presentation. The test reads the release of the function as the cleanup of its
// record, which runs once the module deleted the function and the collector ran.
type presentationRecord struct {
	answer func(presented func(error)) error
}

// A window without a main web view presents through a function: the settled wait of the window calls the function and answers once
// the function answers, with its failure when the function answers one or returns an error, and the library releases the function
// when the presentation ends.
// contract: platform.linux.function-presentation-answers-the-settled-wait
func TestASettledWaitPresentsAWindowThroughItsFunction(t *testing.T) {
	system := current(t)
	window := shownTestWindow(t, 40, 40)
	// settle answers the presentation as answer decides and returns the error of the settled wait once the library released the
	// function.
	settle := func(answer func(presented func(error)) error) error {
		released := make(chan struct{})
		settled := make(chan error, 1)
		record := &presentationRecord{answer: answer}
		runtime.AddCleanup(record, func(released chan<- struct{}) { close(released) }, released)
		var err error
		onMainThread(func() {
			block, made := system.FunctionPresentation(func(presented func(error)) error { return record.answer(presented) })
			if err = made; err != nil {
				return
			}
			err = system.AfterSettled(platform.Window(window.window), block, func(_ float64, err error) { settled <- err })
		})
		if err != nil {
			t.Fatal(err)
		}
		answered := <-settled
		runtime.GC()
		<-released
		return answered
	}
	answers := []error{
		settle(func(presented func(error)) error { presented(nil); return nil }),
		settle(func(presented func(error)) error { presented(errors.New("the frame did not present")); return nil }),
		settle(func(func(error)) error { return errors.New("the window draws no frame") }),
	}
	texts := make([]string, len(answers))
	for index, answer := range answers {
		if answer != nil {
			texts[index] = answer.Error()
		}
	}
	if want := []string{"", "the frame did not present", "the window draws no frame"}; !reflect.DeepEqual(texts, want) {
		t.Fatalf("the settled waits answered %q, want %q", texts, want)
	}
}
