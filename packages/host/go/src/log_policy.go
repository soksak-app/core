package host

// The policy file of the event log (docs/spec/logging.md#classes-and-policy).
//
// The policy and the gate are part of the writer (sok.EventLog). The host writes the policy to `<config-dir>/log-policy.json` from the
// setting `diagnostics.log`, and every process watches the file through file system events and applies the policy that it holds.

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"sync"
	"sync/atomic"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
	sok "github.com/soksak-app/core/packages/sok/go/src"
	watch "github.com/soksak-app/core/packages/watch/go/src"

	sokplatform "github.com/soksak-app/core/packages/sok/go/src/platform"
)

// Class is the class of an event; the catalog declares it for each event name.
type Class = sok.Class

// The classes of the contract.
const (
	ClassLifecycle = sok.ClassLifecycle
	ClassInput     = sok.ClassInput
	ClassCall      = sok.ClassCall
	ClassIo        = sok.ClassIo
	ClassFrame     = sok.ClassFrame
)

// LogPolicy says for each class the least severe level that is stored.
type LogPolicy = sok.LogPolicy

// DefaultLogPolicy stores only errors in every class.
func DefaultLogPolicy() LogPolicy { return sok.DefaultLogPolicy() }

// ParseLogPolicy reads the text of a policy file.
func ParseLogPolicy(file string, data []byte) (LogPolicy, error) {
	return sok.ParseLogPolicy(file, data)
}

// activeLog is the writer of the records of the host, whose gate the producers of the host ask.
var activeLog atomic.Pointer[EventLog]

// GateEvent is Gate on the writer of the host. Without a writer every event waits in the start buffer, so every gate is open.
func GateEvent(class Class, level Level) bool {
	if log := activeLog.Load(); log != nil {
		return log.Gate(class, level)
	}
	return true
}

// StoredLevels is the stored level of each class under the gate of the writer of the host, {<class>: <level>} with off for a class
// that stores no level; the start value levels of a view (docs/spec/native-surfaces.md#view-surfaces). Without a writer every gate is
// open, so every class stores trace.
func StoredLevels() map[string]string {
	return levelsFrom(func(class Class, level Level) bool {
		if log := activeLog.Load(); log != nil {
			return log.Enabled(class, level)
		}
		return true
	})
}

// levelsFrom is the least severe stored level of each class, which enabled answers for each class and level.
func levelsFrom(enabled func(Class, Level) bool) map[string]string {
	levels := []Level{sok.LevelTrace, sok.LevelDebug, sok.LevelInfo, sok.LevelWarn, sok.LevelError}
	stored := make(map[string]string, len(sok.Classes))
	for _, class := range sok.Classes {
		stored[string(class)] = "off"
		for _, level := range levels {
			if enabled(class, level) {
				stored[string(class)] = string(level)
				break
			}
		}
	}
	return stored
}

// policyCidsRefusal is the refusal of the member `cids` of the action `policy`, the same text in both hosts.
const policyCidsRefusal = "cids must be a non-empty list of identifiers that are not empty and hold no quote, backslash or control character"

// setLogPolicy is the action `policy` of the call `log`: the page sends the policy of its setting `diagnostics.log` as `classes`, with
// the `cids` of the settings change that brings it, and the host checks it with the rules of the file and writes the file, which every
// watcher applies (docs/spec/logging.md#classes-and-policy). The writer stores the `cids` in the `log.policy` of that policy.
func setLogPolicy(log *EventLog, request map[string]any) error {
	if log.PolicyPath() == "" {
		return errors.New("this event writer has no policy file")
	}
	data, err := json.Marshal(map[string]any{"schema": sok.LogPolicySchema, "classes": request["classes"]})
	if err != nil {
		return fmt.Errorf("the classes of the policy cannot be serialized: %w", err)
	}
	policy, err := ParseLogPolicy("the call log", data)
	if err != nil {
		return err
	}
	var cids []string
	if value, ok := request["cids"]; ok {
		items, ok := value.([]any)
		if !ok || len(items) == 0 {
			return errors.New(policyCidsRefusal)
		}
		for _, item := range items {
			cid, ok := item.(string)
			if !ok || sok.CheckCids([]string{cid}) != nil {
				return errors.New(policyCidsRefusal)
			}
			cids = append(cids, cid)
		}
	}
	// The cause is named before the file is written, so the load that the write notifies finds it.
	log.SetPolicyCause(policy, cids)
	if err := WriteLogPolicy(log.PolicyPath(), policy); err != nil {
		log.SetPolicyCause(policy, nil)
		return err
	}
	return nil
}

