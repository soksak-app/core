package tests

// Checks `sok open <url>` (docs/spec/cli.md#opening-an-address) with the built sok, the shared cases of docs/spec/cases/url-open.json and the endpoint cases sok-open-*. The tests mirror
// the Rust tests of packages/sok/rust/tests/open_test.rs: the same names in Go form, the same inputs and the same expected results.

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// openAddress is the address that the cases open.
const openAddress = "http://127.0.0.1:47391/authorize?client=a&state=b"

// runOpen runs `sok open` with BROWSER_TARGET set to target, or unset when target is "-", and returns the status and both outputs.
func runOpen(t *testing.T, target string, args ...string) (int, string, string) {
	t.Helper()
	t.Setenv("BROWSER_TARGET", target)
	if target == "-" {
		t.Setenv("BROWSER_TARGET", "")
	}
	return run(append([]string{"open"}, args...)...)
}

// contract: cli.open.checks-before-connecting
func TestOpenRefusesAnAddressThatIsNotHTTPBeforeConnecting(t *testing.T) {
	config := t.TempDir()
	for _, address := range []string{"file:///etc/hosts", "javascript:alert(1)", "http://", "https:///path", "http://a b", "ftp://host/x", "-x",
		"http://host/" + strings.Repeat("a", 8192)} {
		code, stdout, stderr := runOpen(t, "-", "--config-dir", config, address)
		want := fmt.Sprintf("sok: open: %s is not an http or https address\nusage: sok <command>", address)
		if address == "-x" {
			want = "sok: open: -x is not an http or https address\nusage: sok <command>"
		}
		if code != 2 || stdout != "" || !strings.HasPrefix(stderr, want) {
			t.Fatalf("%q: code %d stdout %q stderr %q", address, code, stdout, stderr)
		}
	}
	for _, args := range [][]string{{}, {"http://a/", "http://b/"}} {
		code, _, stderr := runOpen(t, "-", append([]string{"--config-dir", config}, args...)...)
		if code != 2 || !strings.HasPrefix(stderr, "sok: open takes one http or https address\n") {
			t.Fatalf("%v: code %d stderr %q", args, code, stderr)
		}
	}
	for _, args := range [][]string{{"--window", "main"}, {"--surface", "tab-1"}} {
		code, _, stderr := runOpen(t, "-", append([]string{"--config-dir", config, "http://a/"}, args...)...)
		if code != 2 || !strings.HasPrefix(stderr, "sok: unknown option "+args[0]+"\n") {
			t.Fatalf("%v: code %d stderr %q", args, code, stderr)
		}
	}
}

// urlOpenCases is the shared case file of the targets and addresses of core.url.open (docs/spec/cases/url-open.json).
type urlOpenCases struct {
	Targets []struct {
		Target  string          `json:"target"`
		Parsed  json.RawMessage `json:"parsed"`
		Refused string          `json:"refused"`
	} `json:"targets"`
	Addresses []struct {
		URL      string `json:"url"`
		Accepted bool   `json:"accepted"`
	} `json:"addresses"`
}

// readURLOpenCases reads docs/spec/cases/url-open.json of the repository that holds this package.
func readURLOpenCases(t *testing.T) urlOpenCases {
	t.Helper()
	data, err := os.ReadFile(filepath.Join(filepath.Dir(caseDirectory(t)), "url-open.json"))
	if err != nil {
		t.Fatal(err)
	}
	var cases urlOpenCases
	if err := json.Unmarshal(data, &cases); err != nil {
		t.Fatal(err)
	}
	return cases
}

// notRunning is the failure of sok open whose address and target passed the checks, in a configuration directory without an application.
const notRunning = "sok: open requires a running application, which answers the surface of this process\n"

// contract: cli.open.checks-before-connecting
func TestOpenChecksEveryTargetOfTheSharedCasesBeforeConnecting(t *testing.T) {
	config := t.TempDir()
	cases := readURLOpenCases(t)
	if len(cases.Targets) == 0 {
		t.Fatal("url-open.json holds no target")
	}
	for _, entry := range cases.Targets {
		code, stdout, stderr := runOpen(t, entry.Target, "--config-dir", config, "https://example.com/")
		if entry.Refused == "" {
			if code != 1 || stdout != "" || stderr != notRunning {
				t.Fatalf("accepted target %q: code %d stdout %q stderr %q", entry.Target, code, stdout, stderr)
			}
			continue
		}
		want := fmt.Sprintf("sok: open: BROWSER_TARGET %s: %s\nusage: sok <command>", entry.Target, entry.Refused)
		if code != 2 || stdout != "" || !strings.HasPrefix(stderr, want) {
			t.Fatalf("%q: code %d stdout %q stderr %q, want %q", entry.Target, code, stdout, stderr, want)
		}
	}
}

