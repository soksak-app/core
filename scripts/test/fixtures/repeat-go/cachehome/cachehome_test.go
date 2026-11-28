package cachehome

import (
	"os"
	"testing"
)

// The test runner gives each test process a home folder as CFFIXED_USER_HOME, which the process finds as an existing folder.
func TestCacheHomeIsAFolderOfTheRunner(t *testing.T) {
	home := os.Getenv("CFFIXED_USER_HOME")
	if home == "" {
		t.Fatal("CFFIXED_USER_HOME is not set")
	}
	info, err := os.Stat(home)
	if err != nil || !info.IsDir() {
		t.Fatalf("CFFIXED_USER_HOME %q is not an existing folder: %v", home, err)
	}
}
