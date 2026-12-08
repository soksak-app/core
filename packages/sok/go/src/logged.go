package sok

// The record of a run of the tool (docs/spec/cli.md#event-log): the event file in the configuration directory that the
// command targets holds the command with its result, and a panic with its stack.

import (
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	"github.com/soksak-app/core/packages/sok/go/src/platform"
)

// Command is one run of the tool: it takes the arguments and the streams and returns the exit status. Run is the command
// of the executable.
type Command func(args []string, stdout, stderr io.Writer, options Options) int

// callTextBytes is the bound of the arguments and of the error text of a command event (docs/spec/logging.md#bounds).
const callTextBytes = 1024

// The layer and the role of the tool in the event contract, and the bounds of its writer (docs/spec/logging.md#bounds). A run of
// the tool emits at most a handful of events (log.open, sok.command, sok.panic), so the file is not rotated.
const (
	eventLayer         = "sok"
	eventRole          = "sok"
	eventQueueEvents   = 1024
	eventQueueBytes    = 1 << 20
	eventBatchInterval = 100 * time.Millisecond
)

// monotonicNanos reads the monotonic clock of the records (docs/spec/logging.md#event). A clock that cannot be read is a
// defect of the platform: it is reported on the standard error (once, because every later event repeats it) and the event
// stores 0, which the audit of the contract refuses.
func monotonicNanos() uint64 {
	system, err := platform.Current()
	if err == nil {
		var nanos uint64
		if nanos, err = system.MonotonicNanos(); err == nil {
			return nanos
		}
	}
	clockFailure.Do(func() { fmt.Fprintf(os.Stderr, "event writer: the monotonic clock cannot be read: %v\n", err) })
	return 0
}

var clockFailure sync.Once

// runBoot is the boot identifier of this process: the start time in nanoseconds since the Unix epoch and the process identifier. It
// names the event file and the owner record of process.lock, and a sok that replaces the process through exec has its own.
var runBoot = sync.OnceValue(func() string { return fmt.Sprintf("%d-%d", time.Now().UnixNano(), os.Getpid()) })

// StartToolEventLog starts the writer of the tool in logs/sok-<boot>.jsonl of the configuration directory config.
func StartToolEventLog(config string) (*EventLog, error) {
	log, err := StartEventLog(EventLogOptions{
		Directory: filepath.Join(config, "logs"), Role: eventRole, Boot: runBoot(),
		Layer: eventLayer, Clock: monotonicNanos, Spawn: Go,
		QueueEvents: eventQueueEvents, QueueBytes: eventQueueBytes, BatchInterval: eventBatchInterval,
	})
	if err != nil {
		return nil, err
	}
	if err := applyToolPolicy(log, filepath.Join(config, "log-policy.json")); err != nil {
		log.Close()
		return nil, err
	}
	return log, nil
}

// targetConfigDir is the configuration directory that the arguments target: the value of --config-dir before any `--`, or
// the default directory of this application.
func targetConfigDir(args []string, options Options) (string, error) {
	values := map[string]string{}
	for i := 0; i < len(args) && args[i] != "--"; i++ {
		if value, ok := strings.CutPrefix(args[i], "--config-dir="); ok {
			values["config-dir"] = value
			break
		}
		if args[i] == "--config-dir" && i+1 < len(args) {
			values["config-dir"] = args[i+1]
			break
		}
	}
	return configDirOf(values, options)
}

// firstLine passes everything to its stream and keeps the first line of what was written, up to callTextBytes.
type firstLine struct {
	stream io.Writer
	text   []byte
	ended  bool
}

func (f *firstLine) Write(data []byte) (int, error) {
	if !f.ended {
		// silent: firstLine keeps the first line of the output; the rest of data goes to the stream below unchanged.
		line, _, found := strings.Cut(string(data), "\n")
		f.text = append(f.text, line...)
		f.ended = found
	}
	return f.stream.Write(data)
}

// runLog is the event file of the run that Logged started; a command stores its own events in it. It is nil in a run without an
// event file (Logged could not start it and reported that), where the failure that an event describes is also the error of the
// command.
var runLog atomic.Pointer[EventLog]

// runRefusal is the reason of the error of the running command when the application refused the request itself (RefusalReason), or
// ""; the record of the command is then at the level info with that reason.
var runRefusal atomic.Value

// interruptRecorder stores the command with the status and the error text of a run that a termination signal ends, flushes the
// event file and closes it, or waits until another end of the run did; Logged installs it for the run.
var interruptRecorder atomic.Pointer[func(status int, errorText string)]

// exitProcess ends the process; it is os.Exit.
var exitProcess = os.Exit

