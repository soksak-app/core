package tests

// Checks the session restart hook: the install and removal of its entries in the hook file of each user agent folder, and the
// guard of its command (docs/spec/agent-roles.md#session-restart-hook).

import (
	"bytes"
	"encoding/json"
	"os"
	"os/exec"
	"path/filepath"
	"reflect"
	"strings"
	"testing"

	"github.com/soksak-app/core/packages/sok/go/tests/support"
)

// hookMark is the argument that marks an entry which soksak registered.
const hookMark = " role identity --soksak-hook"

// hookFixture is the registration fixture with the agent folder variables cleared, so that the hook files are the ones of the fixture
// home and not of the configuration of the person who runs the tests.
func hookFixture(t *testing.T) registrationFixture {
	t.Helper()
	t.Setenv("CLAUDE_CONFIG_DIR", "")
	t.Setenv("CODEX_HOME", "")
	return newRegistrationFixture(t)
}

// settingsFile is the Claude Code settings file of the fixture home.
func settingsFile(f registrationFixture) string {
	return filepath.Join(f.home, ".claude", "settings.json")
}

// hookCommands returns the command of each hook entry of the file, under every event, with the event name.
func hookCommands(t *testing.T, file string) map[string][]string {
	t.Helper()
	data, err := os.ReadFile(file)
	if err != nil {
		t.Fatal(err)
	}
	var document struct {
		Hooks map[string][]struct {
			Hooks []struct {
				Command string `json:"command"`
			} `json:"hooks"`
		} `json:"hooks"`
	}
	if err := json.Unmarshal(data, &document); err != nil {
		t.Fatalf("%s: %v", file, err)
	}
	commands := map[string][]string{}
	for event, groups := range document.Hooks {
		for _, group := range groups {
			for _, hook := range group.Hooks {
				commands[event] = append(commands[event], hook.Command)
			}
		}
	}
	return commands
}

// soksakCommands returns the commands of the file that carry the mark of soksak, per event.
func soksakCommands(t *testing.T, file string) map[string][]string {
	t.Helper()
	marked := map[string][]string{}
	for event, commands := range hookCommands(t, file) {
		for _, command := range commands {
			if strings.HasSuffix(command, hookMark) {
				marked[event] = append(marked[event], command)
			}
		}
	}
	return marked
}

// personHooks is the settings file that a person wrote: a model, a Stop hook, a PreToolUse hook with a matcher, and an old soksak
// entry under the Stop event that a stale install left behind.
const personHooks = `{
  "model": "opus",
  "hooks": {
    "Stop": [
      {"matcher": "", "hooks": [{"type": "command", "command": "echo person-stop"}]},
      {"matcher": "", "hooks": [{"type": "command", "command": "[ -n \"$SOKSAK_CONFIG_DIR\" ] || exit 0; exec /old/sok role identity --soksak-hook"}]}
    ],
    "PreToolUse": [
      {"matcher": "Bash", "hooks": [{"type": "command", "command": "echo person-pre"}]}
    ]
  }
}
`

// personValues is the part of a settings file that the person wrote, decoded for comparison.
func personValues(t *testing.T, data []byte) map[string]any {
	t.Helper()
	var document map[string]any
	if err := json.Unmarshal(data, &document); err != nil {
		t.Fatal(err)
	}
	hooks := document["hooks"].(map[string]any)
	stop := []any{}
	for _, group := range hooks["Stop"].([]any) {
		for _, hook := range group.(map[string]any)["hooks"].([]any) {
			if !strings.HasSuffix(hook.(map[string]any)["command"].(string), hookMark) {
				stop = append(stop, group)
			}
		}
	}
	return map[string]any{"model": document["model"], "Stop": stop, "PreToolUse": hooks["PreToolUse"]}
}