// WriteLogPolicy writes the policy file as a new file renamed over the path, so a watcher never reads half a policy.
func WriteLogPolicy(path string, policy LogPolicy) error {
	data, err := policy.JSON()
	if err != nil {
		return err
	}
	// The new file has the private access of a replacement on every system (docs/spec/cli.md#operating-systems).
	replacements, err := sokplatform.Current()
	if err != nil {
		return err
	}
	temporary, err := replacements.CreateReplacementFile(path)
	if err != nil {
		return err
	}
	_, writeErr := temporary.Write(data)
	closeErr := temporary.Close()
	if err := errors.Join(writeErr, closeErr); err != nil {
		return errors.Join(err, os.Remove(temporary.Name()))
	}
	if err := sokplatform.ReplaceFile(temporary.Name(), path); err != nil {
		return errors.Join(err, os.Remove(temporary.Name()))
	}
	return nil
}

// StartLogPolicy applies the policy file of the writer and watches the file: a creation, a write, a replacement or a removal puts the
// policy of the file (or the default policy, when there is no file) in force. The watch is a file system event of the platform, and no
// timer reads the file. A file that breaks the format is reported as an error record of the place `log policy` and the policy in force stays.
// applied, when it is not nil, is called after each load with `default`, `file` or `error`. The result stops the watch and returns
// after the last load that a notification started.
func StartLogPolicy(log *EventLog, applied func(source, detail string)) (stop func(), err error) {
	if log.PolicyPath() == "" {
		return nil, errors.New("the event writer has no policy file")
	}
	system, err := platform.Current()
	if err != nil {
		return nil, err
	}
	var mu sync.Mutex
	// last is what the previous load found; a notification that leaves it as it was is a repeat of one that led to a read.
	var last string
	load := func() {
		mu.Lock()
		defer mu.Unlock()
		source := "file"
		data, readErr := readPolicyFile(log.PolicyPath())
		var policy LogPolicy
		var failure string
		switch {
		case errors.Is(readErr, os.ErrNotExist):
			policy, source = DefaultLogPolicy(), "default"
		case readErr != nil:
			source, failure = "error", fmt.Sprintf("%s: %v", log.PolicyPath(), readErr)
		case len(bytes.TrimSpace(data)) == 0:
			// silent: an empty file is a file that a writer truncated and is writing, or a file that a writer left empty; the reader
			// cannot tell the two apart, and the completion of a write gives the next notification.
			return
		default:
			parsed, parseErr := ParseLogPolicy(log.PolicyPath(), data)
			if parseErr != nil {
				source, failure = "error", parseErr.Error()
			} else {
				policy = parsed
			}
		}
		state := source + ":" + failure
		if failure == "" {
			text, err := policy.JSON()
			if err != nil {
				LogError("log policy", err)
				return
			}
			state = source + ":" + string(text)
		}
		if state == last {
			return
		}
		last = state
		if failure != "" {
			LogError("log policy", failure)
		} else {
			log.SetPolicy(policy, source)
			if err := system.SetNativeEventPolicy(policy.Levels()); err != nil {
				LogError("log policy", err)
			}
		}
		if applied != nil {
			// The detail is the error text of a refused file, or the policy that is in force.
			applied(source, state[len(source)+1:])
		}
	}
	// running holds the loads that a notification started and that have not ended; the stop waits until none runs, so no load
	// applies a policy or calls applied after the stop.
	var running sync.WaitGroup
	// The watch is installed before the first load, so a change between the two is not missed.
	stopWatch, err := watchPolicyFile(log.PolicyPath(), func() {
		running.Add(1)
		routine.Go("log-policy-load", func() {
			defer running.Done()
			load()
		})
	})
	if err != nil {
		return nil, err
	}
	load()
	return func() {
		// The watch makes no call after its stop returns, so no load starts after the wait begins.
		stopWatch()
		running.Wait()
	}, nil
}

