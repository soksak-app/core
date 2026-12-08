package host

// The run of a declared program of a plugin page (docs/spec/native-surfaces.md#program-runs): the host starts the program
// without a shell, reads its output with a bound, and ends it with its group when the run ends before the exit.

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"sync"
	"syscall"
	"time"
	"unicode"
	"unicode/utf8"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// programOutputMaxBytes is the number of bytes that a run keeps of each output stream; the bytes beyond it are read and discarded.
const programOutputMaxBytes = 1 << 20

// ProgramEnd is the cause of a run that ends before its program exits. Its text is the result of the run.
type ProgramEnd string

const (
	ProgramCancelled     ProgramEnd = "cancelled"
	ProgramProcessEnded  ProgramEnd = "process-ended"
	ProgramSurfaceClosed ProgramEnd = "surface-closed"
	ProgramWindowClosed  ProgramEnd = "window-closed"
)

// Error makes a ProgramEnd usable as the cause of a context.
func (e ProgramEnd) Error() string {
	return string(e)
}

// ProgramRun is one run: the declared program with its arguments, the project folder and the complete environment.
type ProgramRun struct {
	// Name is the declared name of the program, which the messages of the run name.
	Name string
	// Program is the declared text: a bare name found through the PATH of Environment, or a path.
	Program string
	Args    []string
	// Directory is the working directory, the project folder of the surface.
	Directory string
	// PluginFolder is the installed version folder of the plugin, which a Program of the form plugin:<path> resolves in.
	PluginFolder string
	// Environment is the complete environment of the program as KEY=VALUE entries.
	Environment []string
	// OnStart, when set, receives the process identifier after the program started.
	OnStart func(pid int)
}

// ProgramOutcome is the result of a run that started its program. Result is `exited` or the ProgramEnd that ended the run.
type ProgramOutcome struct {
	Result string
	// Code is the exit status, or nil when a signal ended the program; Signal names that signal.
	Code   *int
	Signal string
	// Stdout and Stderr hold the kept bytes; StdoutBytes and StderrBytes count every byte the program wrote.
	Stdout          string
	Stderr          string
	StdoutBytes     int64
	StderrBytes     int64
	StdoutTruncated bool
	StderrTruncated bool
	Duration        time.Duration
}

// boundedCapture keeps the first limit bytes that it is written and discards the rest, counting every byte. It reports no error,
// so the copy of the output never stops the program; a discarded byte is reported through truncated.
type boundedCapture struct {
	limit int
	kept  []byte
	total int64
}

func (b *boundedCapture) Write(p []byte) (int, error) {
	b.total += int64(len(p))
	if room := b.limit - len(b.kept); room > 0 {
		b.kept = append(b.kept, p[:min(room, len(p))]...)
	}
	return len(p), nil
}

func (b *boundedCapture) truncated() bool {
	return b.total > int64(len(b.kept))
}

// trimIncompleteTail removes the bytes of a UTF-8 character that the bound cut, so the kept text ends at a whole character.
func trimIncompleteTail(kept []byte) []byte {
	for i := len(kept) - 1; i >= 0 && i >= len(kept)-utf8.UTFMax; i-- {
		if utf8.RuneStart(kept[i]) {
			if !utf8.FullRune(kept[i:]) {
				return kept[:i]
			}
			return kept
		}
	}
	return kept
}

