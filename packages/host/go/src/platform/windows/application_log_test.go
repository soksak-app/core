//go:build windows

package windows

import (
	"fmt"
	"testing"
)

// A failure and a note of the Windows platform are stored as the records of the native layer, with their place and their text.
// contract: platform.windows.records-are-native-records
func TestAFailureAndANoteAreNativeRecords(t *testing.T) {
	captureNativeRecords()
	from := recordCount()
	logError("platform records test", "the failure")
	logInfo("platform records test", "the note")
	nativeRecords.Lock()
	var records []string
	for _, record := range nativeRecords.all[from:] {
		if record.fields["where"] == "platform records test" {
			records = append(records, fmt.Sprintf("%s %s %v", record.level, record.event, record.fields["text"]))
		}
	}
	nativeRecords.Unlock()
	if want := []string{"error native.record.error the failure", "info native.record.info the note"}; fmt.Sprint(records) != fmt.Sprint(want) {
		t.Fatalf("records %v, want %v", records, want)
	}
}
