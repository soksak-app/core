//go:build darwin

package darwin

import (
	"os/exec"
	"strings"
	"testing"
)

// The version of the operating system is the product version that sw_vers prints, and macOS has no display backend to select or
// check.
// contract: platform.darwin.os-version-is-the-product-version
func TestTheOSVersionIsTheProductVersion(t *testing.T) {
	output, err := exec.Command("/usr/bin/sw_vers", "-productVersion").Output()
	if err != nil {
		t.Fatalf("sw_vers: %v", err)
	}
	want := strings.TrimSpace(string(output))
	if version, err := (implementation{}).OSVersion(); err != nil || version != want {
		t.Fatalf("OSVersion answered %q, %v; sw_vers prints %q", version, err, want)
	}
	if err := (implementation{}).SelectDisplayBackend(); err != nil {
		t.Fatalf("SelectDisplayBackend answered %v", err)
	}
	if err := (implementation{}).CheckDisplay(); err != nil {
		t.Fatalf("CheckDisplay answered %v", err)
	}
}