// resolveProgram finds the program of a run as a terminal session finds its program (docs/spec/agent-roles.md#start-parameters):
// a path with a separator, "/" or a separator of the system, resolves from the directory and an absolute path as it is, and a
// bare name resolves through the PATH of the environment, under each file name of the program that the platform gives in a folder
// (ProgramFileNames). os/exec finds a bare name through the PATH of the host process, which may differ from the environment of the
// run, and passes over every error of a candidate, so this searches the PATH of the environment for a regular file with an execute
// bit and follows execvp for the errors of a candidate (docs/spec/native-surfaces.md#program-runs): ENOENT and ENOTDIR pass to the
// next candidate, EACCES and a candidate that is not a regular file with an execute bit pass and the first of them fails the lookup
// when no candidate is a program, and every other error, an error of the platform included, fails the lookup at once. Whether a
// candidate is a program is the answer of the platform (ExecutableFile), which on Windows also judges the program extensions.
func resolveProgram(program, directory, pluginFolder string, environment []string) (string, error) {
	system, err := platform.Current()
	if err != nil {
		return "", fmt.Errorf("program %s: %w", program, err)
	}
	if path, ok := strings.CutPrefix(program, sok.ProgramPluginPrefix); ok {
		return resolvePluginProgram(system, program, path, pluginFolder)
	}
	if strings.ContainsFunc(program, func(r rune) bool { return r < 0x80 && os.IsPathSeparator(uint8(r)) }) {
		path := program
		if !filepath.IsAbs(path) {
			path = filepath.Join(directory, path)
		}
		if _, err := os.Stat(path); err != nil {
			if missingFile(err) {
				return "", fmt.Errorf("program not found: %s", program)
			}
			return "", fmt.Errorf("program %s: %s: %w", program, path, statCause(err))
		}
		return path, nil
	}
	pathValue := ""
	// The PATH is the entry that the name rule of the platform names PATH, in any letter case on Windows.
	for _, entry := range environment {
		if name, value, _ := strings.Cut(entry, "="); system.PathVariable(name) { // silent: an entry has the form name=value.
			pathValue = value
		}
	}
	names, err := system.ProgramFileNames(program)
	if err != nil {
		return "", fmt.Errorf("program %s: %w", program, err)
	}
	// The first candidate that execve would refuse with EACCES, which fails the lookup when no later candidate is a program.
	denied := ""
	for _, folder := range filepath.SplitList(pathValue) {
		if folder == "" {
			folder = "."
		}
		for _, name := range names {
			candidate := filepath.Join(folder, name)
			info, err := os.Stat(candidate)
			if err == nil {
				executable, fileErr := system.ExecutableFile(candidate, info)
				if fileErr != nil {
					return "", fmt.Errorf("program %s: %s: %w", program, candidate, fileErr)
				}
				if executable {
					return candidate, nil
				}
			}
			switch {
			case err != nil && missingFile(err):
				continue
			case err != nil && !errors.Is(err, fs.ErrPermission):
				return "", fmt.Errorf("program %s: %s: %w", program, candidate, statCause(err))
			}
			if denied == "" {
				denied = candidate
			}
		}
	}
	if denied != "" {
		return "", fmt.Errorf("program %s: permission denied: %s", program, denied)
	}
	return "", fmt.Errorf("program not found: %s", program)
}

// missingFile reports whether an error of the file status of a candidate names a file that does not exist: ENOENT, or ENOTDIR of a
// component of the path that is not a folder.
func missingFile(err error) bool {
	return errors.Is(err, fs.ErrNotExist) || errors.Is(err, syscall.ENOTDIR)
}

// statCause answers the error of the system that a failed file status carries, without the operation and the path that the
// message of the lookup names itself.
func statCause(err error) error {
	var pathError *fs.PathError
	if errors.As(err, &pathError) {
		return pathError.Err
	}
	return err
}

// resolvePluginProgram finds the file of a program of the form plugin:<path> in the installed version folder of its plugin, which
// the same folder resolution as the view folder gives (docs/spec/native-surfaces.md#program-runs). The declaration reader accepts
// only a path without empty, `.` or `..` segments, so the file stays inside the folder. The file must be a regular file with an
// execute bit; a file that does not exist is not found, and any other error of the lookup is returned.
func resolvePluginProgram(system platform.Platform, program, path, folder string) (string, error) {
	if folder == "" {
		return "", fmt.Errorf("program %s: the plugin folder is not known", program)
	}
	file := filepath.Join(folder, filepath.FromSlash(path))
	info, err := os.Stat(file)
	switch {
	case errors.Is(err, os.ErrNotExist):
		return "", fmt.Errorf("program not found: %s", program)
	case err != nil:
		return "", fmt.Errorf("program %s: %w", program, err)
	}
	executable, err := system.ExecutableFile(file, info)
	switch {
	case err != nil:
		return "", fmt.Errorf("program %s: %w", program, err)
	case !executable:
		return "", fmt.Errorf("program %s is not a regular executable file", program)
	}
	return file, nil
}

