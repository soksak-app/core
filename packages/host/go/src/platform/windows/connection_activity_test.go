//go:build windows

package windows

import (
	"testing"
)

// The hold and the release set the power throttling of the process and repeat without failure, and each change of the state
// records native.connection.activity with held, while a request of the current state records nothing. Windows 10 answers no query
// of the throttling: GetProcessInformation refuses ProcessPowerThrottling with ERROR_INVALID_PARAMETER there, so the test judges
// the answers of the system to the settings.
//
// contract: platform.windows.endpoint.connection-activity-turns-off-power-throttling
func TestTheConnectionActivityTurnsOffThePowerThrottling(t *testing.T) {
	captureNativeRecords()
	before := recordCount()
	for _, held := range []bool{true, true, false, false} {
		if err := (implementation{}).HoldConnectionActivity(held); err != nil {
			t.Fatalf("held %v: %v", held, err)
		}
	}
	nativeRecords.Lock()
	defer nativeRecords.Unlock()
	var recorded []any
	for _, record := range nativeRecords.all[before:] {
		if record.event != "native.connection.activity" {
			continue
		}
		if record.level != "info" {
			t.Fatalf("the record %v has the level %s, want info", record, record.level)
		}
		recorded = append(recorded, record.fields["held"])
	}
	if len(recorded) != 2 || recorded[0] != true || recorded[1] != false {
		t.Fatalf("the hold and the release recorded held %v, want [true false]", recorded)
	}
}
