package workbench

import (
	"encoding/json"
	"errors"
	"fmt"
	"regexp"
	"slices"
	"sort"
	"strings"
	"time"
	"unicode/utf8"
)

// The accounts of the plugins of a window, the core.accounts status and the core.accounts commands, as packages/workbench/accounts.js
// has them (docs/spec/plugins.md#accounts): the records of the plugin key accounts, the state that the status program of each account
// reports, the runs of the account programs through the host commands accountRun and accountRunCancel, and the homes in the shared
// root through accountHomes and accountHomeCreate (docs/spec/plugins.md#account-homes).

// accountTextMax is the most characters of a label of a usage line and accountSourceMax of the source of a login, Unicode scalar
// values (docs/spec/plugins.md#accounts).
const (
	accountTextMax   = 40
	accountSourceMax = 80
)

// accountChangeReads is the reads of the stored accounts before a change gives up, as runtime.data.change does
// (docs/spec/plugins.md#plugin-data).
const accountChangeReads = 64

var (
	// accountID is the form of the identifier of an account, which the person enters when the account is added.
	accountID      = regexp.MustCompile(`^[a-z0-9_-]{1,40}$`)
	accountInstant = regexp.MustCompile(`^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(:\d{2}(\.\d+)?)?(Z|[+-]\d{2}:\d{2})$`)
)

// accountKind is a declared kind of the accounts of a plugin.
type accountKind struct {
	Value string `json:"value"`
	Label string `json:"label"`
}

// accountsDeclaration is the member accounts of plugin.json.
type accountsDeclaration struct {
	Kinds    []accountKind `json:"kinds"`
	Programs struct {
		Status string `json:"status"`
		Login  string `json:"login"`
		Logout string `json:"logout"`
	} `json:"programs"`
}

// The refusal of an identifier outside the form and of an identifier that an account or a home holds (docs/spec/settings.md#controls).
const (
	accountIDForm = "소문자, 숫자, _ - 만 쓸 수 있다."
	accountIDUsed = "이미 있는 식별자다."
)

// accountRecord is a stored account.
type accountRecord struct {
	ID   string `json:"id"`
	Kind string `json:"kind"`
}

// accountUsage is a usage line that a status program prints.
type accountUsage struct {
	Label  string  `json:"label"`
	Used   float64 `json:"used"`
	Resets *string `json:"resets"`
}

// accountState is what the last status run of an account printed.
type accountState struct {
	Login *bool `json:"login"`
	// Source is the text that names the source covering the login, or nil (docs/spec/plugins.md#accounts).
	Source *string        `json:"source"`
	Until  *string        `json:"until"`
	Usage  []accountUsage `json:"usage"`
}

// AccountView is an account of the core.accounts status.
type AccountView struct {
	ID      string         `json:"id"`
	Kind    string         `json:"kind"`
	Login   *bool          `json:"login"`
	Source  *string        `json:"source"`
	Until   *string        `json:"until"`
	Usage   []accountUsage `json:"usage"`
	Running bool           `json:"running"`
	// Error is the text of the failure of the last status run, or nil after a run that read the state (docs/spec/plugins.md#accounts).
	Error *string `json:"error"`
}

// AccountsStatus is the value of core.accounts while a settings page shows plugins: one entry for each shown plugin that declares
// accounts, in the order of the plugin ids (docs/spec/plugins.md#accounts).
type AccountsStatus struct {
	Plugins []PluginAccounts `json:"plugins"`
}

// PluginAccounts is the entry of one plugin of core.accounts.
type PluginAccounts struct {
	Plugin   string        `json:"plugin"`
	Accounts []AccountView `json:"accounts"`
}

// accountError is the failure of an account command of a plugin, whose press shows it with the place settings <plugin>.
type accountError struct {
	plugin string
	err    error
}

func (e *accountError) Error() string { return e.err.Error() }
func (e *accountError) Unwrap() error { return e.err }

// programReply is the reply of a run that exited.
type programReply struct {
	Code      *int   `json:"code"`
	Stdout    string `json:"stdout"`
	Stderr    string `json:"stderr"`
	Truncated struct {
		Stdout bool `json:"stdout"`
		Stderr bool `json:"stderr"`
	} `json:"truncated"`
}