// RunProgram starts the program of run and waits for it to exit or for its context to end. A context that ends first ends the
// program group with the force-kill signal and answers the cause of the context as the result, without waiting for the program
// (docs/spec/native-surfaces.md#program-runs). It refuses a program that does not resolve or does not start, and a stream that the
// run kept and that is not UTF-8, with an error that names the program or the stream.
func RunProgram(ctx context.Context, run ProgramRun) (ProgramOutcome, error) {
	path, err := resolveProgram(run.Program, run.Directory, run.PluginFolder, run.Environment)
	if err != nil {
		return ProgramOutcome{}, err
	}
	system, err := platform.Current()
	if err != nil {
		return ProgramOutcome{}, fmt.Errorf("program %s: %w", run.Program, err)
	}
	stdout := &boundedCapture{limit: programOutputMaxBytes}
	stderr := &boundedCapture{limit: programOutputMaxBytes}
	// The run reads each output from a pipe, because the start of a process group takes files as its standard streams.
	stdoutRead, stdoutWrite, err := os.Pipe()
	if err != nil {
		return ProgramOutcome{}, fmt.Errorf("program %s: start failed: %w", run.Program, err)
	}
	stderrRead, stderrWrite, err := os.Pipe()
	if err != nil {
		stdoutRead.Close()
		stdoutWrite.Close()
		return ProgramOutcome{}, fmt.Errorf("program %s: start failed: %w", run.Program, err)
	}
	command := &exec.Cmd{
		Path:   path,
		Args:   append([]string{run.Program}, run.Args...),
		Dir:    run.Directory,
		Env:    run.Environment,
		Stdout: stdoutWrite,
		Stderr: stderrWrite,
	}
	started := time.Now()
	startErr := system.StartProcessGroup(command)
	// The program holds the write ends now; the run keeps none.
	stdoutWrite.Close()
	stderrWrite.Close()
	if startErr != nil {
		stdoutRead.Close()
		stderrRead.Close()
		return ProgramOutcome{}, fmt.Errorf("program %s: start failed: %w", run.Program, startErr)
	}
	// The reads end at the end of each output, as the wait of a command with outputs that are not files ends after them.
	var reads sync.WaitGroup
	readErrs := make([]error, 2)
	for i, output := range []struct {
		read    *os.File
		capture *boundedCapture
	}{{stdoutRead, stdout}, {stderrRead, stderr}} {
		reads.Add(1)
		routine.Go("program-output", func() {
			defer reads.Done()
			_, readErr := io.Copy(output.capture, output.read)
			readErrs[i] = errors.Join(readErr, output.read.Close())
		})
	}
	if run.OnStart != nil {
		run.OnStart(command.Process.Pid)
	}
	waited := make(chan error, 1)
	routine.Go("program-wait", func() {
		err := command.Wait()
		reads.Wait()
		// A failed read of an output is a failure of the wait, as the wait of a command that copies its outputs reports it.
		if readErr := errors.Join(readErrs...); readErr != nil {
			err = errors.Join(err, readErr)
		}
		waited <- err
	})
	outcome := ProgramOutcome{}
	select {
	case waitErr := <-waited:
		// An exit with a status is the normal end of the program; any other error of the wait is a failure of the run.
		var exit *exec.ExitError
		if waitErr != nil && !errors.As(waitErr, &exit) {
			return outcome, fmt.Errorf("program %s: wait failed: %w", run.Program, waitErr)
		}
		outcome.Result = "exited"
	case <-ctx.Done():
		outcome.Result = string(endCause(ctx))
		killErr := system.EndProcessGroup(command.Process.Pid)
		// The wait of a killed program reports the signal of the kill, which is the expected end of the run.
		<-waited
		if killErr != nil {
			return outcome, fmt.Errorf("program %s: end failed: %w", run.Program, killErr)
		}
	}
	outcome.Duration = time.Since(started)
	outcome.StdoutBytes = stdout.total
	outcome.StderrBytes = stderr.total
	outcome.StdoutTruncated = stdout.truncated()
	outcome.StderrTruncated = stderr.truncated()
	if outcome.Result != "exited" {
		outcome.Signal = signalName(syscall.SIGKILL)
		return outcome, nil
	}
	state := command.ProcessState
	if status, ok := state.Sys().(syscall.WaitStatus); ok && status.Signaled() {
		outcome.Signal = signalName(status.Signal())
	} else {
		code := state.ExitCode()
		outcome.Code = &code
	}
	stdoutKept := stdout.kept
	if outcome.StdoutTruncated {
		stdoutKept = trimIncompleteTail(stdoutKept)
	}
	stderrKept := stderr.kept
	if outcome.StderrTruncated {
		stderrKept = trimIncompleteTail(stderrKept)
	}
	outcome.Stdout = string(stdoutKept)
	outcome.Stderr = string(stderrKept)
	if !utf8.Valid(stdoutKept) {
		return outcome, fmt.Errorf("program %s: stdout is not UTF-8", run.Name)
	}
	if !utf8.Valid(stderrKept) {
		return outcome, fmt.Errorf("program %s: stderr is not UTF-8", run.Name)
	}
	return outcome, nil
}

