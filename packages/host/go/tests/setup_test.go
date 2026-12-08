package host_test

// The setup parts in the application (docs/spec/cli.md#agents-in-the-application): the host reads the environment of the person,
// brings the skill current at start and runs the setup operations of the setup library. The checks read the environment in the
// form that the platform reads it: where the system holds no environment of a logon apart from a shell, the real login shell
// /bin/zsh runs with start files in a disposable home; where it holds one (Windows), the read starts the sok with a logon block of
// the disposable home, and a stand-in sok, the sidecar fixture program, takes the place of the start files where a check needs
// their output, a process that they leave or their wait. The sok of this module is built once, and the external commands are the
// setup fixture program (docs/spec/cases/setup/fixture.go).

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
	sok "github.com/soksak-app/core/packages/sok/go/src"
	sokplatform "github.com/soksak-app/core/packages/sok/go/src/platform"
)

// The login shell of the checks on a system without a logon environment: zsh reads .zprofile and .zshrc of the disposable home as a
// login and interactive shell.
const setupShell = "/bin/zsh"

// setupSok builds the sok of this module into a temporary folder of the test, before the test changes the home, so the build uses
// the build cache of the environment that the test process started with.
func setupSok(t *testing.T) string {
	t.Helper()
	path := filepath.Join(t.TempDir(), sokSystem(t).ProgramFile("sok"))
	build := exec.Command("go", "build", "-o", path, "github.com/soksak-app/core/packages/sok/go/src/cmd/sok")
	if output, err := build.CombinedOutput(); err != nil {
		t.Fatalf("go build sok: %v\n%s", err, output)
	}
	return path
}

// sokSystem is the platform of the sok library, which names the program files and the variable of the home.
func sokSystem(t *testing.T) sokplatform.Platform {
	t.Helper()
	system, err := sokplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	return system
}

// setupLogin is the platform of this system with the environment of the disposable home: /bin/zsh as the login shell, because the
// test cannot change the user database, or the logon block of the home, to which a new logon appends the user variable Path, as
// the system does.
type setupLogin struct {
	platform.Platform
	t     *testing.T
	held  bool
	block []string
}

func (l setupLogin) LoginShell() (string, error) {
	if l.held {
		return l.Platform.LoginShell()
	}
	return setupShell, nil
}

func (l setupLogin) LogonEnvironment() ([]string, bool, error) {
	if !l.held {
		return l.Platform.LogonEnvironment()
	}
	block := slices.Clone(l.block)
	if user := support.UserPath(l.t); user != "" {
		for i, variable := range block {
			if strings.HasPrefix(variable, "PATH=") {
				block[i] = variable + string(os.PathListSeparator) + user
			}
		}
	}
	return block, true, nil
}

// copyTo copies the file to path with mode 0755 and returns the canonical path of the copy.
func copyTo(t *testing.T, source, path string) string {
	t.Helper()
	data, err := os.ReadFile(source)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, data, 0o755); err != nil {
		t.Fatal(err)
	}
	canonical, err := filepath.EvalSymlinks(path)
	if err != nil {
		t.Fatal(err)
	}
	return canonical
}

// startStep is one step of the start of the environment of the person before the environment line: the start files of the login
// shell, or the stand-in sok of the logon read.
type startStep struct {
	op            string
	text, operand string
}

// startOutput writes text to standard output.
func startOutput(text string) startStep { return startStep{op: "output", text: text} }

// startError writes text to standard error.
func startError(text string) startStep { return startStep{op: "error", text: text} }

// startBackground starts a process that holds the output open after the line and writes its process id to file.
func startBackground(file string) startStep { return startStep{op: "background", text: file} }

// startExit ends the start with the exit code.
func startExit(code int) startStep { return startStep{op: "exit", text: strconv.Itoa(code)} }

// startProcessID writes the process id of the start to file.
func startProcessID(file string) startStep { return startStep{op: "pid", text: file} }

// startWait reads a line of the gate.
func startWait(gate string) startStep { return startStep{op: "wait", text: gate} }

// startWaitOnce reads a line of the gate and creates marker, unless marker exists.
func startWaitOnce(gate, marker string) startStep {
	return startStep{op: "once", text: gate, operand: marker}
}

