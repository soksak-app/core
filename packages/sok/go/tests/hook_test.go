package tests

// Checks the session restart hook: the install and removal of its entries in the hook file of each user agent folder, and the
// guard of its command (docs/spec/agent-roles.md#session-restart-hook).

import (
	"bytes"
	"encoding/json"
	"os"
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

// soksakEntries returns the members of each entry of the file that carries the mark of soksak, per event.
func soksakEntries(t *testing.T, file string) map[string][]map[string]string {
	t.Helper()
	data, err := os.ReadFile(file)
	if err != nil {
		t.Fatal(err)
	}
	var document struct {
		Hooks map[string][]struct {
			Hooks []map[string]string `json:"hooks"`
		} `json:"hooks"`
	}
	if err := json.Unmarshal(data, &document); err != nil {
		t.Fatalf("%s: %v", file, err)
	}
	marked := map[string][]map[string]string{}
	for event, groups := range document.Hooks {
		for _, group := range groups {
			for _, hook := range group.Hooks {
				if strings.HasSuffix(hook["command"], hookMark) {
					marked[event] = append(marked[event], hook)
				}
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
	if want := sharedHookEntry(t, "claude"); !reflect.DeepEqual(soksakEntries(t, settingsFile(f))["SessionStart"], []map[string]string{want}) {
		t.Fatalf("entries %v, want %v", soksakEntries(t, settingsFile(f)), want)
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

// installedHookEntries installs the hook into the Claude Code and the Codex folder of a new fixture home, checks that each file holds
// the one shared entry of its agent on this system, and returns the entries by agent.
func installedHookEntries(t *testing.T) map[string]map[string]string {
	t.Helper()
	f := hookFixture(t)
	mkdirs(t, filepath.Join(f.home, ".claude"), filepath.Join(f.home, ".codex"))
	if code, stdout, stderr := f.run(t, "setup", "install", "hook"); code != 0 {
		t.Fatalf("install: code %d stdout %s stderr %q", code, stdout, stderr)
	}
	files := map[string]string{"claude": settingsFile(f), "codex": filepath.Join(f.home, ".codex", "hooks.json")}
	entries := map[string]map[string]string{}
	for agent, file := range files {
		got, want := soksakEntries(t, file), sharedHookEntry(t, agent)
		if len(got) != 1 || !reflect.DeepEqual(got["SessionStart"], []map[string]string{want}) {
			t.Fatalf("%s: soksak entries %v, want %v", file, got, want)
		}
		entries[agent] = want
	}
	return entries
}

// runHookEntry runs the hook entry as its agent runs it on this system, with the environment of a sok in a new home, PATH and the
// variables, and returns its output.
func runHookEntry(t *testing.T, entry map[string]string, path string, variables ...string) (string, string, error) {
	t.Helper()
	cmd, err := support.HookCommand(entry)
	if err != nil {
		t.Fatal(err)
	}
	env, err := support.SokEnvironment(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	cmd.Env = append(append(env, "PATH="+path), variables...)
	var stdout, stderr bytes.Buffer
	cmd.Stdout, cmd.Stderr = &stdout, &stderr
	err = cmd.Run()
	return stdout.String(), stderr.String(), err
}

// contract: cli.role.identity-outside-a-tab-prints-nothing
func TestHookCommandOutsideATabExitsZeroWithoutSok(t *testing.T) {
	for agent, entry := range installedHookEntries(t) {
		// sok is not on PATH and no tab environment exists: the guard exits 0 before it runs sok.
		if stdout, stderr, err := runHookEntry(t, entry, t.TempDir()); err != nil || stdout != "" || stderr != "" {
			t.Fatalf("%s: err %v stdout %q stderr %q", agent, err, stdout, stderr)
		}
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

// sharedHookFile reads the members of docs/spec/cases/setup/hook-files.json, which the Go and Rust tests both run.
func sharedHookFile(t *testing.T) map[string]json.RawMessage {
	t.Helper()
	data, err := os.ReadFile(repositoryFile(t, "docs/spec/cases/setup/hook-files.json"))
	if err != nil {
		t.Fatal(err)
	}
	var doc map[string]json.RawMessage
	if err := json.Unmarshal(data, &doc); err != nil {
		t.Fatal(err)
	}
	return doc
}

// sharedHookEntry is the hook entry that the install writes for the agent, claude or codex, on this system: the entry of the
// command of the shared cases, or the entry of the agent in the member of support.HookCaseForm.
func sharedHookEntry(t *testing.T, agent string) map[string]string {
	t.Helper()
	form := support.HookCaseForm()
	if form == "" {
		return map[string]string{"type": "command", "command": sharedHookCommand(t)}
	}
	var entries map[string]map[string]string
	if err := json.Unmarshal(sharedHookFile(t)[form], &entries); err != nil {
		t.Fatalf("the member %s of the shared hook cases: %v", form, err)
	}
	entry := entries[agent]
	if !strings.HasSuffix(entry["command"], hookMark) {
		t.Fatalf("the member %s of the shared hook cases has no entry of %s: %v", form, agent, entries)
	}
	return entry
}

// sharedHookCases reads the command and the cases that the Go and Rust tests both run (docs/spec/cases/setup/hook-files.json), each
// case with the install bytes of this system.
func sharedHookCases(t *testing.T) (command string, cases []struct {
	Name, Input, Install, Remove string
}) {
	t.Helper()
	doc := sharedHookFile(t)
	var raw []map[string]json.RawMessage
	if err := json.Unmarshal(doc["command"], &command); err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(doc["cases"], &raw); err != nil {
		t.Fatal(err)
	}
	form := support.HookCaseForm()
	for _, members := range raw {
		var c struct{ Name, Input, Install, Remove string }
		for key, field := range map[string]*string{"name": &c.Name, "input": &c.Input, "install": &c.Install, "remove": &c.Remove} {
			if err := json.Unmarshal(members[key], field); err != nil {
				t.Fatalf("the member %s of a shared hook case: %v", key, err)
			}
		}
		if form != "" {
			var forms struct {
				Install string `json:"install"`
			}
			if err := json.Unmarshal(members[form], &forms); err != nil || forms.Install == "" {
				t.Fatalf("%s: no install bytes in the member %s: %v", c.Name, form, err)
			}
			c.Install = forms.Install
		}
		cases = append(cases, c)
	}
	if command == "" || !strings.HasSuffix(command, hookMark) {
		t.Fatalf("the shared cases have no hook command: %q", command)
	}
	return command, cases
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
		if got, want := soksakEntries(t, settingsFile(f)), sharedHookEntry(t, "claude"); len(got) != 1 || !reflect.DeepEqual(got["SessionStart"], []map[string]string{want}) {
			t.Fatalf("%s: entries %v, want %v", bundle, got, want)
		}
	}
}

// contract: cli.role.hook-runs-the-sok-of-path
func TestHookCommandRunsTheSokOfPATH(t *testing.T) {
	for agent, entry := range installedHookEntries(t) {
		// A configuration directory without a sok: the sok of PATH runs, here the fixture program, which records its arguments.
		config := filepath.Join(t.TempDir(), "Application Support", "app")
		mkdirs(t, config)
		onPath := setupFixture(t, filepath.Base(support.ExecutablePath("sok")))
		log := filepath.Join(t.TempDir(), "commands.log")
		stdout, stderr, err := runHookEntry(t, entry, onPath, configDirVariable+"="+config, "SETUP_FIXTURE_LOG="+log)
		if err != nil || stdout != "" || stderr != "" {
			t.Fatalf("%s: err %v stdout %q stderr %q", agent, err, stdout, stderr)
		}
		if ran, err := os.ReadFile(log); err != nil || string(ran) != "sok role identity --soksak-hook\n" {
			t.Fatalf("%s: the sok of PATH ran %q (%v)", agent, ran, err)
		}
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
		if got, want := soksakEntries(t, settingsFile(f)), sharedHookEntry(t, "claude"); len(got) != 1 || !reflect.DeepEqual(got["SessionStart"], []map[string]string{want}) {
			t.Fatalf("%s: entries after the install %v, want %v", sok, got, want)
		}
		if _, stdout, _ := f.run(t, "setup", "check"); hookState(t, stdout) != "hook ok" {
			t.Fatalf("%s: check after the install %s", sok, stdout)
		}
	}
}