// endCause is the ProgramEnd that caused the context to end; a context that ended for another cause is a cancellation.
func endCause(ctx context.Context) ProgramEnd {
	if end, ok := context.Cause(ctx).(ProgramEnd); ok {
		return end
	}
	return ProgramCancelled
}

// programRunsPerSurface is the number of runs that a surface holds open at once.
const programRunsPerSurface = 4

// ProgramRunRequest is the argument of programRun: the view surface, the identifier of the view call, the declared name and the
// argument texts.
type ProgramRunRequest struct {
	Surface string   `json:"surface"`
	ID      uint64   `json:"id"`
	Name    string   `json:"name"`
	Args    []string `json:"args"`
}

// ProgramCancelRequest is the argument of programCancel: the surface and the identifier of the view call whose run ends.
type ProgramCancelRequest struct {
	Surface string `json:"surface"`
	ID      uint64 `json:"id"`
}

// ProgramTruncated tells, for each stream, whether the run discarded bytes beyond the bound.
type ProgramTruncated struct {
	Stdout bool `json:"stdout"`
	Stderr bool `json:"stderr"`
}

// ProgramRunReply is the answer of programRun to the view call of a program that exited.
type ProgramRunReply struct {
	Code      *int             `json:"code"`
	Stdout    string           `json:"stdout"`
	Stderr    string           `json:"stderr"`
	Truncated ProgramTruncated `json:"truncated"`
}

// programSlot is one slot of the args of a declared program: a literal text or a pattern that the whole argument matches.
type programSlot struct {
	text      string
	pattern   string
	isPattern bool
}

// programRunSpec is a checked run: the declared program, its working directory and the argument texts that its slots accept.
type programRunSpec struct {
	Program   string
	Directory string
	Args      []string
}

// programDeclaration is one declared program of a plugin: the program text and the slots of its arguments.
type programDeclaration struct {
	Program string
	Slots   []programSlot
}

// isJSONText reports whether raw is a JSON string, so that a null or a number is not read as a text.
func isJSONText(raw json.RawMessage) bool {
	trimmed := bytes.TrimSpace(raw)
	return len(trimmed) > 0 && trimmed[0] == '"'
}