// Accounts are the accounts of one window over its host calls.
type Accounts struct {
	shell *Shell
	// states holds what the last status run of each account printed, logins the run of each login while it runs, queues the status
	// and logout runs of each plugin that wait, and folders the folder of the homes of each plugin in the shared root that accountHomes
	// answered.
	states  map[string]map[string]accountState
	logins  map[string]map[string]int
	queues  map[string]*accountQueue
	folders map[string]string
	// statusErrors holds the text of the failure of the last status run of each account, plugin → id → text, while the failure stands:
	// a status run that reads the state removes the text (docs/spec/plugins.md#accounts).
	statusErrors map[string]map[string]string
	lastRun      int
	// shown holds the plugins whose accounts the settings tab shows, in the order they were shown.
	shown []string
}

// accountQueue runs the status and logout runs of a plugin one after another.
type accountQueue struct {
	busy    bool
	waiting []func(done func())
}

// NewAccounts returns the accounts of a window.
func NewAccounts(shell *Shell) *Accounts {
	return &Accounts{shell: shell, states: map[string]map[string]accountState{}, logins: map[string]map[string]int{},
		queues: map[string]*accountQueue{}, folders: map[string]string{}, statusErrors: map[string]map[string]string{}}
}

// accountIDError is the error of an identifier outside the form of an account identifier, or nil.
func accountIDError(id string) error {
	if !accountID.MatchString(id) {
		return errors.New(accountIDForm)
	}
	return nil
}

func accountText(text string) bool {
	count := utf8.RuneCountInString(text)
	return count >= 1 && count <= accountTextMax
}

// accountSource tells whether text is a source of a login: 1 to accountSourceMax characters (docs/spec/plugins.md#accounts).
func accountSource(text string) bool {
	count := utf8.RuneCountInString(text)
	return count >= 1 && count <= accountSourceMax
}

// instantText writes instant, an ISO 8601 instant of an account row (the until of a login or the resets of a usage line), in zone:
// YYYY. MM. DD. HH:mm with a 24-hour clock, every field of two digits but the year, and no seconds, as the design writes 2026. 12. 26.
// 04:24 (docs/spec/plugins.md#accounts, docs/spec/cases/account-times.json). The status program printed an instant that isInstant took,
// so one of its layouts reads it.
func instantText(instant string, zone *time.Location) string {
	for _, layout := range []string{time.RFC3339Nano, "2006-01-02T15:04Z07:00"} {
		if moment, err := time.Parse(layout, instant); err == nil {
			return moment.In(zone).Format("2006. 01. 02. 15:04")
		}
	}
	// default: isInstant refused every other text before the state was kept, so no row reaches here; the text stays as it was printed.
	return instant
}

// isInstant tells whether text is an ISO 8601 date and time.
func isInstant(text string) bool {
	if !accountInstant.MatchString(text) {
		return false
	}
	for _, layout := range []string{time.RFC3339Nano, "2006-01-02T15:04Z07:00"} {
		if _, err := time.Parse(layout, text); err == nil {
			return true
		}
	}
	return false
}

// members tells whether value is an object of exactly the names.
func members(value any, names ...string) (map[string]any, bool) {
	object, ok := value.(map[string]any)
	if !ok || len(object) != len(names) {
		return nil, false
	}
	for _, name := range names {
		if _, held := object[name]; !held {
			return nil, false
		}
	}
	return object, true
}

// declared returns the accounts declaration of plugin; a plugin without accounts is refused.
func (a *Accounts) declared(plugin string) (*installedUnit, error) {
	unit := a.shell.units[plugin]
	if unit == nil || unit.Accounts == nil {
		return nil, fmt.Errorf("plugin %s declares no accounts", plugin)
	}
	return unit, nil
}

// Declares tells whether plugin declares accounts.
func (a *Accounts) Declares(plugin string) bool {
	_, err := a.declared(plugin)
	return err == nil
}