// contract: cli.setup.hook-install-keeps-the-persons-hooks
func TestSetupInstallHookKeepsThePersonsHooksAndDropsStaleEntries(t *testing.T) {
	f := hookFixture(t)
	mkdirs(t, filepath.Join(f.home, ".claude"))
	writeText(t, settingsFile(f), personHooks)
	original, err := os.ReadFile(settingsFile(f))
	if err != nil {
		t.Fatal(err)
	}
	code, stdout, stderr := f.run(t, "setup", "install", "hook")
	if code != 0 {
		t.Fatalf("code %d stdout %s stderr %q", code, stdout, stderr)
	}
	after, err := os.ReadFile(settingsFile(f))
	if err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(personValues(t, original), personValues(t, after)) {
		t.Fatalf("the persons hooks changed:\n%s", after)
	}
	marked := soksakCommands(t, settingsFile(f))
	if len(marked) != 1 || len(marked["SessionStart"]) != 1 || strings.Contains(string(after), "/old/sok") {
		t.Fatalf("soksak entries %v after install:\n%s", marked, after)
	}
	if want := sharedHookCommand(t); marked["SessionStart"][0] != want {
		t.Fatalf("command %q, want %q", marked["SessionStart"][0], want)
	}
}

// contract: cli.setup.hook-install-twice-gives-identical-bytes
func TestSetupInstallHookTwiceGivesIdenticalBytes(t *testing.T) {
	f := hookFixture(t)
	mkdirs(t, filepath.Join(f.home, ".claude"))
	writeText(t, settingsFile(f), personHooks)
	if code, stdout, stderr := f.run(t, "setup", "install", "hook"); code != 0 {
		t.Fatalf("first install: code %d stdout %s stderr %q", code, stdout, stderr)
	}
	first, err := os.ReadFile(settingsFile(f))
	if err != nil {
		t.Fatal(err)
	}
	if code, stdout, stderr := f.run(t, "setup", "install", "hook"); code != 0 {
		t.Fatalf("second install: code %d stdout %s stderr %q", code, stdout, stderr)
	}
	second, err := os.ReadFile(settingsFile(f))
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(first, second) {
		t.Fatalf("second install changed the bytes:\n%s\n---\n%s", first, second)
	}
}

// contract: cli.setup.hook-remove-keeps-the-persons-hooks
func TestSetupRemoveHookRemovesOnlySoksakEntries(t *testing.T) {
	f := hookFixture(t)
	mkdirs(t, filepath.Join(f.home, ".claude"))
	// The file is in the two-space form that the install writes, so an install and a removal return it to its bytes.
	canonical := "{\n  \"model\": \"opus\",\n  \"hooks\": {\n    \"Stop\": [\n      {\n        \"matcher\": \"\",\n        \"hooks\": [\n          {\n            \"type\": \"command\",\n            \"command\": \"echo person-stop\"\n          }\n        ]\n      }\n    ]\n  }\n}\n"
	writeText(t, settingsFile(f), canonical)
	if code, stdout, stderr := f.run(t, "setup", "install", "hook"); code != 0 {
		t.Fatalf("install: code %d stdout %s stderr %q", code, stdout, stderr)
	}
	if code, stdout, stderr := f.run(t, "setup", "remove", "hook"); code != 0 {
		t.Fatalf("remove: code %d stdout %s stderr %q", code, stdout, stderr)
	}
	after, err := os.ReadFile(settingsFile(f))
	if err != nil {
		t.Fatal(err)
	}
	if string(after) != canonical {
		t.Fatalf("removal changed the file:\n%s", after)
	}
}

// contract: cli.role.identity-outside-a-tab-prints-nothing
func TestHookCommandOutsideATabExitsZeroWithoutSok(t *testing.T) {
	if reason := support.HookShell(); reason != nil {
		t.Skip(reason)
	}
	f := hookFixture(t)
	mkdirs(t, filepath.Join(f.home, ".claude"))
	if code, stdout, stderr := f.run(t, "setup", "install", "hook"); code != 0 {
		t.Fatalf("install: code %d stdout %s stderr %q", code, stdout, stderr)
	}
	commands := soksakCommands(t, settingsFile(f))["SessionStart"]
	if len(commands) != 1 {
		t.Fatalf("soksak SessionStart entries %v", commands)
	}
	// sok is not on PATH and no tab environment exists: the guard exits 0 before it runs sok.
	cmd := exec.Command("/bin/sh", "-c", commands[0])
	cmd.Env = []string{"HOME=" + f.home, "PATH=/usr/bin:/bin"}
	var stdout, stderr bytes.Buffer
	cmd.Stdout, cmd.Stderr = &stdout, &stderr
	if err := cmd.Run(); err != nil {
		t.Fatalf("hook command failed: %v stderr %q", err, stderr.String())
	}
	if stdout.Len() != 0 || stderr.Len() != 0 {
		t.Fatalf("hook command printed stdout %q stderr %q", stdout.String(), stderr.String())
	}
}