// parseProgramDeclarations reads the programs declaration of a view start: each member names a program and its value has the members
// program and args. It checks every member at the boundary and refuses an invalid one with the text of the Rust host for the same input
// (docs/spec/host-contract.md, program.run.declaration-is-checked-at-the-boundary).
func parseProgramDeclarations(raw json.RawMessage) (map[string]programDeclaration, error) {
	var object map[string]json.RawMessage
	if err := json.Unmarshal(raw, &object); err != nil || object == nil {
		return nil, fmt.Errorf("programs is not an object")
	}
	names := make([]string, 0, len(object))
	for name := range object {
		names = append(names, name)
	}
	slices.Sort(names)
	declarations := make(map[string]programDeclaration, len(object))
	for _, name := range names {
		if !sok.ProgramNameValid(name) {
			return nil, fmt.Errorf("programs.%s name is not of the form [a-z][a-z0-9-]*", name)
		}
		var fields map[string]json.RawMessage
		if err := json.Unmarshal(object[name], &fields); err != nil || fields == nil {
			return nil, fmt.Errorf("programs.%s is not an object", name)
		}
		members := make([]string, 0, len(fields))
		for member := range fields {
			members = append(members, member)
		}
		slices.Sort(members)
		for _, member := range members {
			if member != "program" && member != "args" {
				return nil, fmt.Errorf("programs.%s has an unknown member %s", name, member)
			}
		}
		var program string
		if !isJSONText(fields["program"]) || json.Unmarshal(fields["program"], &program) != nil ||
			program == "" || len(program) > sok.ProgramTextMaxBytes || strings.ContainsFunc(program, unicode.IsControl) {
			return nil, fmt.Errorf("programs.%s program is not a text of 1 to 255 bytes without a control character", name)
		}
		if strings.HasPrefix(program, sok.ProgramPluginPrefix) && !sok.ProgramPluginPathValid(strings.TrimPrefix(program, sok.ProgramPluginPrefix)) {
			return nil, fmt.Errorf("programs.%s program plugin path must be a relative path of / separated segments that are not empty, . or .., without a backslash", name)
		}
		var slots []programSlot
		if raw, present := fields["args"]; present {
			var items []json.RawMessage
			if err := json.Unmarshal(raw, &items); err != nil || items == nil {
				return nil, fmt.Errorf("programs.%s args is not an array", name)
			}
			if len(items) > sok.ProgramSlotsMax {
				return nil, fmt.Errorf("programs.%s args has more than %d slots", name, sok.ProgramSlotsMax)
			}
			for index, item := range items {
				slot, err := parseDeclaredSlot(name, index, item)
				if err != nil {
					return nil, err
				}
				slots = append(slots, slot)
			}
		}
		declarations[name] = programDeclaration{Program: program, Slots: slots}
	}
	return declarations, nil
}

// parseDeclaredSlot reads argument slot index of the program name: a text, or an object whose single member pattern is a regular
// expression of at most ProgramPatternMaxBytes bytes that compiles.
func parseDeclaredSlot(name string, index int, raw json.RawMessage) (programSlot, error) {
	if isJSONText(raw) {
		var text string
		if err := json.Unmarshal(raw, &text); err != nil {
			return programSlot{}, fmt.Errorf("programs.%s args.%d is neither a text nor an object with the single member pattern", name, index)
		}
		return programSlot{text: text}, nil
	}
	var object map[string]json.RawMessage
	var pattern string
	if err := json.Unmarshal(raw, &object); err != nil || len(object) != 1 || !isJSONText(object["pattern"]) ||
		json.Unmarshal(object["pattern"], &pattern) != nil {
		return programSlot{}, fmt.Errorf("programs.%s args.%d is neither a text nor an object with the single member pattern", name, index)
	}
	if len(pattern) > sok.ProgramPatternMaxBytes {
		return programSlot{}, fmt.Errorf("programs.%s pattern is longer than %d bytes", name, sok.ProgramPatternMaxBytes)
	}
	if _, err := regexp.Compile(pattern); err != nil {
		return programSlot{}, fmt.Errorf("programs.%s pattern does not compile: %w", name, err)
	}
	return programSlot{pattern: pattern, isPattern: true}, nil
}

// programMatches reports whether arg is accepted by slot. A pattern is compiled as sok.ProgramPatternSource: it must match the whole
// argument, and a pattern that does not compile is an error.
func programMatches(slot programSlot, arg string) (bool, error) {
	if !slot.isPattern {
		return arg == slot.text, nil
	}
	expression, err := regexp.Compile(sok.ProgramPatternSource(slot.pattern))
	if err != nil {
		return false, err
	}
	return expression.MatchString(arg), nil
}

// checkProgramRun checks a run request against the declared programs of the surface, which the sync request carries, and the project
// of the surface.
// It refuses in the order of the Rust host: a window without a project, a name that the declaration lacks, an argument count that
// differs from the slots, an argument that its slot does not accept, and a pattern that does not compile. Each refusal is the text of
// docs/spec/native-surfaces.md#program-runs.
func checkProgramRun(declared map[string]programDeclaration, plugin, name string, args []string, project *SurfaceProject) (programRunSpec, error) {
	if project == nil {
		return programRunSpec{}, fmt.Errorf("program run: the window shows no project")
	}
	return checkDeclaredRun(declared, plugin, name, args, project.Root)
}

