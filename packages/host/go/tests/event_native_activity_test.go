// The registration of the activity observers at the start of a host (docs/spec/logging.md#policy). The observers belong to the
// process and are installed once, so the test runs the start in a child process of its own. The native library of Linux installs
// them on the thread that runs the default GLib main context, so the child runs the main loop of the system on its main thread as
// a host runs it, and the start runs on another thread (main_test.go).
package host_test

import (
	"os"
	"os/exec"
	"path/filepath"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
)

// activityObserversChild marks the child process that starts the event log of a host: the activity observers belong to the
// process and are installed once, so only a process that no earlier test started shows when they register.
const activityObserversChild = "SOKSAK_ACTIVITY_OBSERVERS_CHILD"

// contract: log.native.activity-observers-register-under-the-policy
// The start of a host installs the activity observers after it applied the policy file, so a policy that stores the class
// lifecycle at the level info stores the registration of each activity observer that the platform declares
// (docs/spec/logging.md#policy).
func TestTheActivityObserversRegisterUnderThePolicyOfTheHostStart(t *testing.T) {
	if os.Getenv(activityObserversChild) == "" {
		command := exec.Command(os.Args[0], "-test.run", "^TestTheActivityObserversRegisterUnderThePolicyOfTheHostStart$", "-test.count=1")
		command.Env = append(os.Environ(), activityObserversChild+"=1")
		if output, err := command.CombinedOutput(); err != nil {
			t.Fatalf("the child that starts the host ended with %v: %s", err, output)
		}
		return
	}
	config := t.TempDir()
	policy := `{"schema":1,"classes":{"lifecycle":"info","input":"error","call":"error","io":"error","frame":"error"}}`
	if err := os.WriteFile(filepath.Join(config, "log-policy.json"), []byte(policy), 0o600); err != nil {
		t.Fatal(err)
	}
	log, err := host.StartHostEventLog(config)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(log.Close)
	// The start of a host attaches its event log before the policy, as Prepare does, so the records of a system without a native
	// library, which the platform code stores through the writer of the host, reach the log.
	host.UseHostEventLog(log)
	t.Cleanup(func() { host.UseHostEventLog(nil) })
	stop, err := host.StartHostLogPolicy(log, nil)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(stop)
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	registered := map[string]bool{}
	var failed []any
	for _, event := range readEventLog(t, log.Path()) {
		if event["event"] == "native.observe.registered" {
			source, _ := event["fields"].(map[string]any)["source"].(string)
			registered[source] = true
		}
		if event["event"] == "native.observe.failed" {
			failed = append(failed, event["fields"])
		}
	}
	for _, source := range testplatform.ActivitySources {
		if !registered[source] {
			t.Errorf("the log holds no native.observe.registered of %s under a policy that stores it; registered %v; failed %v", source,
				registered, failed)
		}
	}
	// A registration that the system refused stores native.observe.failed, so a start that the log shows without one installed
	// every observer.
	if len(failed) > 0 {
		t.Errorf("the start stored native.observe.failed: %v", failed)
	}
}
