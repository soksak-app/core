//go:build windows

package windows

import (
	"fmt"
	"testing"
)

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