// checkDeclaredRun checks a run against the declarations of its plugin and returns it with the working directory directory.
func checkDeclaredRun(declared map[string]programDeclaration, plugin, name string, args []string, directory string) (programRunSpec, error) {
	decl, ok := declared[name]
	if !ok {
		return programRunSpec{}, fmt.Errorf("program %s is not declared by %s", name, plugin)
	}
	if len(decl.Slots) != len(args) {
		return programRunSpec{}, fmt.Errorf("program %s takes %d arguments, %d given", name, len(decl.Slots), len(args))
	}
	for index, slot := range decl.Slots {
		if !slot.isPattern {
			if args[index] != slot.text {
				return programRunSpec{}, fmt.Errorf("program %s argument %d %s does not equal its text", name, index+1, args[index])
			}
			continue
		}
		matched, err := programMatches(slot, args[index])
		if err != nil {
			return programRunSpec{}, fmt.Errorf("program %s pattern does not compile: %w", name, err)
		}
		if !matched {
			return programRunSpec{}, fmt.Errorf("program %s argument %d %s does not match its pattern", name, index+1, args[index])
		}
	}
	if args == nil {
		args = []string{}
	}
	return programRunSpec{Program: decl.Program, Directory: directory, Args: args}, nil
}

// programRunKey names one open run: the surface and the identifier of its view call, or for an account run the plugin and its
// run (docs/spec/native-surfaces.md#account-runs).
type programRunKey struct {
	surface string
	id      uint64
	account bool
}

// programRuns holds the open runs of a window, with the cancel of each. Its zero value is ready to use.
type programRuns struct {
	mu   sync.Mutex
	open map[programRunKey]context.CancelCauseFunc
}

// begin records a run as open. It refuses a run whose identifier is open already, and the run that would exceed the limit of
// programRunsPerSurface open runs of its surface.
func (r *programRuns) begin(surface string, id uint64, cancel context.CancelCauseFunc) error {
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.open == nil {
		r.open = map[programRunKey]context.CancelCauseFunc{}
	}
	key := programRunKey{surface: surface, id: id}
	if r.count(key) >= programRunsPerSurface {
		return fmt.Errorf("program run: %d runs are open on surface %s", programRunsPerSurface, surface)
	}
	if _, ok := r.open[key]; ok {
		return fmt.Errorf("program run: call %d is already open on surface %s", id, surface)
	}
	r.open[key] = cancel
	return nil
}

// beginAccount records an account run of plugin as open. It refuses a run whose identifier is open already, and the run that would
// exceed programRunsPerSurface open account runs of the plugin; the runs of surfaces are not counted.
func (r *programRuns) beginAccount(plugin string, run uint64, cancel context.CancelCauseFunc) error {
	r.mu.Lock()
	defer r.mu.Unlock()
	if r.open == nil {
		r.open = map[programRunKey]context.CancelCauseFunc{}
	}
	key := programRunKey{surface: plugin, id: run, account: true}
	if r.count(key) >= programRunsPerSurface {
		return fmt.Errorf("program run: %d runs are open on plugin %s", programRunsPerSurface, plugin)
	}
	if _, ok := r.open[key]; ok {
		return fmt.Errorf("program run: run %d is already open on plugin %s", run, plugin)
	}
	r.open[key] = cancel
	return nil
}

// count returns the number of open runs of the owner of key. The caller holds the lock.
func (r *programRuns) count(key programRunKey) int {
	count := 0
	for other := range r.open {
		if other.surface == key.surface && other.account == key.account {
			count++
		}
	}
	return count
}

// finish removes a run that ended.
func (r *programRuns) finish(key programRunKey) {
	r.mu.Lock()
	defer r.mu.Unlock()
	delete(r.open, key)
}

// cancel ends the open run of a view call with ProgramCancelled. A run that is not open is left alone.
func (r *programRuns) cancel(surface string, id uint64) {
	r.cancelKey(programRunKey{surface: surface, id: id})
}