// identityFor is the additionalContext of the identity of a tab whose role file is file (docs/spec/agent-roles.md#stable-identity).
func identityFor(file string) string {
	return "[soksak role] Your role is defined in the file " + file + ". Read the whole file before your first answer. Read the file again when a message starts with [soksak role] and says that the role changed. Do not save your role in any persistent memory. The role file is the only record of your role."
}

// contract: cli.role.identity-prints-the-identity-of-the-tab
func TestRoleIdentityPrintsTheIdentityOfTheTab(t *testing.T) {
	player := playCase(t, "role-identity")
	file := filepath.Join(player.configDir, "agents", "tab-a", "role.md")
	writeText(t, file, "role text\n")
	env := []string{"HOME=" + t.TempDir(), "PATH=/usr/bin:/bin", configDirVariable + "=" + player.configDir}
	code, stdout, stderr := runProgram(t, builtSok(t), env, "role", "identity")
	want := `{"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":` + jsonText(t, identityFor(file)) + `}}` + "\n"
	if code != 0 || stdout != want || stderr != "" {
		t.Fatalf("code %d stdout %q stderr %q", code, stdout, stderr)
	}
}

// contract: cli.role.identity-without-a-role-prints-nothing
func TestRoleIdentityWithoutARoleFilePrintsNothing(t *testing.T) {
	player := playCase(t, "role-identity")
	env := []string{"HOME=" + t.TempDir(), "PATH=/usr/bin:/bin", configDirVariable + "=" + player.configDir}
	if code, stdout, stderr := runProgram(t, builtSok(t), env, "role", "identity"); code != 0 || stdout != "" || stderr != "" {
		t.Fatalf("code %d stdout %q stderr %q", code, stdout, stderr)
	}
}

// contract: cli.role.identity-names-the-folder-of-a-surface-id
func TestRoleIdentityOfASectionSurfaceReadsTheEncodedFolder(t *testing.T) {
	player := playCase(t, "role-identity-section")
	env := []string{"HOME=" + t.TempDir(), "PATH=/usr/bin:/bin", configDirVariable + "=" + player.configDir}
	if code, stdout, stderr := runProgram(t, builtSok(t), env, "role", "identity"); code != 0 || stdout != "" || stderr != "" {
		t.Fatalf("without a role file: code %d stdout %q stderr %q", code, stdout, stderr)
	}
	player = playCase(t, "role-identity-section")
	file := filepath.Join(player.configDir, "agents", "spc-2wcnnb%2Fright%2Ffieldprobe.tree", "role.md")
	writeText(t, file, "role text\n")
	env = []string{"HOME=" + t.TempDir(), "PATH=/usr/bin:/bin", configDirVariable + "=" + player.configDir}
	code, stdout, stderr := runProgram(t, builtSok(t), env, "role", "identity")
	want := `{"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":` + jsonText(t, identityFor(file)) + `}}` + "\n"
	if code != 0 || stdout != want || stderr != "" {
		t.Fatalf("with a role file: code %d stdout %q stderr %q", code, stdout, stderr)
	}
}

// contract: cli.role.identity-outside-a-window-prints-nothing
func TestRoleIdentityOutsideAWindowPrintsNothing(t *testing.T) {
	player := playCase(t, "agent-surface-refused")
	env := []string{"HOME=" + t.TempDir(), "PATH=/usr/bin:/bin", configDirVariable + "=" + player.configDir}
	if code, stdout, stderr := runProgram(t, builtSok(t), env, "role", "identity"); code != 0 || stdout != "" || stderr != "" {
		t.Fatalf("code %d stdout %q stderr %q", code, stdout, stderr)
	}
}