// recordsReason is why the stored records are not the current form, or "".
func recordsReason(value any, kinds []accountKind) string {
	list, ok := value.([]any)
	if !ok {
		return "must be an array of {id, kind}"
	}
	ids := map[string]bool{}
	for index, item := range list {
		record, ok := members(item, "id", "kind")
		if !ok {
			return fmt.Sprintf("record %d must be {id, kind}", index)
		}
		id, isID := record["id"].(string)
		if !isID || !accountID.MatchString(id) {
			encoded, err := json.Marshal(record["id"])
			if err != nil {
				return fmt.Sprintf("record %d id is not an account identifier", index)
			}
			return fmt.Sprintf("record %d id %s is not an account identifier", index, encoded)
		}
		kind, isKind := record["kind"].(string)
		if !isKind || !slices.ContainsFunc(kinds, func(declared accountKind) bool { return declared.Value == kind }) {
			encoded, err := json.Marshal(record["kind"])
			if err != nil {
				return fmt.Sprintf("record %d kind is not declared", index)
			}
			return fmt.Sprintf("record %d kind %s is not declared", index, encoded)
		}
		if ids[id] {
			return fmt.Sprintf("id %s repeats", id)
		}
		ids[id] = true
	}
	return ""
}

// Records returns the stored records of plugin; a record of another form fails with the plugin and the reason.
func (a *Accounts) Records(plugin string) ([]accountRecord, error) {
	unit, err := a.declared(plugin)
	if err != nil {
		return nil, err
	}
	raw, err := a.shell.readPluginKey(unit, "accounts")
	if err != nil {
		return nil, err
	}
	var value any
	if err := json.Unmarshal(raw, &value); err != nil {
		return nil, fmt.Errorf("plugin %s data accounts: %w", plugin, err)
	}
	if reason := recordsReason(value, unit.Accounts.Kinds); reason != "" {
		return nil, fmt.Errorf("plugin %s data accounts: %s", plugin, reason)
	}
	var records []accountRecord
	if err := json.Unmarshal(raw, &records); err != nil {
		return nil, fmt.Errorf("plugin %s data accounts: %w", plugin, err)
	}
	return records, nil
}

func (a *Accounts) record(plugin, id string) (accountRecord, error) {
	records, err := a.Records(plugin)
	if err != nil {
		return accountRecord{}, err
	}
	for _, record := range records {
		if record.ID == id {
			return record, nil
		}
	}
	return accountRecord{}, fmt.Errorf("account %s is not defined", id)
}

func (a *Accounts) refuseRunning(plugin string, record accountRecord) error {
	if _, running := a.logins[plugin][record.ID]; running {
		return fmt.Errorf("the login of account %s is running", record.ID)
	}
	return nil
}

// change stores the records that next makes from the stored records, with the stored records as the base, and reads them again when
// another window stored first. next answers its refusal against the records that stand.
func (a *Accounts) change(plugin string, next func([]accountRecord) ([]accountRecord, error), done func(error)) {
	var attempt func(reads int)
	attempt = func(reads int) {
		if reads == accountChangeReads {
			done(fmt.Errorf("accounts of %s: other writers changed the records %d times", plugin, accountChangeReads))
			return
		}
		unit, err := a.declared(plugin)
		if err != nil {
			done(err)
			return
		}
		records, err := a.Records(plugin)
		if err != nil {
			done(err)
			return
		}
		base, err := json.Marshal(records)
		if err != nil {
			done(err)
			return
		}
		changed, err := next(slices.Clone(records))
		if err != nil {
			done(err)
			return
		}
		value, err := json.Marshal(changed)
		if err != nil {
			done(err)
			return
		}
		err = a.shell.writePluginKey(unit, "accounts", value, base, func(stored bool, err error) {
			if err != nil {
				done(err)
				return
			}
			if !stored {
				attempt(reads + 1)
				return
			}
			a.shell.settingsInputsChanged()
			done(nil)
		})
		if err != nil {
			done(err)
		}
	}
	attempt(0)
}

// homes answers the folder of the homes of plugin in the shared root through accountHomes, which first moves the homes of an earlier
// version that the records name into the shared root (docs/spec/plugins.md#account-homes).
func (a *Accounts) homes(plugin string, answer func(folder string, err error)) {
	records, err := a.Records(plugin)
	if err != nil {
		answer("", err)
		return
	}
	a.shell.calls.Call("accountHomes", map[string]any{"plugin": plugin, "accounts": records}, func(value any, err error) {
		if err != nil {
			answer("", err)
			return
		}
		homes, err := decode[struct {
			Folder string `json:"folder"`
		}](value)
		if err != nil {
			answer("", err)
			return
		}
		a.folders[plugin] = homes.Folder
		answer(homes.Folder, nil)
	})
}