// contract: cli.open.checks-before-connecting
func TestOpenChecksEveryAddressOfTheSharedCasesBeforeConnecting(t *testing.T) {
	config := t.TempDir()
	cases := readURLOpenCases(t)
	if len(cases.Addresses) == 0 {
		t.Fatal("url-open.json holds no address")
	}
	for _, entry := range cases.Addresses {
		code, stdout, stderr := runOpen(t, "-", "--config-dir", config, entry.URL)
		if entry.Accepted {
			if code != 1 || stdout != "" || stderr != notRunning {
				t.Fatalf("accepted address %q: code %d stdout %q stderr %q", entry.URL, code, stdout, stderr)
			}
			continue
		}
		want := fmt.Sprintf("sok: open: %s is not an http or https address\nusage: sok <command>", entry.URL)
		if code != 2 || stdout != "" || !strings.HasPrefix(stderr, want) {
			t.Fatalf("%q: code %d stdout %q stderr %q", entry.URL, code, stdout, stderr)
		}
	}
}

// contract: cli.open.target-runs-layout-open
func TestOpenWithoutATargetRunsCoreURLOpenWithoutATarget(t *testing.T) {
	player := playCase(t, "sok-open-modal")
	// The test process runs as a process of a surface, whose environment names the configuration directory.
	t.Setenv(configDirVariable, player.configDir)
	code, stdout, stderr := runOpen(t, "-", "--config-dir", player.configDir, openAddress)
	want := "{\n  \"target\": \"modal\",\n  \"plugin\": \"browser\",\n  \"card\": null,\n  \"tab\": \"dialog/main/browser/@modal-1\"\n}\n"
	if code != 0 || stdout != want {
		t.Fatalf("code %d stdout %q stderr %q", code, stdout, stderr)
	}
}

// contract: cli.open.target-runs-layout-open
func TestOpenRunsCoreURLOpenWithTheTargetTab(t *testing.T) {
	player := playCase(t, "sok-open-tab")
	// The test process runs as a process of a surface, whose environment names the configuration directory.
	t.Setenv(configDirVariable, player.configDir)
	code, stdout, stderr := runOpen(t, "tab", "--config-dir", player.configDir, openAddress)
	want := "{\n  \"target\": \"tab\",\n  \"plugin\": \"browser\",\n  \"card\": \"card-1\",\n  \"tab\": \"tab-21\"\n}\n"
	if code != 0 || stdout != want {
		t.Fatalf("code %d stdout %q stderr %q", code, stdout, stderr)
	}
}

// contract: cli.open.target-runs-layout-open
func TestOpenFromATabOverlayRunsCoreURLOpenInItsWindow(t *testing.T) {
	player := playCase(t, "sok-open-split")
	// The test process runs as a process of a surface, whose environment names the configuration directory.
	t.Setenv(configDirVariable, player.configDir)
	code, stdout, stderr := runOpen(t, "split:bottom", "--config-dir", player.configDir, openAddress)
	want := "{\n  \"target\": \"tab\",\n  \"plugin\": \"browser\",\n  \"card\": \"card-7\",\n  \"tab\": \"tab-22\"\n}\n"
	if code != 0 || stdout != want {
		t.Fatalf("code %d stdout %q stderr %q", code, stdout, stderr)
	}
}

// contract: cli.open.target-runs-layout-open
func TestOpenPassesBrowserTargetAsItIsToTheCommand(t *testing.T) {
	player := playCase(t, "sok-open-card")
	// The test process runs as a process of a surface, whose environment names the configuration directory.
	t.Setenv(configDirVariable, player.configDir)
	code, stdout, stderr := runOpen(t, "modal,tab=card:card-2,plugin=web2", "--config-dir", player.configDir, openAddress)
	want := "{\n  \"target\": \"modal\",\n  \"plugin\": \"web2\",\n  \"card\": null,\n  \"tab\": \"dialog/main/web2/@modal-1\"\n}\n"
	if code != 0 || stdout != want {
		t.Fatalf("code %d stdout %q stderr %q", code, stdout, stderr)
	}
}

// contract: cli.open.window-of-the-process
func TestOpenFailsWithTheRefusalOfTheCommandOrWithoutASurface(t *testing.T) {
	refusal := "process 1 is not a process of a surface"
	player := playCase(t, "sok-open-refused", withText("refusal", refusal))
	// The test process runs as a process of a surface, whose environment names the configuration directory.
	t.Setenv(configDirVariable, player.configDir)
	for _, want := range []string{"sok: the window has no web plugin (-32000)\n", "sok: open: " + refusal + "\n"} {
		code, stdout, stderr := runOpen(t, "-", "--config-dir", player.configDir, openAddress)
		if code != 1 || stdout != "" || stderr != want {
			t.Fatalf("code %d stdout %q stderr %q, want %q", code, stdout, stderr, want)
		}
	}
	if methods := fmt.Sprint(player.methods()); methods != "[agent.surface surface.window command.run agent.surface]" {
		t.Fatalf("methods %s", methods)
	}
}

// contract: cli.open.checks-before-connecting
func TestOpenWithoutARunningApplicationFails(t *testing.T) {
	code, stdout, stderr := runOpen(t, "-", "--config-dir", t.TempDir(), openAddress)
	if code != 1 || stdout != "" || stderr != "sok: open requires a running application, which answers the surface of this process\n" {
		t.Fatalf("code %d stdout %q stderr %q", code, stdout, stderr)
	}
}
