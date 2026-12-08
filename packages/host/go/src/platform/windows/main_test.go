//go:build windows

package windows

import (
	"os"
	"testing"
)

// TestMain runs this test binary as a process of a test group when the role of the group is set (runGroupChild), and the tests
// otherwise.
func TestMain(m *testing.M) {
	if role := os.Getenv(groupChildRole); role != "" {
		runGroupChild(role)
	}
	os.Exit(m.Run())
}