// exitReason is why a run did not exit 0 with a whole output, or "".
func exitReason(reply programReply) string {
	if reply.Code != nil && *reply.Code == 0 && !reply.Truncated.Stdout {
		return ""
	}
	// The last line of the error output names the failure; a program that wrote nothing there adds no text to the reason.
	lines := strings.Split(strings.TrimSpace(reply.Stderr), "\n")
	tail := ""
	if last := lines[len(lines)-1]; last != "" {
		tail = ": " + last
	}
	switch {
	case reply.Code == nil:
		return "ended without an exit status" + tail
	case *reply.Code != 0:
		return fmt.Sprintf("exited with %d%s", *reply.Code, tail)
	}
	return "printed a truncated output"
}

// run runs the account program of the role for record and answers its reply, or nil for a run that ended before its exit. started
// receives the number of the run before it is sent.
func (a *Accounts) run(plugin, role string, record accountRecord, started func(run int), answer func(*programReply, error)) {
	unit, err := a.declared(plugin)
	if err != nil {
		answer(nil, err)
		return
	}
	programs := map[string]string{"status": unit.Accounts.Programs.Status, "login": unit.Accounts.Programs.Login, "logout": unit.Accounts.Programs.Logout}
	name := programs[role]
	send := func(folder string) {
		a.lastRun++
		run := a.lastRun
		started(run)
		request := map[string]any{"plugin": plugin, "programs": unit.Programs, "run": run, "name": name, "args": []string{record.Kind, joinFolder(folder, record.ID)}}
		a.shell.calls.Call("accountRun", request, func(value any, err error) {
			if err != nil {
				answer(nil, err)
				return
			}
			if value == nil {
				answer(nil, nil)
				return
			}
			reply, err := decode[programReply](value)
			if err != nil {
				answer(nil, err)
				return
			}
			if reason := exitReason(reply); reason != "" {
				answer(nil, fmt.Errorf("account %s: %s %s", record.ID, name, reason))
				return
			}
			answer(&reply, nil)
		})
	}
	if folder, ok := a.folders[plugin]; ok {
		send(folder)
		return
	}
	a.homes(plugin, func(folder string, err error) {
		if err != nil {
			answer(nil, err)
			return
		}
		send(folder)
	})
}

// queue runs fn after the queued runs of plugin, so the status and logout runs of a plugin follow one another.
func (a *Accounts) queue(plugin string, fn func(done func())) {
	queue := a.queues[plugin]
	if queue == nil {
		queue = &accountQueue{}
		a.queues[plugin] = queue
	}
	queue.waiting = append(queue.waiting, fn)
	a.next(queue)
}

func (a *Accounts) next(queue *accountQueue) {
	if queue.busy || len(queue.waiting) == 0 {
		return
	}
	fn := queue.waiting[0]
	queue.waiting = queue.waiting[1:]
	queue.busy = true
	fn(func() {
		queue.busy = false
		a.next(queue)
	})
}

