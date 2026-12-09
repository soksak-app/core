//go:build windows

package windows

import (
	"fmt"
	"os"
	"testing"
)

// TestMain runs this test binary as a process of a test group when the role of the group is set (runGroupChild), and the tests
// otherwise. After the tests it ends the shared data store directory of the region tests, so no browser process of WebView2 outlives
// the test process and the directory is removed.
func TestMain(m *testing.M) {
	if role := os.Getenv(groupChildRole); role != "" {
		runGroupChild(role)
	}
	code := m.Run()
	if err := endRegionStore(); err != nil {
		fmt.Fprintf(os.Stderr, "the data store directory of the region tests did not end: %v\n", err)
		if code == 0 {
			code = 1
		}
	}
	os.Exit(code)
}