// startSystemPath gives the environment the PATH of the system alone, without the folders of the home.
func startSystemPath() startStep { return startStep{op: "system-path"} }

// newGate is a FIFO that a step reads and the test writes: a reader waits until the test writes a line.
func newGate(t *testing.T) *testplatform.Fifo {
	t.Helper()
	gate, err := testplatform.NewFifo(t.TempDir(), "gate")
	if err != nil {
		t.Fatal(err)
	}
	if err := gate.Hold(); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { gate.Close() })
	return gate
}

// setupHome is a disposable home whose environment finds the claude fixture and the sok of an application only through its PATH,
// and sets CLAUDE_CONFIG_DIR.
type setupHome struct {
	home, sok, log, config string
	// shell is the login shell that the failures of the read name.
	shell string
	login setupLogin
}

func newSetupHome(t *testing.T, steps ...startStep) setupHome {
	t.Helper()
	system, err := platform.Current()
	if err != nil {
		t.Fatal(err)
	}
	_, held, err := system.LogonEnvironment()
	if err != nil {
		t.Fatal(err)
	}
	// The user PATH registration writes the user variables of a system that holds them, which stay those of the test.
	support.IsolateUserEnvironment(t)
	built := setupSok(t)
	home, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	// The space in the application folder makes the step quote <sok>.
	folder := filepath.Join(home, "Applications", "Fixture App.app", "Contents", "MacOS")
	standIn := held && slices.ContainsFunc(steps, func(step startStep) bool { return step.op != "system-path" })
	var bundle string
	if standIn {
		if err := os.MkdirAll(folder, 0o755); err != nil {
			t.Fatal(err)
		}
		support.Fixture(t, folder, "sok", "exit 2\n")
		bundle, err = filepath.EvalSymlinks(filepath.Join(folder, sokSystem(t).ProgramFile("sok")))
		if err != nil {
			t.Fatal(err)
		}
	} else {
		bundle = copyTo(t, built, filepath.Join(folder, sokSystem(t).ProgramFile("sok")))
		// The first run of a new executable can wait at its start while the system checks the file, so the test runs it once before
		// the bound of the read applies.
		if output, err := exec.Command(bundle, "setup", "environment").CombinedOutput(); err != nil {
			t.Fatalf("the first run of %s: %v\n%s", bundle, err, output)
		}
	}
	tools := filepath.Join(home, "tools")
	// The fixture as sudo records a run of sudo, which no operation of the application may start.
	for _, name := range []string{"claude", "sudo"} {
		copyTo(t, support.SetupFixtureProgram(t), filepath.Join(tools, sokSystem(t).ProgramFile(name)))
	}
	config := filepath.Join(home, "agent-config")
	for _, dir := range []string{filepath.Join(home, ".claude"), config} {
		if err := os.MkdirAll(dir, 0o755); err != nil {
			t.Fatal(err)
		}
	}
	log := filepath.Join(t.TempDir(), "commands.log")
	h := setupHome{home: home, sok: bundle, log: log, config: config, shell: setupShell,
		login: setupLogin{Platform: system, t: t, held: held}}
	if held {
		h.shell, err = system.LoginShell()
		if err != nil {
			t.Fatal(err)
		}
		h.login.block = logonBlock(t, home, folder, tools, config, steps)
		if standIn {
			control := standInControl(t, steps) + "write " + environmentLine(t, h.login.block) + "\nexit 0\n"
			if err := os.WriteFile(filepath.Join(folder, "control"), []byte(control), 0o644); err != nil {
				t.Fatal(err)
			}
		}
	} else {
		// The login PATH leaves out every directory that holds a codex command, so the registration with codex runs the same way on
		// any machine; the codex registration has its own case (docs/spec/cli.md#mcp-registration).
		zprofile := fmt.Sprintf("export PATH=%q:%q:$PATH\nwithout=\"\"\nfor dir in ${(s,:,)PATH}; do [ -x \"$dir/codex\" ] || without=\"$without:$dir\"; done\nexport PATH=\"${without#:}\"\nexport CLAUDE_CONFIG_DIR=%q\n", folder, tools, config)
		for name, text := range map[string]string{".zprofile": zprofile, ".zshrc": startFiles(steps)} {
			if err := os.WriteFile(filepath.Join(home, name), []byte(text), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		t.Setenv("ZDOTDIR", "")
		os.Unsetenv("ZDOTDIR")
	}
	t.Setenv(sokSystem(t).HomeVariable(), home)
	for _, name := range []string{"CLAUDE_CONFIG_DIR", "SETUP_FIXTURE_FAIL", "SETUP_FIXTURE_SKIP_WRITE"} {
		t.Setenv(name, "")
		os.Unsetenv(name)
	}
	// The commands that the setup library starts inherit the environment of the host process with the three variables of the read,
	// so the log of the fixture is named in the environment of the test process.
	t.Setenv("SETUP_FIXTURE_LOG", log)
	return h
}

// startFiles is the .zshrc of the steps.
func startFiles(steps []startStep) string {
	var text strings.Builder
	for _, step := range steps {
		switch step.op {
		case "output":
			fmt.Fprintf(&text, "echo %s\n", step.text)
		case "error":
			fmt.Fprintf(&text, "echo %s >&2\n", step.text)
		case "background":
			fmt.Fprintf(&text, "sleep 600 &\necho $! > %q\n", step.text)
		case "exit":
			fmt.Fprintf(&text, "exit %s\n", step.text)
		case "pid":
			fmt.Fprintf(&text, "echo $$ > %q\n", step.text)
		case "wait":
			fmt.Fprintf(&text, "read line < %q\n", step.text)
		case "once":
			fmt.Fprintf(&text, "if [ ! -e %[2]q ]; then\n  read line < %[1]q\n  : > %[2]q\nfi\n", step.text, step.operand)
		case "system-path":
			text.WriteString("export PATH=/usr/bin:/bin\n")
		}
	}
	return text.String()
}

// logonBlock is the logon block of the home: the folder of the application and the tools before the folder of the system on the
// PATH, or the folder of the system alone for startSystemPath, CLAUDE_CONFIG_DIR, and the variables that a program needs to start.
func logonBlock(t *testing.T, home, folder, tools, config string, steps []startStep) []string {
	t.Helper()
	root := os.Getenv("SystemRoot")
	if root == "" {
		t.Fatal("%SystemRoot% of the test process is not defined")
	}
	path := strings.Join([]string{folder, tools, filepath.Join(root, "System32")}, string(os.PathListSeparator))
	if slices.ContainsFunc(steps, func(step startStep) bool { return step.op == "system-path" }) {
		path = filepath.Join(root, "System32")
	}
	block := []string{sokSystem(t).HomeVariable() + "=" + home, "APPDATA=" + filepath.Join(home, "AppData", "Roaming"), "PATH=" + path,
		"CLAUDE_CONFIG_DIR=" + config, "SystemRoot=" + root}
	for _, name := range []string{"PATHEXT", "ComSpec"} {
		if value, ok := os.LookupEnv(name); ok {
			block = append(block, name+"="+value)
		}
	}
	return block
}

// environmentLine is the line that sok setup environment prints in the logon block.
func environmentLine(t *testing.T, block []string) string {
	t.Helper()
	variables := map[string]string{}
	for _, variable := range block {
		name, value, _ := strings.Cut(variable, "=")
		variables[name] = value
	}
	home, path, config := variables[sokSystem(t).HomeVariable()], variables["PATH"], variables["CLAUDE_CONFIG_DIR"]
	line, err := json.Marshal(sok.AgentEnvironment{Home: &home, Path: &path, ClaudeConfigDir: &config, Variables: variables})
	if err != nil {
		t.Fatal(err)
	}
	return string(line)
}

// standInControl is the control text of the stand-in sok for the steps (docs/spec/cases/sidecars/fixture.go).
func standInControl(t *testing.T, steps []startStep) string {
	t.Helper()
	var text strings.Builder
	for i, step := range steps {
		switch step.op {
		case "output":
			fmt.Fprintf(&text, "write %s\n", step.text)
		case "error":
			fmt.Fprintf(&text, "stderr %s\n", step.text)
		case "background":
			// The process copies a FIFO that no one writes, so it holds the output open until its group ends.
			hold, err := testplatform.NewFifo(t.TempDir(), "hold")
			if err != nil {
				t.Fatal(err)
			}
			if err := hold.Hold(); err != nil {
				t.Fatal(err)
			}
			t.Cleanup(func() { hold.Close() })
			fmt.Fprintf(&text, "holder %s %s\n", hold.Path(), step.text)
		case "exit":
			fmt.Fprintf(&text, "exit %s\n", step.text)
		case "pid":
			fmt.Fprintf(&text, "record-pid %s\n", step.text)
		case "wait":
			fmt.Fprintf(&text, "wait %s\n", step.text)
		case "once":
			fmt.Fprintf(&text, "if-present %[2]s once%[3]d\nwait %[1]s\ntouch %[2]s\nlabel once%[3]d\n", step.text, step.operand, i)
		}
	}
	return text.String()
}

// registered reports whether the user PATH registration of the sok is in place: the folder of the sok in the user variable Path on
// a system that holds one, else the link ~/.local/bin/sok to the sok.
func (h setupHome) registered(t *testing.T) bool {
	t.Helper()
	if sokSystem(t).UserPathVariable() != nil {
		return slices.ContainsFunc(filepath.SplitList(support.UserPath(t)), func(entry string) bool {
			return strings.EqualFold(entry, filepath.Dir(h.sok))
		})
	}
	resolved, err := filepath.EvalSymlinks(filepath.Join(h.home, ".local", "bin", "sok"))
	return err == nil && resolved == h.sok
}

// commands are the lines of the fixture log: the external commands that ran.
func (h setupHome) commands(t *testing.T) []string {
	t.Helper()
	data, err := os.ReadFile(h.log)
	if errors.Is(err, os.ErrNotExist) {
		return nil
	}
	if err != nil {
		t.Fatal(err)
	}
	return strings.Split(strings.TrimSuffix(string(data), "\n"), "\n")
}

// setups returns the setup operations of the bundle sok of the home with the login shell, and the channel that receives each
// setup-changed.
func (h setupHome) setups(t *testing.T) (*host.Setups, chan struct{}) {
	t.Helper()
	return h.setupsStarting(t, host.SetupStart{})
}

// setupsStarting is setups with the start of the setup.
func (h setupHome) setupsStarting(t *testing.T, start host.SetupStart) (*host.Setups, chan struct{}) {
	t.Helper()
	changed := make(chan struct{}, 8)
	setups, err := host.NewSetups(h.sok, "com.soksak.test", start, h.login, func() { changed <- struct{}{} })
	if err != nil {
		t.Fatal(err)
	}
	return setups, changed
}

// pidOf reads the process id that a start file wrote to the file.
func pidOf(t *testing.T, file string) int {
	t.Helper()
	data, err := os.ReadFile(file)
	if err != nil {
		t.Fatal(err)
	}
	pid, err := strconv.Atoi(strings.TrimSpace(string(data)))
	if err != nil {
		t.Fatal(err)
	}
	return pid
}

// waitExited waits for the exit of the process pid.
func waitExited(t *testing.T, pid int) {
	t.Helper()
	if err := testplatform.WaitProcessExit(pid); err != nil {
		t.Fatal(err)
	}
}

// contract: setup.host.reads-the-login-shell-environment, setup.host.start-brings-the-skill-current, setup.host.start-brings-the-agent-parts-current
func TestSetupReadsTheLoginShellEnvironmentAndBringsTheSkillCurrent(t *testing.T) {
	// The start files print before the line, and a process that they start holds the output open after it.
	background := filepath.Join(t.TempDir(), "background.pid")
	h := newSetupHome(t, startOutput("start-file output"), startError("start-file error"), startBackground(background))
	differing := filepath.Join(h.config, "skills", "soksak", "SKILL.md")
	if err := os.MkdirAll(filepath.Dir(differing), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(differing, []byte("an earlier skill\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	setups, changed := h.setups(t)
	setups.Start()
	setups.Start()
	<-changed
	waitExited(t, pidOf(t, background))
	for _, file := range []string{filepath.Join(h.home, ".claude", "skills", "soksak", "SKILL.md"), differing} {
		data, err := os.ReadFile(file)
		if err != nil || string(data) != sok.SkillText {
			t.Fatalf("the start did not bring %s current: %v", file, err)
		}
	}
	// The start registers the sok of the bundle with the claude command once and runs no sudo.
	if commands, want := h.commands(t), []string{"claude mcp add --scope user soksak -- " + h.sok + " mcp"}; !slices.Equal(commands, want) {
		t.Fatalf("the start ran %q, not %q", commands, want)
	}
	parts, err := setups.State()
	if err != nil {
		t.Fatal(err)
	}
	step := "'" + h.sok + "'"
	var got []string
	for _, part := range parts.Parts {
		got = append(got, strings.Join([]string{part.Part, part.File, part.State, part.Reason, part.Step}, " | "))
	}
	want := []string{
		"skill | " + filepath.Join(h.home, ".claude", "skills", "soksak", "SKILL.md") + " | ok |  | " + step + " skill install",
		"skill | " + differing + " | ok |  | " + step + " skill install",
		"mcp | " + filepath.Join(h.config, ".claude.json") + " | ok |  | " + step + " mcp install",
		"hook | " + filepath.Join(h.home, ".claude", "settings.json") + " | ok |  | " + step + " setup install hook",
		"hook | " + filepath.Join(h.config, "settings.json") + " | ok |  | " + step + " setup install hook",
	}
	// The user PATH registration applies on macOS and preserves the existing command.
	if len(parts.Parts) > 0 && parts.Parts[0].Part == "path" {
		if path := parts.Parts[0]; path.State != "ok" || path.Enabled == nil || !*path.Enabled || path.Step != "" {
			t.Fatalf("the user PATH registration is %+v", path)
		}
		got = got[1:]
	}
	if !slices.Equal(got, want) {
		t.Fatalf("the parts are\n%s\nnot\n%s", strings.Join(got, "\n"), strings.Join(want, "\n"))
	}
}

// contract: setup.host.reconciles-user-path
func TestSetupRegistersUserPathOnStart(t *testing.T) {
	h := newSetupHome(t, startSystemPath())
	setups, changed := h.setups(t)
	setups.Start()
	<-changed
	if !h.registered(t) {
		t.Fatalf("the start did not register %s on the user PATH", h.sok)
	}
	if commands := h.commands(t); len(commands) != 0 {
		t.Fatalf("the start ran %q", commands)
	}
	parts, err := setups.State()
	if err != nil || parts.Parts[0].State != "ok" {
		t.Fatalf("the fresh shell did not resolve the user registration: %+v, %v", parts, err)
	}
	disabled := false
	parts, err = setups.Change(host.SetupChangeRequest{Part: "path", Enabled: &disabled})
	if err != nil || parts.Parts[0].Enabled == nil || *parts.Parts[0].Enabled {
		t.Fatalf("the registration was not disabled: %+v, %v", parts, err)
	}
	restarted, restartedChanged := h.setups(t)
	restarted.Start()
	<-restartedChanged
	parts, err = restarted.State()
	if err != nil || parts.Parts[0].Enabled == nil || *parts.Parts[0].Enabled {
		t.Fatalf("restart changed the disabled preference: %+v, %v", parts, err)
	}
	if h.registered(t) {
		t.Fatal("restart did not leave the owned registration absent")
	}
}

// contract: setup.host.start-brings-the-skill-current
func TestSetupRecordsASkillFileThatCannotBeWritten(t *testing.T) {
	// A process of uid 0 passes the mode, and the start writes on a goroutine of its own, so the test runs in a process that
	// the file permission bits bind.
	if testplatform.RunBoundByFilePermissions(t) {
		return
	}
	log := support.UseEventLog(t)
	h := newSetupHome(t)
	// Both agent folders hold a differing skill file in a folder that cannot be written; each one is recorded.
	var want []string
	for _, agentFolder := range []string{filepath.Join(h.home, ".claude"), h.config} {
		folder := filepath.Join(agentFolder, "skills", "soksak")
		file := filepath.Join(folder, "SKILL.md")
		if err := os.MkdirAll(folder, 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte("an earlier skill\n"), 0o644); err != nil {
			t.Fatal(err)
		}
		if err := os.Chmod(folder, 0o555); err != nil {
			t.Fatal(err)
		}
		t.Cleanup(func() { os.Chmod(folder, 0o755) })
		want = append(want, "error "+file+" permission denied")
	}
	setups, changed := h.setups(t)
	setups.Start()
	<-changed
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	var recorded []string
	for _, event := range readEventLog(t, log.Path()) {
		if event["event"] == "host.setup.skill" {
			fields := event["fields"].(map[string]any)
			recorded = append(recorded, fmt.Sprintf("%s %v %v", event["level"], fields["file"], fields["reason"]))
		}
	}
	if !slices.Equal(recorded, want) {
		t.Fatalf("the start recorded %q, not %q", recorded, want)
	}
	for _, command := range h.commands(t) {
		if strings.HasPrefix(command, "sudo ") {
			t.Fatalf("the start ran %q", command)
		}
	}
}

// contract: setup.host.start-brings-the-agent-parts-current
func TestSetupRecordsAnAgentPartThatTheStartCannotInstall(t *testing.T) {
	log := support.UseEventLog(t)
	h := newSetupHome(t)
	t.Setenv("SETUP_FIXTURE_FAIL", "add")
	setups, changed := h.setups(t)
	setups.Start()
	<-changed
	if err := log.Flush(); err != nil {
		t.Fatal(err)
	}
	var recorded []string
	for _, event := range readEventLog(t, log.Path()) {
		if event["event"] == "host.setup.install" {
			recorded = append(recorded, fmt.Sprintf("%s %v", event["level"], event["fields"].(map[string]any)["reason"]))
		}
	}
	if len(recorded) != 1 || !strings.HasPrefix(recorded[0], "error setup parts are not current: mcp "+filepath.Join(h.config, ".claude.json")) {
		t.Fatalf("the start recorded %q, not one error that names the mcp part", recorded)
	}
	// The hooks do not depend on the registration, so the start installs them although the registration failed.
	parts, err := setups.State()
	if err != nil {
		t.Fatal(err)
	}
	for _, part := range parts.Parts {
		if part.Part == "hook" && part.State != "ok" {
			t.Fatalf("the start left the hook part %+v", part)
		}
	}
}

// contract: setup.host.reads-the-login-shell-environment
func TestSetupFailsWhenTheLoginShellGivesNoEnvironment(t *testing.T) {
	t.Run("a shell that ends before the line", func(t *testing.T) {
		h := newSetupHome(t, startOutput("start-file output"), startError("boom"), startError("second"), startExit(3))
		setups, changed := h.setups(t)
		setups.Start()
		<-changed
		want := "login shell " + h.shell + ": exit status 3: boom"
		if _, err := setups.State(); err == nil || err.Error() != want {
			t.Fatalf("setupState answered %v, not %s", err, want)
		}
		if _, err := setups.Install(host.SetupInstallRequest{Parts: []any{"skill"}}); err == nil || err.Error() != want {
			t.Fatalf("setupInstall answered %v, not %s", err, want)
		}
	})
	t.Run("a shell that waits", func(t *testing.T) {
		gate := newGate(t)
		shell := filepath.Join(t.TempDir(), "shell.pid")
		h := newSetupHome(t, startOutput("start-file output"), startProcessID(shell), startWait(gate.Path()))
		setups, changed := h.setups(t)
		setups.Start()
		<-changed
		want := "login shell " + h.shell + ": no environment within 10 s"
		if _, err := setups.State(); err == nil || err.Error() != want {
			t.Fatalf("setupState answered %v, not %s", err, want)
		}
		waitExited(t, pidOf(t, shell))
	})
}

// contract: setup.host.state-and-install
func TestSetupInstallsTheSkillAndTheRegistrationOneAtATime(t *testing.T) {
	gate := newGate(t)
	// The start waits at the gate, so the first install holds the setup operation while it waits for the environment.
	h := newSetupHome(t, startWaitOnce(gate.Path(), filepath.Join(t.TempDir(), "setup-read")))
	setups, changed := h.setups(t)
	setups.Start()
	type answer struct {
		parts sok.SetupParts
		err   error
	}
	answers := make(chan answer, 2)
	for range 2 {
		go func() {
			parts, err := setups.Install(host.SetupInstallRequest{Parts: []any{"skill", "mcp"}})
			answers <- answer{parts, err}
		}()
	}
	refused := <-answers
	if refused.err == nil || refused.err.Error() != "another setup operation is running" {
		t.Fatalf("the second install answered %v", refused.err)
	}
	if err := gate.Write("open\n"); err != nil {
		t.Fatal(err)
	}
	installed := <-answers
	if installed.err != nil {
		t.Fatal(installed.err)
	}
	var states []string
	for _, part := range installed.parts.Parts {
		if part.Part != "path" {
			states = append(states, fmt.Sprintf("%s %s %v", part.Part, part.State, *part.Changed))
		}
	}
	// The install lists every part as the check reads it afterwards. The start, which ends before the install takes the environment,
	// wrote the skill files, the registration and the hooks, so the install changes nothing.
	if want := []string{"skill ok false", "skill ok false", "mcp ok false", "hook ok false", "hook ok false"}; !slices.Equal(states, want) {
		t.Fatalf("the install answered %q, not %q", states, want)
	}
	if commands, want := h.commands(t), []string{"claude mcp add --scope user soksak -- " + h.sok + " mcp"}; !slices.Equal(commands, want) {
		t.Fatalf("the start and the install ran %q, not %q", commands, want)
	}
	// One setup-changed after the skill write at start and one after the install.
	<-changed
	<-changed
	state, err := setups.State()
	if err != nil {
		t.Fatal(err)
	}
	var mcpState string
	for _, part := range state.Parts {
		if part.Part == "mcp" {
			mcpState = part.State
		}
	}
	if mcpState != "ok" {
		t.Fatalf("setupState after the install reports mcp as %q", mcpState)
	}

	// The user PATH registration changes through setupChange, and no part needs administrator rights, so path is no install kind.
	if _, err := setups.Install(host.SetupInstallRequest{Parts: []any{"path", "skill"}}); err == nil || err.Error() != "unknown setup part: path" {
		t.Fatalf("an install of path answered %v", err)
	}
	for _, parts := range []any{nil, []any{}, []any{"skill", "skill"}, "skill", []any{1}} {
		if _, err := setups.Install(host.SetupInstallRequest{Parts: parts}); err == nil || err.Error() != "parts must be a non-empty list of setup parts without repetition" {
			t.Errorf("parts %v answered %v", parts, err)
		}
	}
	if _, err := setups.Install(host.SetupInstallRequest{Parts: []any{"other"}}); err == nil || err.Error() != "unknown setup part: other" {
		t.Errorf("an unknown part answered %v", err)
	}
	select {
	case <-changed:
		t.Fatal("a refused install sent setup-changed")
	default:
	}
}

// contract: setup.host.reads-the-login-shell-environment-without-the-launcher
func TestTheSidecarEnvironmentIsTheLoginShellEnvironmentWithoutTheVariablesOfTheLauncher(t *testing.T) {
	h := newSetupHome(t)
	// The variable stands for a variable of the process that started the application, such as a session variable of an agent.
	t.Setenv("SOKSAK_FIXTURE_LEAK", "launcher")
	setups, changed := h.setups(t)
	setups.Start()
	<-changed
	environment, err := setups.SidecarEnvironment()
	if err != nil {
		t.Fatal(err)
	}
	if value, present := environment["SOKSAK_FIXTURE_LEAK"]; present {
		t.Fatalf("a variable of the launcher reached the login shell: %q in %v", value, environment)
	}
	if variable := sokSystem(t).HomeVariable(); environment[variable] != h.home {
		t.Fatalf("%s of the environment: %v", variable, environment)
	}
	// The start files of the system, such as one that loads Nix, can add folders before and after the folders of the home, so the
	// test judges that the PATH holds the two folders that the .zprofile of the home adds next to each other, in their order.
	added := []string{filepath.Dir(h.sok), filepath.Join(h.home, "tools")}
	folders := filepath.SplitList(environment["PATH"])
	present := false
	for i := 0; i+1 < len(folders); i++ {
		present = present || slices.Equal(folders[i:i+2], added)
	}
	if !present {
		t.Fatalf("the PATH of the start files lacks %q: %v", added, environment)
	}
	for _, name := range []string{"PWD", "SHLVL", "_"} {
		if _, present := environment[name]; present {
			t.Fatalf("%s of the shell process: %v", name, environment)
		}
	}
}

// The start of a debug build, of a run with a given configuration directory and of a translocated executable changes no setup file
// of the person, and the setup operations still read the environment (docs/spec/cli.md#agents-in-the-application).
// contract: setup.host.start-changes-no-file-of-another-run
func TestSetupStartOfARunBesideThePersonChangesNoFile(t *testing.T) {
	for _, c := range []struct {
		identifier, config, executable string
		want                           host.SetupStart
	}{
		{"app.soksak.example", "", "/Applications/soksak.app/Contents/MacOS/sok-example", host.SetupStart{}},
		{"app.soksak.example.dev", "", "/work/target/debug/sok-example.app/Contents/MacOS/sok-example", host.SetupStart{Kept: "the debug build app.soksak.example.dev"}},
		{"app.soksak.example", "/tmp/check", "/Applications/soksak.app/Contents/MacOS/sok-example", host.SetupStart{Kept: "the configuration directory /tmp/check"}},
		{"app.soksak.example", "", "/private/var/folders/x/T/AppTranslocation/ID/d/soksak.app/Contents/MacOS/sok-example",
			host.SetupStart{Translocated: filepath.FromSlash("/private/var/folders/x/T/AppTranslocation/ID/d/soksak.app/Contents/MacOS")}},
	} {
		if got := host.SetupStartOf(c.identifier, c.config, c.executable); got != c.want {
			t.Errorf("the start of %s %q %s is %+v, not %+v", c.identifier, c.config, c.executable, got, c.want)
		}
	}
	for _, c := range []struct {
		start        host.SetupStart
		event, level string
		field        string
	}{
		{host.SetupStart{Kept: "the debug build app.soksak.example.dev"}, "host.setup.kept", "info", "the debug build app.soksak.example.dev"},
		{host.SetupStart{Translocated: "/private/var/folders/x/T/AppTranslocation/ID/d"}, "host.setup.translocated", "error", "/private/var/folders/x/T/AppTranslocation/ID/d"},
	} {
		t.Run(c.event, func(t *testing.T) {
			log := support.UseEventLog(t)
			h := newSetupHome(t)
			setups, changed := h.setupsStarting(t, c.start)
			setups.Start()
			<-changed
			if commands := h.commands(t); len(commands) != 0 {
				t.Fatalf("the start ran %q", commands)
			}
			if _, err := os.Stat(filepath.Join(h.config, "skills", "soksak", "SKILL.md")); !errors.Is(err, os.ErrNotExist) {
				t.Fatalf("the start wrote the skill: %v", err)
			}
			if _, err := os.Stat(filepath.Join(h.config, "settings.json")); !errors.Is(err, os.ErrNotExist) {
				t.Fatalf("the start wrote the hooks: %v", err)
			}
			if h.registered(t) {
				t.Fatal("the start registered the sok on the user PATH")
			}
			parts, err := setups.State()
			if err != nil {
				t.Fatalf("the setup state after the start: %v", err)
			}
			if path := parts.Parts[0]; path.Part != "path" || path.File != h.sok || path.State != "ok" {
				t.Fatalf("the user PATH part after the start is %+v", path)
			}
			if err := log.Flush(); err != nil {
				t.Fatal(err)
			}
			var recorded []string
			for _, event := range readEventLog(t, log.Path()) {
				if event["event"] == c.event {
					for _, value := range event["fields"].(map[string]any) {
						recorded = append(recorded, fmt.Sprintf("%s %v", event["level"], value))
					}
				}
			}
			if want := c.level + " " + c.field; len(recorded) != 1 || recorded[0] != want {
				t.Fatalf("the start recorded %q, not %q", recorded, want)
			}
		})
	}
}