// statusReason is why the output of a status program is not {login, source, until, usage}, or "".
func statusReason(stdout string) (accountState, string) {
	var value any
	if err := json.Unmarshal([]byte(stdout), &value); err != nil {
		return accountState{}, "printed no JSON"
	}
	object, ok := members(value, "login", "source", "until", "usage")
	if !ok {
		return accountState{}, "printed no object {login, source, until, usage}"
	}
	if _, isBool := object["login"].(bool); !isBool && object["login"] != nil {
		return accountState{}, "printed a login that is not true, false or null"
	}
	if source, isText := object["source"].(string); object["source"] != nil && (!isText || !accountSource(source)) {
		return accountState{}, fmt.Sprintf("printed a source that is not a text of 1 to %d characters or null", accountSourceMax)
	}
	if until, isText := object["until"].(string); object["until"] != nil && (!isText || !isInstant(until)) {
		return accountState{}, "printed an until that is not an ISO 8601 text or null"
	}
	usage, isList := object["usage"].([]any)
	if !isList {
		return accountState{}, "printed a usage that is not a list"
	}
	for index, item := range usage {
		line, ok := members(item, "label", "used", "resets")
		if !ok {
			return accountState{}, fmt.Sprintf("printed usage %d that is not {label, used, resets}", index)
		}
		if label, isText := line["label"].(string); !isText || !accountText(label) {
			return accountState{}, fmt.Sprintf("printed usage %d with a label that is not 1 to %d characters", index, accountTextMax)
		}
		if used, isNumber := line["used"].(float64); !isNumber || used < 0 || used > 100 {
			return accountState{}, fmt.Sprintf("printed usage %d with a used that is not a number from 0 to 100", index)
		}
		if resets, isText := line["resets"].(string); line["resets"] != nil && (!isText || !isInstant(resets)) {
			return accountState{}, fmt.Sprintf("printed usage %d with a resets that is not an ISO 8601 text or null", index)
		}
	}
	var state accountState
	if err := json.Unmarshal([]byte(stdout), &state); err != nil {
		return accountState{}, "printed no JSON"
	}
	return state, ""
}

// readState runs status for the account id of plugin and keeps what it printed; a failure is shown and keeps the state before.
func (a *Accounts) readState(plugin, id string) {
	a.queue(plugin, func(done func()) {
		record, err := a.record(plugin, id)
		if err != nil {
			done()
			return
		}
		a.run(plugin, "status", record, func(int) {}, func(reply *programReply, err error) {
			defer done()
			if err != nil {
				a.statusFailed(plugin, id, err)
				return
			}
			if reply == nil {
				return
			}
			unit, err := a.declared(plugin)
			if err != nil {
				a.statusFailed(plugin, id, err)
				return
			}
			state, reason := statusReason(reply.Stdout)
			if reason != "" {
				a.statusFailed(plugin, id, fmt.Errorf("account %s: %s %s", record.ID, unit.Accounts.Programs.Status, reason))
				return
			}
			if a.states[plugin] == nil {
				a.states[plugin] = map[string]accountState{}
			}
			a.states[plugin][id] = state
			delete(a.statusErrors[plugin], id)
			a.shell.settingsInputsChanged()
		})
	})
}

// readStates runs status for every account of plugin; a failure of the records is shown.
func (a *Accounts) readStates(plugin string) {
	records, err := a.Records(plugin)
	if err != nil {
		a.fail(plugin, err)
		return
	}
	for _, record := range records {
		a.readState(plugin, record.ID)
	}
}

// fail shows err through the error display with the place settings <plugin>.
func (a *Accounts) fail(plugin string, err error) {
	a.shell.errors.Show("settings "+plugin, err.Error(), "")
	a.shell.settingsInputsChanged()
}

// statusFailed records err as the failure of the last status run of account id, which the account row shows until a status run reads
// its state, and shows it through the error display.
func (a *Accounts) statusFailed(plugin, id string, err error) {
	if a.statusErrors[plugin] == nil {
		a.statusErrors[plugin] = map[string]string{}
	}
	a.statusErrors[plugin][id] = err.Error()
	a.fail(plugin, err)
}

// Add creates or reuses the home of the account id that the person entered in the shared root and appends it to the records, and
// answers its identifier.
func (a *Accounts) Add(plugin, id, kind string, answer func(id string, err error)) {
	unit, err := a.declared(plugin)
	if err == nil {
		err = accountIDError(id)
	}
	if err == nil && !slices.ContainsFunc(unit.Accounts.Kinds, func(declared accountKind) bool { return declared.Value == kind }) {
		err = fmt.Errorf("account kind %s is not declared by %s", kind, plugin)
	}
	var records []accountRecord
	if err == nil {
		records, err = a.Records(plugin)
	}
	if err == nil && slices.ContainsFunc(records, func(record accountRecord) bool { return record.ID == id }) {
		err = errors.New(accountIDUsed)
	}
	if err != nil {
		answer("", err)
		return
	}
	// The host reuses a home of the same kind that another application created, so its login holds at once, and refuses a home of
	// another kind with that kind. A home stays when the store refuses the record, since another application may use it.
	a.shell.calls.Call("accountHomeCreate", map[string]any{"plugin": plugin, "id": id, "kind": kind}, func(_ any, err error) {
		if err != nil {
			answer("", err)
			return
		}
		a.change(plugin, func(stored []accountRecord) ([]accountRecord, error) {
			if slices.ContainsFunc(stored, func(record accountRecord) bool { return record.ID == id }) {
				return nil, errors.New(accountIDUsed)
			}
			return append(stored, accountRecord{ID: id, Kind: kind}), nil
		}, func(err error) {
			if err != nil {
				answer("", err)
				return
			}
			a.shell.accountFinished(plugin)
			a.readState(plugin, id)
			answer(id, nil)
		})
	})
}

