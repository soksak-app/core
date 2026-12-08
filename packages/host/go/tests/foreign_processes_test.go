package host_test

import (
	"encoding/json"
	"os"
	"os/exec"
	"path/filepath"
	"testing"
	"time"

	host "github.com/soksak-app/core/packages/host/go/src"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
)

// The start of a host ends no process: a WebKit process of another application, listed in the record file that an earlier
// run of the host wrote with the host of that run ended, stays alive after the configuration directory is prepared. macOS
// ends the WebKit services of a host when the host ends, so the host keeps no record of them (docs/spec/hosts.md).
// contract: startup.ends-no-process
func TestTheStartEndsNoProcessOfAnotherApplication(t *testing.T) {
	// The foreign process is the test binary in the child role sleeper, which runs until the test kills it.
	foreign, err := processChild("sleeper")
	if err != nil {
		t.Fatal(err)
	}
	foreign.Args[0] = "com.apple.WebKit.Networking"
	started := time.Now()
	if err := foreign.Start(); err != nil {
		t.Fatal(err)
	}
	ended := endedProcess(t)
	// The record of an earlier run named each child with its start time in the form of ps lstart.
	lstart := started.Format("Mon Jan _2 15:04:05 2006")
	config := t.TempDir()
	type child struct {
		PID    int    `json:"pid"`
		Kind   string `json:"kind"`
		Lstart string `json:"lstart"`
	}
	record, err := json.Marshal(struct {
		HostPID  int     `json:"host_pid"`
		Children []child `json:"children"`
	}{ended, []child{{foreign.Process.Pid, "Networking", lstart}}})
	if err != nil {
		t.Fatal(err)
	}
	recordFile := filepath.Join(config, "webkit-children.json")
	if err := os.WriteFile(recordFile, record, 0o600); err != nil {
		t.Fatal(err)
	}
	if _, err := host.PrepareConfigDirectory(config); err != nil {
		t.Fatal(err)
	}
	// The process ends only by the kill of the test, so its end is the end by the kill unless the start ended it earlier.
	if err := foreign.Process.Kill(); err != nil {
		t.Fatalf("the start ended process %d of another application: %v", foreign.Process.Pid, err)
	}
	if err := foreign.Wait(); err != nil {
		if _, ok := err.(*exec.ExitError); !ok {
			t.Fatal(err)
		}
	}
	if !testplatform.EndedByKill(foreign.ProcessState) {
		t.Fatalf("the start ended process %d of another application (%v)", foreign.Process.Pid, foreign.ProcessState)
	}
}
