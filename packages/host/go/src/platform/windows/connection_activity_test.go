//go:build windows

package windows

import "testing"

// The hold and the release set the power throttling of the process and repeat without failure. Windows 10 answers no query of the
// state: GetProcessInformation refuses ProcessPowerThrottling with ERROR_INVALID_PARAMETER there, so the test judges the answers
// of the system to the settings.
//
// contract: platform.windows.endpoint.connection-activity-turns-off-power-throttling
func TestTheConnectionActivityTurnsOffThePowerThrottling(t *testing.T) {
	for _, held := range []bool{true, true, false, false} {
		if err := (implementation{}).HoldConnectionActivity(held); err != nil {
			t.Fatalf("held %v: %v", held, err)
		}
	}
}