// Remove runs the logout program of an account in its home and then removes its record; a logout that fails keeps the record. The
// home stays, because another application may still use it (docs/spec/plugins.md#account-homes).
func (a *Accounts) Remove(plugin, id string, answer func(error)) {
	record, err := a.record(plugin, id)
	if err == nil {
		err = a.refuseRunning(plugin, record)
	}
	if err != nil {
		answer(err)
		return
	}
	a.queue(plugin, func(done func()) {
		a.run(plugin, "logout", record, func(int) {}, func(_ *programReply, err error) {
			done()
			if err != nil {
				answer(err)
				return
			}
			a.change(plugin, func(stored []accountRecord) ([]accountRecord, error) {
				if !slices.ContainsFunc(stored, func(item accountRecord) bool { return item.ID == id }) {
					return nil, fmt.Errorf("account %s is not defined", id)
				}
				return slices.DeleteFunc(stored, func(item accountRecord) bool { return item.ID == id }), nil
			}, func(err error) {
				if err != nil {
					answer(err)
					return
				}
				delete(a.states[plugin], id)
				delete(a.statusErrors[plugin], id)
				a.shell.settingsInputsChanged()
				answer(nil)
			})
		})
	})
}

// Login runs the login program of an account and answers when it ends; a cancelled login answers without an error.
func (a *Accounts) Login(plugin, id string, answer func(error)) {
	record, err := a.record(plugin, id)
	if err == nil {
		err = a.refuseRunning(plugin, record)
	}
	if err != nil {
		answer(err)
		return
	}
	if a.logins[plugin] == nil {
		a.logins[plugin] = map[string]int{}
	}
	a.run(plugin, "login", record, func(run int) {
		a.logins[plugin][id] = run
		a.shell.settingsInputsChanged()
	}, func(reply *programReply, err error) {
		delete(a.logins[plugin], id)
		a.shell.settingsInputsChanged()
		if err == nil && reply != nil {
			a.readState(plugin, id)
		}
		answer(err)
	})
}

// LoginCancel ends the login that runs for an account.
func (a *Accounts) LoginCancel(plugin, id string, answer func(error)) {
	record, err := a.record(plugin, id)
	if err != nil {
		answer(err)
		return
	}
	run, running := a.logins[plugin][id]
	if !running {
		answer(fmt.Errorf("no login of account %s is running", record.ID))
		return
	}
	a.shell.calls.Call("accountRunCancel", map[string]any{"plugin": plugin, "run": run}, func(_ any, err error) { answer(err) })
}

// Logout runs the logout program of an account after the queued runs of its plugin.
func (a *Accounts) Logout(plugin, id string, answer func(error)) {
	record, err := a.record(plugin, id)
	if err == nil {
		err = a.refuseRunning(plugin, record)
	}
	if err != nil {
		answer(err)
		return
	}
	a.queue(plugin, func(done func()) {
		a.run(plugin, "logout", record, func(int) {}, func(_ *programReply, err error) {
			done()
			if err == nil {
				a.readState(plugin, id)
			}
			answer(err)
		})
	})
}

