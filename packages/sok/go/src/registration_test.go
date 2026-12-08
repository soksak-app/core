package sok

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	supportplatform "github.com/soksak-app/core/packages/sok/go/tests/support/platform"
	_ "github.com/soksak-app/core/packages/sok/go/tests/support/platform/darwin"
	_ "github.com/soksak-app/core/packages/sok/go/tests/support/platform/linux"
	_ "github.com/soksak-app/core/packages/sok/go/tests/support/platform/windows"
)

// The search of a command reads the folders of the PATH text in order, skips an empty folder and a file that is no program of the
// system, and gives the canonical path of the first executable regular file. The program files are those of the system: a file
// with an execute bit on Unix, and a file with an extension of PATHEXT on Windows.
// contract: cli.registration.command-search-follows-the-path
func TestTheSearchOfACommandGivesTheFirstExecutableFileOfThePath(t *testing.T) {
	root, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	plain, linked, actual := filepath.Join(root, "plain"), filepath.Join(root, "linked"), filepath.Join(root, "actual")
	for _, dir := range []string{plain, linked, actual} {
		if err := os.Mkdir(dir, 0o700); err != nil {
			t.Fatal(err)
		}
	}
	system, err := supportplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	if _, err := system.ProgramFile(plain, "claude", false); err != nil {
		t.Fatal(err)
	}
	program, err := system.ProgramFile(actual, "claude", true)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.Symlink(program, filepath.Join(linked, filepath.Base(program))); err != nil {
		t.Fatal(err)
	}
	found, err := findOnPath(string(filepath.ListSeparator)+plain+string(filepath.ListSeparator)+linked, "claude")
	if err != nil || found != program {
		t.Fatalf("findOnPath = %q, %v; want %q", found, err, program)
	}
	if found, err := findOnPath(plain, "claude"); err != nil || found != "" {
		t.Fatalf("findOnPath without an executable = %q, %v; want none", found, err)
	}
}

// The configuration file of the claude command is .claude.json in CLAUDE_CONFIG_DIR when it is set and not empty, and in the
// home otherwise.
// contract: cli.registration.claude-configuration-file-follows-claude-config-dir
func TestTheClaudeConfigurationFileFollowsClaudeConfigDir(t *testing.T) {
	home, folder, empty := "/home/probe", "/etc/claude", ""
	cases := []struct {
		environment AgentEnvironment
		want        string
	}{
		{AgentEnvironment{Home: &home, ClaudeConfigDir: &folder}, filepath.Join(folder, ".claude.json")},
		{AgentEnvironment{Home: &home, ClaudeConfigDir: &empty}, filepath.Join(home, ".claude.json")},
		{AgentEnvironment{Home: &home}, filepath.Join(home, ".claude.json")},
	}
	for _, c := range cases {
		if file, err := (Setup{Environment: c.environment}).claudeConfigFile(); err != nil || file != c.want {
			t.Errorf("claudeConfigFile = %q, %v; want %q", file, err, c.want)
		}
	}
	if _, err := (Setup{}).claudeConfigFile(); err == nil || err.Error() != "HOME is not set" {
		t.Fatalf("claudeConfigFile without a home = %v", err)
	}
}

// The registration entry is mcpServers.soksak of the configuration file as compact JSON; a missing file, a missing
// mcpServers and a missing entry give none, and a file that is not a JSON object is refused with its path.
// contract: cli.registration.entry-is-read-from-the-configuration-file
func TestTheRegistrationEntryIsReadFromTheConfigurationFile(t *testing.T) {
	dir := t.TempDir()
	file := filepath.Join(dir, ".claude.json")
	write := func(text string) {
		if err := os.WriteFile(file, []byte(text), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	if entry, err := readRegistration(file); err != nil || entry != nil {
		t.Fatalf("readRegistration of a missing file = %s, %v", entry, err)
	}
	for _, text := range []string{`{}`, `{"mcpServers":null}`, `{"mcpServers":{"other":{}}}`} {
		write(text)
		if entry, err := readRegistration(file); err != nil || entry != nil {
			t.Fatalf("readRegistration(%s) = %s, %v; want none", text, entry, err)
		}
	}
	write("{\"mcpServers\": {\"soksak\": {\n  \"type\": \"stdio\",\n  \"args\": [\"mcp\"]\n}}}")
	if entry, err := readRegistration(file); err != nil || string(entry) != `{"type":"stdio","args":["mcp"]}` {
		t.Fatalf("readRegistration = %s, %v", entry, err)
	}
	for _, c := range []struct{ text, want string }{
		{`{"mcpServers":[1]}`, file + ": mcpServers is not an object"},
		{`[1]`, file + " is not a JSON object"},
		{"{\n  \"mcpServers\": ,\n}", file + " is not valid JSON at line 2 column 17"},
	} {
		write(c.text)
		if _, err := readRegistration(file); err == nil || err.Error() != c.want {
			t.Errorf("readRegistration(%q) = %v, want %q", c.text, err, c.want)
		}
	}
}

// An entry is current when it is the stdio registration of the registered sok with the argument mcp and no variables.
// contract: cli.registration.current-only-for-the-stdio-entry-of-the-sok
func TestARegistrationIsCurrentOnlyForTheStdioEntryOfTheRegisteredSok(t *testing.T) {
	sok := "/Applications/soksak.app/Contents/MacOS/sok"
	cases := []struct {
		entry string
		want  bool
	}{
		{`{"type":"stdio","command":"` + sok + `","args":["mcp"]}`, true},
		{`{"type":"stdio","command":"` + sok + `","args":["mcp"],"env":{}}`, true},
		{`{"type":"stdio","command":"` + sok + `","args":["mcp"],"env":{"A":"1"}}`, false},
		{`{"type":"stdio","command":"/usr/local/bin/sok","args":["mcp"]}`, false},
		{`{"type":"sse","command":"` + sok + `","args":["mcp"]}`, false},
		{`{"type":"stdio","command":"` + sok + `","args":["mcp","--verbose"]}`, false},
		{`"soksak"`, false},
	}
	for _, c := range cases {
		if got := registrationCurrent(json.RawMessage(c.entry), sok); got != c.want {
			t.Errorf("registrationCurrent(%s) = %v, want %v", c.entry, got, c.want)
		}
	}
}