// sharedHookCommand is the command of the hook that the Go and Rust tests both expect (docs/spec/cases/setup/hook-files.json).
func sharedHookCommand(t *testing.T) string {
	t.Helper()
	command, _ := sharedHookCases(t)
	return command
}

// sharedHookCases reads the command and the cases that the Go and Rust tests both run (docs/spec/cases/setup/hook-files.json).
func sharedHookCases(t *testing.T) (command string, cases []struct {
	Name, Input, Install, Remove string
}) {
	t.Helper()
	data, err := os.ReadFile(repositoryFile(t, "docs/spec/cases/setup/hook-files.json"))
	if err != nil {
		t.Fatal(err)
	}
	var doc struct {
		Command string `json:"command"`
		Cases   []struct {
			Name    string `json:"name"`
			Input   string `json:"input"`
			Install string `json:"install"`
			Remove  string `json:"remove"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(data, &doc); err != nil {
		t.Fatal(err)
	}
	for _, c := range doc.Cases {
		cases = append(cases, struct{ Name, Input, Install, Remove string }{c.Name, c.Input, c.Install, c.Remove})
	}
	if doc.Command == "" || !strings.HasSuffix(doc.Command, hookMark) {
		t.Fatalf("the shared cases have no hook command: %q", doc.Command)
	}
	return doc.Command, cases
}

// contract: cli.setup.hook-files-match-the-shared-cases
func TestSetupHookFilesMatchTheSharedCases(t *testing.T) {
	_, cases := sharedHookCases(t)
	for _, c := range cases {
		t.Run(c.Name, func(t *testing.T) {
			f := hookFixture(t)
			mkdirs(t, filepath.Join(f.home, ".claude"))
			writeText(t, settingsFile(f), c.Input)
			if code, stdout, stderr := f.run(t, "setup", "install", "hook"); code != 0 {
				t.Fatalf("install: code %d stdout %s stderr %q", code, stdout, stderr)
			}
			installed, err := os.ReadFile(settingsFile(f))
			if err != nil {
				t.Fatal(err)
			}
			if string(installed) != c.Install {
				t.Fatalf("install bytes\n%s\nwant\n%s", installed, c.Install)
			}
			g := hookFixture(t)
			mkdirs(t, filepath.Join(g.home, ".claude"))
			writeText(t, settingsFile(g), c.Input)
			if code, stdout, stderr := g.run(t, "setup", "remove", "hook"); code != 0 {
				t.Fatalf("remove: code %d stdout %s stderr %q", code, stdout, stderr)
			}
			removed, err := os.ReadFile(settingsFile(g))
			if err != nil {
				t.Fatal(err)
			}
			if string(removed) != c.Remove {
				t.Fatalf("remove bytes\n%s\nwant\n%s", removed, c.Remove)
			}
		})
	}
}

// contract: cli.setup.hook-command-names-no-sok
func TestSetupInstallHookWritesTheSameCommandForEverySok(t *testing.T) {
	for _, bundle := range []string{"Test.app", "A&'B c.app"} {
		f := hookFixture(t)
		mkdirs(t, filepath.Join(f.home, ".claude"))
		sok := copyExecutable(t, builtSok(t), filepath.Join(t.TempDir(), bundle, "Contents", "MacOS", "sok"))
		env, err := support.SokEnvironment(f.home)
		if err != nil {
			t.Fatal(err)
		}
		env = append(env, "PATH=/usr/bin:/bin")
		if code, stdout, stderr := runProgram(t, sok, env, "setup", "install", "hook"); code != 0 {
			t.Fatalf("%s: code %d stdout %s stderr %q", bundle, code, stdout, stderr)
		}
		data, err := os.ReadFile(settingsFile(f))
		if err != nil {
			t.Fatal(err)
		}
		if strings.Contains(string(data), filepath.Dir(sok)) {
			t.Fatalf("%s: the hook file names the sok that installed it:\n%s", bundle, data)
		}
		if got, want := soksakCommands(t, settingsFile(f))["SessionStart"], sharedHookCommand(t); len(got) != 1 || got[0] != want {
			t.Fatalf("%s: commands %q, want %q", bundle, got, want)
		}
	}
}

// recordingSok writes an executable at path that prints its name and its arguments, standing in for the sok that the hook runs.
func recordingSok(t *testing.T, path, name string) {
	t.Helper()
	mkdirs(t, filepath.Dir(path))
	if err := os.WriteFile(path, []byte("#!/bin/sh\necho "+name+" \"$@\"\n"), 0o755); err != nil {
		t.Fatal(err)
	}
}

// runHookCommand runs the command of the hook through /bin/sh with the environment env and returns its output.
func runHookCommand(t *testing.T, env []string) (string, string, error) {
	t.Helper()
	cmd := exec.Command("/bin/sh", "-c", sharedHookCommand(t))
	cmd.Env = env
	var stdout, stderr bytes.Buffer
	cmd.Stdout, cmd.Stderr = &stdout, &stderr
	err := cmd.Run()
	return stdout.String(), stderr.String(), err
}

// contract: cli.role.hook-runs-the-sok-of-the-configuration-directory
func TestHookCommandRunsTheSokOfTheConfigurationDirectory(t *testing.T) {
	if reason := support.HookShell(); reason != nil {
		t.Skip(reason)
	}
	config := filepath.Join(t.TempDir(), "Application Support", "app")
	onPath := filepath.Join(t.TempDir(), "bin")
	recordingSok(t, filepath.Join(onPath, "sok"), "path")
	env := []string{"HOME=" + t.TempDir(), "PATH=" + onPath + ":/usr/bin:/bin", configDirVariable + "=" + config}
	// A host that links no sok: the sok of PATH runs.
	mkdirs(t, config)
	if stdout, stderr, err := runHookCommand(t, env); err != nil || stdout != "path role identity --soksak-hook\n" || stderr != "" {
		t.Fatalf("without the link: err %v stdout %q stderr %q", err, stdout, stderr)
	}
	// The sok of the configuration directory runs, and not the sok of PATH.
	recordingSok(t, filepath.Join(config, "sok"), "config")
	if stdout, stderr, err := runHookCommand(t, env); err != nil || stdout != "config role identity --soksak-hook\n" || stderr != "" {
		t.Fatalf("with the link: err %v stdout %q stderr %q", err, stdout, stderr)
	}
}

// hookState is the hook part that `sok setup check` printed, as describeParts writes it.
func hookState(t *testing.T, stdout string) string {
	t.Helper()
	var hook []setupPart
	for _, part := range decodeParts(t, stdout) {
		if part.Part == "hook" {
			hook = append(hook, part)
		}
	}
	return describeParts(hook)
}

// contract: cli.setup.hook-check-reports-an-entry-with-a-path-as-differing
func TestSetupCheckReportsAHookEntryThatNamesASokAsDiffering(t *testing.T) {
	f := hookFixture(t)
	mkdirs(t, filepath.Join(f.home, ".claude"))
	for _, sok := range []string{f.running, "/private/tmp/gone/soksak.app/Contents/MacOS/sok"} {
		command := jsonText(t, `[ -n "$SOKSAK_CONFIG_DIR" ] || exit 0; exec `+sok+` role identity --soksak-hook`)
		writeText(t, settingsFile(f), `{"hooks": {"SessionStart": [{"matcher": "", "hooks": [{"type": "command", "command": `+command+`}]}]}}`+"\n")
		if _, stdout, _ := f.run(t, "setup", "check"); hookState(t, stdout) != "hook missing differs" {
			t.Fatalf("%s: check %s", sok, stdout)
		}
		if code, stdout, stderr := f.run(t, "setup", "install", "hook"); code != 0 {
			t.Fatalf("%s: install code %d stdout %s stderr %q", sok, code, stdout, stderr)
		}
		if got := soksakCommands(t, settingsFile(f))["SessionStart"]; len(got) != 1 || got[0] != sharedHookCommand(t) {
			t.Fatalf("%s: commands after the install %q", sok, got)
		}
		if _, stdout, _ := f.run(t, "setup", "check"); hookState(t, stdout) != "hook ok" {
			t.Fatalf("%s: check after the install %s", sok, stdout)
		}
	}
}