// List returns the accounts of plugin in the order in which they were added, with the state of their last status run and whether their login
// runs.
func (a *Accounts) List(plugin string) ([]AccountView, error) {
	records, err := a.Records(plugin)
	if err != nil {
		return nil, err
	}
	views := make([]AccountView, len(records))
	for i, record := range records {
		state, ok := a.states[plugin][record.ID]
		if !ok {
			state = accountState{Usage: []accountUsage{}}
		}
		_, running := a.logins[plugin][record.ID]
		var failure *string
		if text, ok := a.statusErrors[plugin][record.ID]; ok {
			failure = &text
		}
		views[i] = AccountView{ID: record.ID, Kind: record.Kind, Login: state.Login, Source: state.Source, Until: state.Until, Usage: state.Usage, Running: running, Error: failure}
	}
	return views, nil
}

// Show records the plugins whose accounts the settings tab shows; a plugin with accounts that appears reads them.
func (a *Accounts) Show(plugins []string) {
	var appeared []string
	for _, plugin := range plugins {
		if !slices.Contains(a.shown, plugin) {
			appeared = append(appeared, plugin)
		}
	}
	a.shown = plugins
	for _, plugin := range appeared {
		if a.Declares(plugin) {
			a.readStates(plugin)
		}
	}
}

// Event reads the accounts of the shown plugins again when the window becomes the key window.
func (a *Accounts) Event() {
	for _, plugin := range a.shown {
		if a.Declares(plugin) {
			a.readStates(plugin)
		}
	}
}

// Status returns the value of core.accounts: one entry for each shown plugin that declares accounts, in the order of the plugin ids,
// and nil while no plugin shows. A record of another form is shown through the error display, and the entry holds no account.
func (a *Accounts) Status() any {
	if len(a.shown) == 0 {
		return nil
	}
	var plugins []string
	for _, plugin := range a.shown {
		if a.Declares(plugin) {
			plugins = append(plugins, plugin)
		}
	}
	sort.Strings(plugins)
	entries := make([]PluginAccounts, 0, len(plugins))
	for _, plugin := range plugins {
		views, err := a.List(plugin)
		if err != nil {
			a.fail(plugin, err)
			views = []AccountView{}
		}
		entries = append(entries, PluginAccounts{Plugin: plugin, Accounts: views})
	}
	return AccountsStatus{Plugins: entries}
}

// accountParams are the parameters of the account commands.
type accountParams struct {
	Plugin string `json:"plugin"`
	ID     string `json:"id"`
	Kind   string `json:"kind"`
}

// registerAccounts adds the status and the commands of the accounts.
func (s *Shell) registerAccounts() {
	s.registry.Status("core.accounts", s.accounts.Status)
	wrap := func(plugin string, err error) error {
		if err == nil {
			return nil
		}
		return &accountError{plugin: plugin, err: err}
	}
	later(s, "core.accounts.add", func(value accountParams, answer func(any, error)) {
		s.accounts.Add(value.Plugin, value.ID, value.Kind, func(id string, err error) {
			if err != nil {
				answer(nil, wrap(value.Plugin, err))
				return
			}
			answer(map[string]string{"id": id}, nil)
		})
	})
	done := func(plugin string, answer func(any, error)) func(error) {
		return func(err error) { answer(nil, wrap(plugin, err)) }
	}
	later(s, "core.accounts.remove", func(value accountParams, answer func(any, error)) {
		s.accounts.Remove(value.Plugin, value.ID, done(value.Plugin, answer))
	})
	later(s, "core.accounts.login", func(value accountParams, answer func(any, error)) {
		s.accounts.Login(value.Plugin, value.ID, done(value.Plugin, answer))
	})
	later(s, "core.accounts.login-cancel", func(value accountParams, answer func(any, error)) {
		s.accounts.LoginCancel(value.Plugin, value.ID, done(value.Plugin, answer))
	})
	later(s, "core.accounts.logout", func(value accountParams, answer func(any, error)) {
		s.accounts.Logout(value.Plugin, value.ID, done(value.Plugin, answer))
	})
}

// pressFailed shows the failure of the command of a pressed element: the failure of an account command with the place settings
// <plugin> (docs/spec/plugins.md#accounts), and any other failure with the place of the workbench.
func (s *Shell) pressFailed(err error) {
	var account *accountError
	if errors.As(err, &account) {
		s.accounts.fail(account.plugin, account.err)
		return
	}
	s.fail(err)
}