// LogPolicyAnnouncer is the applied function of StartLogPolicy that sends every policy put in force (a load of the source `default`
// or `file`) as the host event `log-policy` with `{classes}`; a document of a surface applies it to its own gate
// (docs/spec/logging.md#policy). A refused file changes no policy and sends nothing.
func LogPolicyAnnouncer(log *EventLog, emit func(name string, payload any)) func(source, detail string) {
	return func(source, detail string) {
		if source == "error" {
			return
		}
		emit("log-policy", map[string]any{"classes": log.Policy().Classes()})
	}
}

// policyReadSize is the size of the first read of the policy file. A policy file is smaller, so one read takes the whole file;
// io.ReadAll would start with a read of 512 bytes.
const policyReadSize = 64 * 1024

// readPolicyFile reads the whole policy file through OpenSharedFile of the platform (docs/spec/cli.md#operating-systems), first into a
// buffer of policyReadSize bytes. A failure is an *os.PathError, as of os.ReadFile.
func readPolicyFile(path string) ([]byte, error) {
	system, err := sokplatform.Current()
	if err != nil {
		return nil, &os.PathError{Op: "open", Path: path, Err: err}
	}
	file, err := system.OpenSharedFile(path)
	if err != nil {
		return nil, err
	}
	data := bytes.NewBuffer(make([]byte, 0, policyReadSize))
	_, readErr := data.ReadFrom(file)
	if readErr != nil {
		readErr = &os.PathError{Op: "read", Path: path, Err: readErr}
	}
	return data.Bytes(), errors.Join(readErr, file.Close())
}

// logPolicyWatchHook is the function that SetLogPolicyWatchHook of a diagnostic build declares; a release build has no setter.
var logPolicyWatchHook atomic.Pointer[func(watched []string)]

// watchPolicyFile calls changed after the file at path was created, written, replaced, renamed or removed. The file watch library
// watches the file through its folder and answers after the system holds it, so a write in place right after the creation of the
// file notifies too (docs/spec/file-watch.md). A notification can follow another that already led to a read, so the reader of
// changed compares what it reads with what it holds. An error of the watch is reported as an error record of the place
// `log policy`. The result stops the watch and returns after the last call of changed.
func watchPolicyFile(path string, changed func()) (func(), error) {
	var watcher *watch.Watcher
	watcher, err := watch.New(routine.Go, func(watch.Watch) {
		if hook := logPolicyWatchHook.Load(); hook != nil && *hook != nil {
			(*hook)(watcher.Held())
		}
		changed()
	}, func(err error) { LogError("log policy", fmt.Errorf("watch %s: %w", path, err)) })
	if err != nil {
		return nil, fmt.Errorf("watch %s: %w", path, err)
	}
	if _, err := watcher.Watch([]string{path}, false); err != nil {
		if closeErr := watcher.Close(); closeErr != nil {
			LogError("log policy", fmt.Errorf("watch %s: close: %w", path, closeErr))
		}
		return nil, fmt.Errorf("watch %s: %w", path, err)
	}
	return func() {
		if err := watcher.Close(); err != nil {
			LogError("log policy", fmt.Errorf("watch %s: close: %w", path, err))
		}
	}, nil
}
