package host_test

// The producer of the page-wire cases (docs/spec/cases/page-wire/README.md). Each case with replay true runs against the host:
// each call of the case goes through the recording entry of the bindings (host.RecordedCall, which Bindings.Call runs for every
// host call) and then through the operation that the host method of the call runs, and each reply is compared with the reply of the
// case. A call of the page is named as the page names it; the runtime maps the name to the Go method (apps/wailsv3/runtime/index.js).

import (
	"context"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"sort"
	"strings"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/tests/pagewire"
	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// pageWireDirectory is the folder of the cases, relative to the folder of this package (packages/host/go/tests).
const pageWireDirectory = "../../../../docs/spec/cases/page-wire"

// TestPageWire runs each page-wire case of the folder with replay true, one subtest per case.
// contract: page.wire.replays-recorded-cases
func TestPageWire(t *testing.T) {
	entries, err := os.ReadDir(pageWireDirectory)
	if err != nil {
		t.Fatal(err)
	}
	for _, entry := range entries {
		name, isCase := strings.CutSuffix(entry.Name(), ".json")
		if !isCase || entry.IsDir() {
			continue
		}
		file := filepath.Join(pageWireDirectory, entry.Name())
		t.Run(name, func(t *testing.T) { runPageWireCase(t, name, file) })
	}
}

// pageWireRustReplayer is the Rust replayer of the page-wire cases, read by the parity check of the producers.
const pageWireRustReplayer = "../../rust/tests/page_wire_test.rs"

// pageWireCallBranch matches a call name that a producer answers: a Go case label, or a Rust match arm or comparison.
var pageWireCallBranch = regexp.MustCompile(`case "(\w+)":|"(\w+)" =>|name == "(\w+)"`)

// pageWireCallNames returns the sorted call names that the function starting at signature answers in file. The function ends at the
// first line that is only a closing brace.
func pageWireCallNames(t *testing.T, file, signature string) []string {
	t.Helper()
	data, err := os.ReadFile(file)
	if err != nil {
		t.Fatal(err)
	}
	text := string(data)
	// The signature must start a line, so a mention of it in a call or a comment is not the definition.
	start := strings.Index(text, "\n"+signature)
	if start < 0 {
		t.Fatalf("%s: %s is missing", file, signature)
	}
	start++
	end := strings.Index(text[start:], "\n}\n")
	if end < 0 {
		t.Fatalf("%s: %s has no closing brace at the start of a line", file, signature)
	}
	names := map[string]bool{}
	for _, match := range pageWireCallBranch.FindAllStringSubmatch(text[start:start+end], -1) {
		for _, name := range match[1:] {
			if name != "" {
				names[name] = true
			}
		}
	}
	sorted := make([]string, 0, len(names))
	for name := range names {
		sorted = append(sorted, name)
	}
	sort.Strings(sorted)
	return sorted
}

// TestPageWireProducersAnswerTheSameCalls compares the call names that the Go producer answers in pageWireInvoke with the call names that
// the Rust replayer answers in its invoke, so a call that one producer answers and the other refuses is a failing check.
func TestPageWireProducersAnswerTheSameCalls(t *testing.T) {
	goNames := pageWireCallNames(t, "page_wire_test.go", "func pageWireInvoke(")
	rustNames := pageWireCallNames(t, pageWireRustReplayer, "fn invoke(")
	if !slices.Equal(goNames, rustNames) {
		t.Fatalf("the Go producer answers %v, the Rust replayer answers %v", goNames, rustNames)
	}
}

func runPageWireCase(t *testing.T, name, file string) {
	kase := readPageWireCase(t, file)
	if kase.Name != name {
		t.Fatalf("%s: name %q does not match the file name", file, kase.Name)
	}
	if kase.Replay == nil {
		t.Fatalf("%s: replay is missing", file)
	}
	// A filtered call is answered by the reader and is not a step of the case, so the producer refuses a name that the reader does
	// not answer (docs/spec/cases/page-wire/README.md#members).
	for _, callName := range kase.Filter {
		if callName != "notificationState" && callName != "setTheme" && callName != "setMenuLanguage" {
			t.Fatalf("%s: filter names %s, which the reader does not answer", file, callName)
		}
	}
	if !*kase.Replay {
		if kase.Reason == "" {
			t.Fatalf("%s: a case with replay false must give its reason", file)
		}
		t.Skip(kase.Reason)
	}
	// A case that needs a window is skipped by a producer without windows, and its reason names the member
	// (docs/spec/cases/page-wire/README.md#members).
	if kase.Window != nil && *kase.Window {
		t.Skip("window")
	}
	// The producer runs the calls of the host without a window, and a notice reaches only the listeners of a window, so a case with a
	// notice is replayed in the tier that has windows. A registration of a listener is made by a page, which this producer does not have.
	for i, step := range kase.Steps {
		if step.Notice != nil {
			t.Fatalf("%s: step %d is a notice, which this producer cannot observe; the case needs replay false and the reason", file, i)
		}
		if step.Listen != nil {
			t.Fatalf("%s: step %d is the registration of a listener, which this producer has no page to make; the case needs replay false and the reason", file, i)
		}
		if step.Change != nil || step.Close != nil {
			t.Fatalf("%s: step %d is a change or the close of a window, which this producer has no window for; the case needs replay false and the reason", file, i)
		}
	}
	if len(kase.Steps)%2 != 0 {
		t.Fatalf("%s: the steps are not call and reply pairs", file)
	}
	// A case with no steps sends no call, so the producer has no call to run and the case passes with nothing to compare.
	writer := startPageWireWriter(t, kase.Writer != nil && kase.Writer.Policy)
	hostWithoutWindows, err := host.NewHostWithoutWindows(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	registerPageWireProjects(t, hostWithoutWindows, kase)
	bindings, err := host.NewBindings(hostWithoutWindows, "Bindings")
	if err != nil {
		t.Fatal(err)
	}
	for i := 0; i < len(kase.Steps); i += 2 {
		call, reply := kase.Steps[i].Call, kase.Steps[i+1].Reply
		if call == nil || reply == nil {
			t.Fatalf("step %d: a call step must be followed by its reply step", i)
		}
		var args []json.RawMessage
		if call.Payload != nil {
			payload, err := pagewire.Examples(call.Payload, kase.Variables)
			if err != nil {
				t.Fatalf("step %d: %v", i, err)
			}
			args = []json.RawMessage{payload}
		}
		result, err := pageWireInvoke(context.Background(), writer, bindings, call.Name, args, call.Cids)
		if reply.Error != nil {
			if err == nil || err.Error() != *reply.Error {
				t.Fatalf("step %d: %s returned %v, the case records the error %q", i, call.Name, err, *reply.Error)
			}
			continue
		}
		if err != nil {
			t.Fatalf("step %d: %s returned the error %v, the case records the result %s", i, call.Name, err, reply.Result)
		}
		if difference := pagewire.Difference(reply.Result, result, kase.Variables); difference != "" {
			t.Fatalf("step %d: %s: %s", i, call.Name, difference)
		}
	}
}

// registerPageWireProjects registers the projects of the case in the registry of the host before its steps. Each project is added through
// the workspace request add, with the folder that the producer creates for its root and the identity that the platform gives the folder
// (docs/spec/cases/page-wire/README.md#members).
// readPageWireCase reads a case file and fails the test when the file does not decode.
func readPageWireCase(t *testing.T, file string) pagewire.Case {
	t.Helper()
	kase, err := pagewire.Read(file)
	if err != nil {
		t.Fatal(err)
	}
	return kase
}

func registerPageWireProjects(t *testing.T, hostWithoutWindows *host.Host, kase pagewire.Case) {
	t.Helper()
	for _, project := range kase.Projects {
		name, isVariable := strings.CutPrefix(project.Root, "$")
		spec, declared := kase.Variables[name]
		if !isVariable || !declared || !slices.Contains(spec.Types(), "string") {
			t.Fatalf("project %s: root %q must name a string variable", project.ID, project.Root)
		}
		directory := t.TempDir()
		for file, content := range project.Files {
			if !filepath.IsLocal(filepath.FromSlash(file)) {
				t.Fatalf("project %s: file %q leaves the root", project.ID, file)
			}
			path := filepath.Join(directory, filepath.FromSlash(file))
			if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(path, []byte(content), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		folder, err := host.ResolveProjectFolder(directory)
		if err != nil {
			t.Fatal(err)
		}
		request, err := json.Marshal(map[string]any{
			"kind":    "add",
			"project": map[string]string{"id": project.ID, "root": folder.Root, "identity": folder.Identity},
		})
		if err != nil {
			t.Fatal(err)
		}
		if _, err := hostWithoutWindows.Workspace(json.RawMessage(request)); err != nil {
			t.Fatalf("project %s: %v", project.ID, err)
		}
	}
}

// startPageWireWriter starts the event writer of the host for a case and makes it the writer of the records of the host until the test
// ends. With policy, the writer has the policy file log-policy.json of its folder.
func startPageWireWriter(t *testing.T, policy bool) *host.EventLog {
	t.Helper()
	directory := t.TempDir()
	options := support.EventLogOptions(directory)
	if policy {
		options.PolicyPath = filepath.Join(directory, "log-policy.json")
	}
	host.UseHostEventLog(nil)
	log, err := host.StartEventLog(options)
	if err != nil {
		t.Fatal(err)
	}
	host.UseHostEventLog(log)
	t.Cleanup(func() { host.UseHostEventLog(nil); log.Close() })
	return log
}

// pageWireInvoke runs one call of the page. The page names the call as the runtime names it, and the Go method of the call is the
// name with the first letter upper-cased. The recording entry takes the identifiers of the call; the operation is what the host
// method runs.
func pageWireInvoke(ctx context.Context, writer *host.EventLog, bindings *host.Bindings, name string, args []json.RawMessage, cids []string) (any, error) {
	if len(args) != 1 {
		return nil, fmt.Errorf("call %s has %d arguments, the case records one payload", name, len(args))
	}
	switch name {
	case "log":
		// Host.Log: LogCommand answers the request, and Host.Log writes the lines of the reply to the transcript and returns the
		// classes or the clock of the reply, or nothing.
		var request map[string]any
		if err := json.Unmarshal(args[0], &request); err != nil {
			return nil, err
		}
		return host.RecordedCall(ctx, "Log", args, cids, func() (any, error) {
			reply, err := host.LogCommand(writer, request)
			if err != nil {
				return nil, err
			}
			return pageWireLogReply(reply), nil
		})
	case "workspace":
		// Host.Workspace runs through the bindings of a host without windows: the request goes to the storage, and a snapshot
		// carries the identifiers of the open windows, which are none in this run.
		return bindings.Call(ctx, "Workspace", args, cids)
	}
	return nil, fmt.Errorf("the case calls %s, which the producer does not run", name)
}

// pageWireLogReply is the reply that Host.Log gives for the reply of LogCommand: the classes of a policy-read, the clock of a clock
// request, and nothing for the other actions.
func pageWireLogReply(reply host.LogReply) any {
	if reply.Classes != nil {
		return map[string]any{"classes": reply.Classes}
	}
	if reply.Clock != nil {
		return reply.Clock
	}
	return nil
}