// interrupted ends the run from the routine that received SIGINT or SIGTERM, with the result closeErr of closing the endpoint
// connection (docs/spec/cli.md): status 0, or 1 with the error of the close on the standard error. It stores the command with
// that result before the process ends, so the run is recorded also while the command waits in a write to its standard output.
func interrupted(closeErr error) {
	status, text := 0, ""
	if closeErr != nil {
		status, text = 1, "sok: "+closeErr.Error()
		if _, err := fmt.Fprintln(os.Stderr, text); err != nil {
			status = 3
		}
	}
	if record := interruptRecorder.Load(); record != nil {
		(*record)(status, text)
	}
	exitProcess(status)
}

// Logged runs command and records it: it starts the event file of the targeted configuration directory, runs the command,
// stores a panic of the command with its stack as the exit status PanicStatus, stores the command with its result, and
// flushes the file. An event file that cannot be started is reported on the standard error and the command runs without it.
func Logged(args []string, stdout, stderr io.Writer, options Options, command Command) int {
	started := time.Now()
	config, err := targetConfigDir(args, options)
	var log *EventLog
	if err == nil {
		log, err = StartToolEventLog(config)
	}
	if err != nil {
		// When the report cannot be written to the standard error, there is no place to report it, so it is reported with
		// exit status 3 (docs/spec/cli.md).
		if _, writeErr := fmt.Fprintf(stderr, "sok: event log: %v\n", err); writeErr != nil {
			return 3
		}
		if config != "" {
			if status, handled := handOff(args, config, stderr, nil, nil); handled {
				return status
			}
		}
		return command(args, stdout, stderr, options)
	}
	runLog.Store(log)
	defer runLog.Store(nil)
	runRefusal.Store("")
	captured := &firstLine{stream: stderr}
	var recorded sync.Once
	// finish stores the command with its result once, whichever entrance ends the run.
	finish := func(status int, errorText string) {
		recorded.Do(func() {
			text, cut := CutText(strings.Join(args, " "), callTextBytes)
			fields := map[string]any{"name": commandWord(args), "args": text, "micros": time.Since(started).Microseconds(), "ok": status == 0, "status": status}
			level := LevelDebug
			if status != 0 {
				level = LevelWarn
				// default: the run stores the empty reason at its start, so a command that refused nothing has none.
				if reason, _ := runRefusal.Load().(string); reason != "" && status == 1 {
					level = LevelInfo
					fields["reason"] = reason
				}
				var errorCut bool
				fields["error"], errorCut = CutText(errorText, callTextBytes)
				cut = cut || errorCut
			}
			if cut {
				fields["truncated"] = true
			}
			log.Emit(level, "sok.command", fields)
		})
	}
	// closeLog stores the last events of the run with store, flushes the event file, reports a failed flush on the standard error
	// and ends the writer once, whichever entrance ends the run: the routine of a signal, the routine of a panic and the end of the
	// command can each call it, and a later call waits for the first, so none flushes a writer that another ended. A later call
	// does not run store and returns late true; unreported is true when the report of a failed flush could not be written.
	var ending sync.Mutex
	var ended, unreported bool
	closeLog := func(store func()) (late, failed bool) {
		ending.Lock()
		defer ending.Unlock()
		if ended {
			return true, unreported
		}
		ended = true
		store()
		if err := log.Flush(); err != nil {
			_, writeErr := fmt.Fprintf(stderr, "sok: event log: %v\n", err)
			unreported = writeErr != nil
		}
		log.Close()
		return false, unreported
	}
	record := func(p Panic) {
		// silent: a report of a failed flush that the standard error did not take has no other place; the panic ends the
		// process with PanicStatus whatever the report did.
		late, _ := closeLog(func() {
			log.Emit(LevelError, "sok.panic", map[string]any{"name": p.Name, "text": p.Text, "stack": p.Stack})
			finish(PanicStatus, "sok: panic: "+p.Text)
		})
		if late {
			// The panic is on the standard error already; the file that would hold it is closed.
			fmt.Fprintf(stderr, "sok: event log: the panic of %s was not stored: the run had ended its event file\n", p.Name)
		}
	}
	interrupt := func(status int, errorText string) {
		closeLog(func() { finish(status, errorText) })
	}
	if status, handled := handOff(args, config, stderr, log, finish); handled {
		return status
	}
	panicRecorder.Store(&record)
	interruptRecorder.Store(&interrupt)
	// The recorders of a signal and of a panic stay installed until the file is closed, so a signal or a panic of a routine that
	// arrives while the run ends waits for that end before the process ends.
	defer interruptRecorder.Store(nil)
	defer panicRecorder.Store(nil)
	status, panicked := Guard(func() int { return command(args, stdout, captured, options) })
	if panicked != nil {
		if _, writeErr := fmt.Fprintf(captured, "sok: panic: %s\n%s", panicked.Text, panicked.Stack); writeErr != nil {
			status = 3
		} else {
			status = PanicStatus
		}
	}
	// silent: a late call means a signal or a panic ended the run first and stored its own end, so this end has nothing left to store; only a failed flush report changes the status.
	if _, failed := closeLog(func() {
		if panicked != nil {
			log.Emit(LevelError, "sok.panic", map[string]any{"name": panicked.Name, "text": panicked.Text, "stack": panicked.Stack})
		}
		finish(status, string(captured.text))
	}); failed {
		status = 3
	}
	return status
}

