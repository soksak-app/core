//go:build windows

package windows

import (
	"fmt"
	"reflect"
	"testing"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// An injection is a step of the UI thread, and the delivery of an earlier injection comes in a later step, when the DevTools protocol
// completes its call, so an injection returns without waiting for that delivery; the input queue of the web view orders the calls
// (docs/spec/exposure.md#named-pointers).
// contract: endpoint.input.pointer-injection-does-not-wait-for-earlier-delivery
func TestAnInjectionReturnsBeforeTheDeliveryOfTheInjectionBeforeIt(t *testing.T) {
	const window = 0x5EF1
	protocol := keyboardTestWebview(t, window)
	savedRecord := platform.RecordNative
	platform.RecordNative = func(string, string, map[string]any) {}
	t.Cleanup(func() { platform.RecordNative, virtualKey = savedRecord, nil })
	var results []platform.PointerResult
	done := func(result platform.PointerResult, _ platform.ButtonHeld, _ uintptr) {
		results = append(results, result)
	}
	// The second injection returns while the first is not delivered: its return is the event. An injection that waits for the
	// delivery never returns, because the delivery comes in a later step of the same thread, and the runner reports the stop.
	for _, phase := range []int{phaseMove, phaseScroll} {
		if err := (implementation{}).InjectPointer(window, "main", 10, 10, phase, 0, 0, 0, 1, done); err != nil {
			t.Fatal(err)
		}
	}
	if len(results) != 0 {
		t.Fatalf("the injections answered %v before any delivery", results)
	}
	completeAll(protocol)
	if want := []platform.PointerResult{platform.PointerDelivered, platform.PointerDelivered}; !reflect.DeepEqual(results, want) {
		t.Fatalf("the injections answered %v, want each its own delivery once", results)
	}
}

// Activation asks the system for the foreground, which the system refuses a process that is not in front; the refusal is recorded,
// and a foreground that the system gave is not.
// contract: platform.windows.input.refused-foreground-is-recorded
func TestARefusedForegroundIsRecordedAndAGivenOneIsNot(t *testing.T) {
	captureNativeRecords()
	from := recordCount()
	foregroundAsked(true)
	foregroundAsked(false)
	nativeRecords.Lock()
	var texts []any
	for _, record := range nativeRecords.all[from:] {
		if record.event == "native.record.info" && record.fields["where"] == "activation" {
			texts = append(texts, record.fields["text"])
		}
	}
	nativeRecords.Unlock()
	if want := []any{"the system refused the foreground"}; fmt.Sprint(texts) != fmt.Sprint(want) {
		t.Fatalf("activation records %v, want %v", texts, want)
	}
}