// cancelAccount ends the open account run of plugin with ProgramCancelled. A run that is not open is left alone.
func (r *programRuns) cancelAccount(plugin string, run uint64) {
	r.cancelKey(programRunKey{surface: plugin, id: run, account: true})
}

func (r *programRuns) cancelKey(key programRunKey) {
	r.mu.Lock()
	cancel := r.open[key]
	r.mu.Unlock()
	if cancel != nil {
		cancel(ProgramCancelled)
	}
}

// end ends every open run of surface with cause.
func (r *programRuns) end(surface string, cause ProgramEnd) {
	r.mu.Lock()
	var cancels []context.CancelCauseFunc
	for key, cancel := range r.open {
		if key.surface == surface && !key.account {
			cancels = append(cancels, cancel)
		}
	}
	r.mu.Unlock()
	for _, cancel := range cancels {
		cancel(cause)
	}
}

// endAll ends every open run of the window with cause.
func (r *programRuns) endAll(cause ProgramEnd) {
	r.mu.Lock()
	var cancels []context.CancelCauseFunc
	for _, cancel := range r.open {
		cancels = append(cancels, cancel)
	}
	r.mu.Unlock()
	for _, cancel := range cancels {
		cancel(cause)
	}
}

// programView is what a run needs of its view: the plugin, the declarations of its start values and the project of the window.
type programView struct {
	plugin   string
	programs map[string]programDeclaration
	project  *SurfaceProject
}

// programView reads the view of surface from the lifecycle record. It runs on the main thread, which owns the record.
func (s *Surfaces) programView(surface string) (programView, error) {
	spec := s.viewRecords().specs[surface]
	if spec == nil {
		return programView{}, fmt.Errorf("program run: surface %s has no view", surface)
	}
	s.mu.Lock()
	programs := s.surfacePrograms[surface]
	s.mu.Unlock()
	return programView{plugin: spec.plugin, programs: programs, project: spec.start.Project}, nil
}

// refuseProgramRun writes the refusal of a run as host.program.refused and returns the refusal as the answer of the call.
func refuseProgramRun(surface string, view programView, name string, err error) error {
	EmitHost(LevelError, "host.program.refused", map[string]any{"plugin": view.plugin, "surface": surface, "name": name, "reason": err.Error()})
	return err
}

// ProgramRun runs the declared program of a view call (docs/spec/native-surfaces.md#program-runs). It answers the exit of the program.
// A run that the view process, the surface, the window or a cancel ends answers the ProgramEnd of its end, which the main page
// does not send as a reply, because the view call has already ended.
func (h *Host) ProgramRun(ctx context.Context, reqJSON json.RawMessage) (ProgramRunReply, error) {
	req, err := argument[ProgramRunRequest]("request", reqJSON)
	if err != nil {
		return ProgramRunReply{}, err
	}
	s, err := h.surface(ctx)
	if err != nil {
		return ProgramRunReply{}, err
	}
	view, err := mainThreadResult(func() (programView, error) { return s.programView(req.Surface) })
	if err != nil {
		return ProgramRunReply{}, refuseProgramRun(req.Surface, programView{}, req.Name, err)
	}
	spec, err := checkProgramRun(view.programs, view.plugin, req.Name, req.Args, view.project)
	if err != nil {
		return ProgramRunReply{}, refuseProgramRun(req.Surface, view, req.Name, err)
	}
	// The run belongs to the window and ends with the surface, the view or the window, not with the call that started it.
	runContext, cancel := context.WithCancelCause(context.Background())
	defer cancel(nil)
	if err := s.programs.begin(req.Surface, req.ID, cancel); err != nil {
		return ProgramRunReply{}, refuseProgramRun(req.Surface, view, req.Name, err)
	}
	defer s.programs.finish(programRunKey{surface: req.Surface, id: req.ID})
	return s.executeProgramRun(runContext, map[string]any{"plugin": view.plugin, "surface": req.Surface, "name": req.Name}, view.plugin, req.Name, spec)
}