// Main runs Run with the record of the tool.
func Main(args []string, stdout, stderr io.Writer, options Options) int {
	return Logged(args, stdout, stderr, options, Run)
}

// Hands a command to the sok of the application of SOKSAK_CONFIG_DIR (docs/spec/cli.md#the-window-of-an-agent): the sok that PATH
// reaches can belong to another installed application of another release, and the application's own sok is the one whose methods
// and core version match it.

// ConfigDirVariable names the configuration directory of the application whose surface started the process.
const ConfigDirVariable = "SOKSAK_CONFIG_DIR"

// configFromEnvironment tells whether the configuration directory of the arguments comes from SOKSAK_CONFIG_DIR: no --config-dir
// before an argument `--`, and the variable set and not empty.
func configFromEnvironment(args []string) bool {
	for _, arg := range args {
		if arg == "--" {
			break
		}
		if arg == "--config-dir" || strings.HasPrefix(arg, "--config-dir=") {
			return false
		}
	}
	return os.Getenv(ConfigDirVariable) != ""
}

// handoffTarget returns the running sok and the canonical path of the sok of the application whose endpoint.json the configuration
// directory holds, or "" when the directory has no endpoint.json, the folder of its executable holds no sok, or that sok is the
// running one.
func handoffTarget(config string) (string, string, error) {
	file := filepath.Join(config, "endpoint.json")
	data, err := os.ReadFile(file)
	if errors.Is(err, fs.ErrNotExist) {
		return "", "", nil
	}
	if err != nil {
		return "", "", fileError(file, err)
	}
	var endpoint struct {
		Executable string `json:"executable"`
	}
	if err := json.Unmarshal(data, &endpoint); err != nil {
		return "", "", invalidJSON(file, data, err)
	}
	if endpoint.Executable == "" {
		return "", "", fmt.Errorf("%s has no executable", file)
	}
	candidate := filepath.Join(filepath.Dir(endpoint.Executable), "sok")
	target, err := filepath.EvalSymlinks(candidate)
	if errors.Is(err, fs.ErrNotExist) {
		return "", "", nil
	}
	if err != nil {
		return "", "", fileError(candidate, err)
	}
	running, err := runningSok()
	if err != nil {
		return "", "", err
	}
	if target == running {
		return running, "", nil
	}
	return running, target, nil
}

// handOff replaces the process with the sok of the application of SOKSAK_CONFIG_DIR when the configuration directory comes from
// that variable and the application runs another sok. Before the replacement it stores sok.exec and the command with the status
// 0 in log, when the run has one, and flushes and closes it. It reports false when the running sok runs the command, and the exit
// status of a failure otherwise.
func handOff(args []string, config string, stderr io.Writer, log *EventLog, finish func(status int, errorText string)) (int, bool) {
	if !configFromEnvironment(args) {
		return 0, false
	}
	running, target, err := handoffTarget(config)
	if err == nil && target == "" {
		return 0, false
	}
	if err != nil {
		text := "sok: " + err.Error()
		status := 1
		if _, writeErr := fmt.Fprintln(stderr, text); writeErr != nil {
			status = 3
		}
		if log != nil {
			finish(status, text)
			closeRunLog(log, stderr)
		}
		return status, true
	}
	if log != nil {
		log.Emit(LevelInfo, "sok.exec", map[string]any{"from": running, "to": target, "config": config})
		finish(0, "")
		closeRunLog(log, stderr)
	}
	system, err := platform.Current()
	if err == nil {
		err = system.ReplaceProcess(target, append([]string{target}, args...), os.Environ())
	}
	if _, writeErr := fmt.Fprintf(stderr, "sok: exec %s: %v\n", target, err); writeErr != nil {
		return 3, true
	}
	return 1, true
}

// closeRunLog flushes and closes the event file of the run and reports a failed flush on the standard error.
func closeRunLog(log *EventLog, stderr io.Writer) {
	if err := log.Flush(); err != nil {
		fmt.Fprintf(stderr, "sok: event log: %v\n", err)
	}
	log.Close()
}