// executeProgramRun starts the checked run spec of a declared program of plugin, writes its events with the fields owner, which
// name the plugin, the surface or the account run and the declared name, and answers the exit of the program.
func (s *Surfaces) executeProgramRun(runContext context.Context, owner map[string]any, plugin, name string, spec programRunSpec) (ProgramRunReply, error) {
	fields := func(more map[string]any) map[string]any {
		out := map[string]any{}
		for key, value := range owner {
			out[key] = value
		}
		for key, value := range more {
			out[key] = value
		}
		return out
	}
	environment, err := s.sidecars.environment()
	if err != nil {
		return ProgramRunReply{}, fmt.Errorf("program %s: environment: %w", name, err)
	}
	// A program of the form plugin:<path> resolves in the installed version folder of the plugin, which the view folder uses.
	folder := ""
	if strings.HasPrefix(spec.Program, sok.ProgramPluginPrefix) {
		folder, err = PluginFolder(s.sidecars.configDir, plugin)
		if err != nil {
			EmitHost(LevelError, "host.program.failed", fields(map[string]any{"reason": err.Error()}))
			return ProgramRunReply{}, err
		}
	}
	outcome, err := RunProgram(runContext, ProgramRun{
		Name: name, Program: spec.Program, Args: spec.Args, Directory: spec.Directory, Environment: environment, PluginFolder: folder,
		OnStart: func(int) {
			EmitHost(LevelInfo, "host.program.start", fields(map[string]any{"program": spec.Program, "args": spec.Args, "cwd": spec.Directory}))
		},
	})
	if outcome.Result != "" {
		var signal any
		if outcome.Signal != "" {
			signal = outcome.Signal
		}
		EmitHost(LevelInfo, "host.program.end", fields(map[string]any{
			"result": outcome.Result, "code": outcome.Code, "signal": signal,
			"stdoutBytes": outcome.StdoutBytes, "stderrBytes": outcome.StderrBytes,
			"stdoutTruncated": outcome.StdoutTruncated, "stderrTruncated": outcome.StderrTruncated, "durationUs": outcome.Duration.Microseconds(),
		}))
	}
	if err != nil {
		EmitHost(LevelError, "host.program.failed", fields(map[string]any{"reason": err.Error()}))
		return ProgramRunReply{}, err
	}
	if outcome.Result != "exited" {
		return ProgramRunReply{}, ProgramEnd(outcome.Result)
	}
	return ProgramRunReply{
		Code: outcome.Code, Stdout: outcome.Stdout, Stderr: outcome.Stderr,
		Truncated: ProgramTruncated{Stdout: outcome.StdoutTruncated, Stderr: outcome.StderrTruncated},
	}, nil
}

// ProgramCancel ends the open run of a view call. A run that is not open is left alone, so a repeated cancel changes nothing.
func (h *Host) ProgramCancel(ctx context.Context, reqJSON json.RawMessage) error {
	req, err := argument[ProgramCancelRequest]("request", reqJSON)
	if err != nil {
		return err
	}
	s, err := h.surface(ctx)
	if err != nil {
		return err
	}
	s.programs.cancel(req.Surface, req.ID)
	return nil
}

// signalNames are the SIG names of the signals that end a program, by their number on the system.
var signalNames = map[syscall.Signal]string{
	syscall.SIGHUP: "SIGHUP", syscall.SIGINT: "SIGINT", syscall.SIGQUIT: "SIGQUIT", syscall.SIGILL: "SIGILL",
	syscall.SIGTRAP: "SIGTRAP", syscall.SIGABRT: "SIGABRT", syscall.SIGBUS: "SIGBUS", syscall.SIGFPE: "SIGFPE",
	syscall.SIGKILL: "SIGKILL", syscall.SIGSEGV: "SIGSEGV", syscall.SIGPIPE: "SIGPIPE", syscall.SIGALRM: "SIGALRM",
	syscall.SIGTERM: "SIGTERM",
}

// signalName is the name of a signal that ended a program, as the event host.program.end writes it: the SIG name of the signal, or
// signal <n> for a signal without one (docs/spec/native-surfaces.md#program-runs). Signal.String of Go is the description of the
// signal, such as killed, which is not its name.
func signalName(signal syscall.Signal) string {
	if name, ok := signalNames[signal]; ok {
		return name
	}
	return fmt.Sprintf("signal %d", int(signal))
}
