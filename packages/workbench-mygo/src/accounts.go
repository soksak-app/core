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
	// Providers are the custom providers of the accounts, which the manifest reader checked (docs/spec/plugins.md#custom-providers).
	Providers []accountProvider `json:"providers"`
}

// accountProvider is a declared custom provider: it runs the CLI of the kind Interface against the gateway at Base with the key of the
// account, and Models is the first model mapping of a new account of it (docs/spec/plugins.md#custom-providers).
type accountProvider struct {
	ID        string         `json:"id"`
	Label     string         `json:"label"`
	Interface string         `json:"interface"`
	Base      string         `json:"base"`
	Models    []accountModel `json:"models"`
}

// accountModel is a row of the model mapping of an account of a custom provider: the alias of the CLI and the model of the gateway that
// it names (docs/spec/plugins.md#model-mapping).
type accountModel struct {
	Alias string `json:"alias"`
	Model string `json:"model"`
}

// The error texts of a row of a model mapping (docs/spec/plugins.md#model-mapping), and the text of an alias with white space, which the
// page gives the same row (packages/workbench/accounts.js).
const (
	modelAliasEmpty  = "별칭을 입력한다."
	modelAliasUsed   = "이미 있는 별칭이다."
	modelAliasClaude = "opus, sonnet, haiku, fast 중 하나다."
	modelAliasSpace  = "별칭에 공백을 쓸 수 없다."
	modelNameEmpty   = "모델을 입력한다."
)

// claudeAliases are the aliases of a model mapping of the interface claude, in the order of the alias select.
var claudeAliases = []string{"opus", "sonnet", "haiku", "fast"}

// modelWord tells whether text is a non-empty text without white space, the form of a model and of a codex alias.
var modelWord = regexp.MustCompile(`^\S+$`)

// modelErrors returns the error text of each row of models of the interface cli, "" for a row without one, in the order of the checks of
// modelErrors in packages/workbench/accounts.js: an empty alias, an alias of an earlier row, a claude alias outside the four, an alias
// with white space, and a model that is empty or holds white space.
func modelErrors(models []accountModel, cli string) []string {
	seen := map[string]bool{}
	errors := make([]string, len(models))
	for index, row := range models {
		switch {
		case row.Alias == "":
			errors[index] = modelAliasEmpty
		case seen[row.Alias]:
			errors[index] = modelAliasUsed
		case cli == "claude" && !slices.Contains(claudeAliases, row.Alias):
			errors[index] = modelAliasClaude
		case !modelWord.MatchString(row.Alias):
			errors[index] = modelAliasSpace
		case !modelWord.MatchString(row.Model):
			errors[index] = modelNameEmpty
		}
		seen[row.Alias] = true
	}
	return errors
}

// The refusal of an identifier outside the form and of an identifier that an account or a home holds (docs/spec/settings.md#controls).
const (
	accountIDForm = "소문자, 숫자, _ - 만 쓸 수 있다."
	accountIDUsed = "이미 있는 식별자다."
)

// accountRecord is a stored account. Models is the model mapping of an account of a custom provider, and nil for an account of a kind,
// which has no member models (docs/spec/plugins.md#accounts).
type accountRecord struct {
	ID     string          `json:"id"`
	Kind   string          `json:"kind"`
	Models *[]accountModel `json:"models,omitempty"`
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
	ID   string `json:"id"`
	Kind string `json:"kind"`
	// Provider is the custom provider of the account, Key its key state set or unset, nil before its first read and for an account of a
	// kind, and Models its mapping with the error of each row, nil for an account of a kind (docs/spec/plugins.md#accounts).
	Provider *string            `json:"provider"`
	Key      *string            `json:"key"`
	Models   *[]AccountModelRow `json:"models"`
	Login    *bool              `json:"login"`
	Source   *string            `json:"source"`
	Until    *string            `json:"until"`
	Usage    []accountUsage     `json:"usage"`
	Running  bool               `json:"running"`
	// Error is the text of the failure of the last status run, or nil after a run that read the state (docs/spec/plugins.md#accounts).
	Error *string `json:"error"`
}

// AccountModelRow is a row of the model mapping of the core.accounts status, with its error text or nil.
type AccountModelRow struct {
	Alias string  `json:"alias"`
	Model string  `json:"model"`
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
	// keys holds the key state of each account of a custom provider that accountKeyGet or a key command read, plugin → id → set or
	// unset; the value of the key is never kept (docs/spec/plugins.md#custom-providers).
	keys    map[string]map[string]string
	lastRun int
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
	accounts := &Accounts{shell: shell, states: map[string]map[string]accountState{}, logins: map[string]map[string]int{},
		queues: map[string]*accountQueue{}, folders: map[string]string{}, statusErrors: map[string]map[string]string{}}
	accounts.keys = map[string]map[string]string{}
	return accounts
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

// isModelRow tells whether item is a row {alias, model} of two texts.
func isModelRow(item any) bool {
	row, ok := members(item, "alias", "model")
	if !ok {
		return false
	}
	_, alias := row["alias"].(string)
	_, model := row["model"].(string)
	return alias && model
}

// recordsReason is why the stored records are not the current form, or "": an account of a custom provider is {id, kind, models} with a
// list of rows {alias, model}, and an account of a kind is {id, kind}, as recordsReason of packages/workbench/accounts.js gives them.
func recordsReason(value any, kinds []accountKind, providers []accountProvider) string {
	list, ok := value.([]any)
	if !ok {
		return "must be an array of {id, kind}"
	}
	ids := map[string]bool{}
	for index, item := range list {
		object, _ := item.(map[string]any)     // silent: a record that is not an object names no provider, and members refuses it below.
		kindText, _ := object["kind"].(string) // silent: a kind that is not a text names no provider.
		provided := slices.ContainsFunc(providers, func(provider accountProvider) bool { return provider.ID == kindText })
		var record map[string]any
		if provided {
			if record, ok = members(item, "id", "kind", "models"); !ok {
				return fmt.Sprintf("record %d must be {id, kind, models}", index)
			}
			rows, isList := record["models"].([]any)
			if !isList || slices.ContainsFunc(rows, func(row any) bool { return !isModelRow(row) }) {
				return fmt.Sprintf("record %d models must be a list of {alias, model}", index)
			}
		} else if record, ok = members(item, "id", "kind"); !ok {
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
		if !provided && (!isKind || !slices.ContainsFunc(kinds, func(declared accountKind) bool { return declared.Value == kind })) {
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
	if reason := recordsReason(value, unit.Accounts.Kinds, unit.Accounts.Providers); reason != "" {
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

// providerOf returns the declared custom provider of record, or nil for an account of a kind.
func (a *Accounts) providerOf(plugin string, record accountRecord) *accountProvider {
	unit, err := a.declared(plugin)
	if err != nil {
		return nil
	}
	for index := range unit.Accounts.Providers {
		if unit.Accounts.Providers[index].ID == record.Kind {
			return &unit.Accounts.Providers[index]
		}
	}
	return nil
}

// The refusals of a key command and of a model command for an account of a kind (docs/spec/plugins.md#accounts).
func noKey(id string) error    { return fmt.Errorf("account %s has no key, it logs in", id) }
func noModels(id string) error { return fmt.Errorf("account %s has no model mapping", id) }

// provided returns the record of id, which must be an account of a custom provider; an account of a kind is refused with refusal.
func (a *Accounts) provided(plugin, id string, refusal func(id string) error) (accountRecord, error) {
	record, err := a.record(plugin, id)
	if err != nil {
		return accountRecord{}, err
	}
	if a.providerOf(plugin, record) == nil {
		return accountRecord{}, refusal(id)
	}
	return record, nil
}

// keyState records the key state of the account id of plugin, set when found.
func (a *Accounts) keyState(plugin, id string, found bool) {
	if a.keys[plugin] == nil {
		a.keys[plugin] = map[string]string{}
	}
	a.keys[plugin][id] = "unset"
	if found {
		a.keys[plugin][id] = "set"
	}
	a.shell.settingsInputsChanged()
}

// storedKey reads the key of the account id of plugin with accountKeyGet and answers its value and whether it is stored; the value goes
// only to the caller, which sends it to the sidecar of a session, and the window keeps only the key state.
func (a *Accounts) storedKey(plugin, id string, answer func(value string, found bool, err error)) {
	a.shell.calls.Call("accountKeyGet", map[string]any{"plugin": plugin, "id": id}, func(value any, err error) {
		if err != nil {
			answer("", false, err)
			return
		}
		stored, err := decode[struct {
			Found bool   `json:"found"`
			Value string `json:"value"`
		}](value)
		if err != nil {
			answer("", false, err)
			return
		}
		a.keyState(plugin, id, stored.Found)
		answer(stored.Value, stored.Found, nil)
	})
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
		// An account of a custom provider has no login: its state is whether its key is stored, and no account program runs for it
		// (docs/spec/plugins.md#custom-providers).
		if a.providerOf(plugin, record) != nil {
			a.storedKey(plugin, id, func(_ string, _ bool, err error) {
				defer done()
				if err != nil {
					a.statusFailed(plugin, id, err)
					return
				}
				delete(a.statusErrors[plugin], id)
			})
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
// answers its identifier. An account of a custom provider takes a copy of the models of its provider, and its home is of the kind of the
// provider id; when key is not nil the add stores the key with accountKeySet after the record, so the record never holds it, and a key
// for a kind is refused (docs/spec/plugins.md#accounts, docs/spec/plugins.md#account-homes).
func (a *Accounts) Add(plugin, id, kind string, key *string, answer func(id string, err error)) {
	unit, err := a.declared(plugin)
	if err == nil {
		err = accountIDError(id)
	}
	var provider *accountProvider
	if err == nil {
		provider = a.providerOf(plugin, accountRecord{Kind: kind})
	}
	if err == nil && provider == nil && !slices.ContainsFunc(unit.Accounts.Kinds, func(declared accountKind) bool { return declared.Value == kind }) {
		err = fmt.Errorf("account kind %s is not declared by %s", kind, plugin)
	}
	if err == nil && provider == nil && key != nil {
		err = fmt.Errorf("account kind %s takes no key", kind)
	}
	if err == nil && key != nil && *key == "" {
		err = fmt.Errorf("the key of account %s is empty", id)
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
			if provider == nil {
				return append(stored, accountRecord{ID: id, Kind: kind}), nil
			}
			// default: a provider without models gives its accounts an empty mapping.
			models := append([]accountModel{}, provider.Models...)
			return append(stored, accountRecord{ID: id, Kind: kind, Models: &models}), nil
		}, func(err error) {
			if err != nil {
				answer("", err)
				return
			}
			finish := func() {
				a.shell.accountFinished(plugin)
				a.readState(plugin, id)
				answer(id, nil)
			}
			if key == nil {
				finish()
				return
			}
			// The key is stored after the record, so a key never stands without its account.
			a.shell.calls.Call("accountKeySet", map[string]any{"plugin": plugin, "id": id, "value": *key}, func(_ any, err error) {
				if err != nil {
					answer("", err)
					return
				}
				finish()
			})
		})
	})
}

// Remove runs the logout program of an account in its home and then removes its record; a logout that fails keeps the record. The
// home stays, because another application may still use it (docs/spec/plugins.md#account-homes). An account of a custom provider has no
// login: its remove runs no program, removes the record and then deletes its key with accountKeyDelete
// (docs/spec/plugins.md#custom-providers).
func (a *Accounts) Remove(plugin, id string, answer func(error)) {
	record, err := a.record(plugin, id)
	if err == nil {
		err = a.refuseRunning(plugin, record)
	}
	if err != nil {
		answer(err)
		return
	}
	provided := a.providerOf(plugin, record) != nil
	removeRecord := func() {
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
			if !provided {
				a.shell.settingsInputsChanged()
				answer(nil)
				return
			}
			a.shell.calls.Call("accountKeyDelete", map[string]any{"plugin": plugin, "id": id}, func(_ any, err error) {
				delete(a.keys[plugin], id)
				a.shell.settingsInputsChanged()
				answer(err)
			})
		})
	}
	if provided {
		removeRecord()
		return
	}
	a.queue(plugin, func(done func()) {
		a.run(plugin, "logout", record, func(int) {}, func(_ *programReply, err error) {
			done()
			if err != nil {
				answer(err)
				return
			}
			removeRecord()
		})
	})
}

// refuseProvided refuses a login or a logout of an account of a custom provider, which has no login, with the text of the page.
func (a *Accounts) refuseProvided(plugin string, record accountRecord) error {
	if a.providerOf(plugin, record) != nil {
		return fmt.Errorf("account %s has no login, it holds a key", record.ID)
	}
	return nil
}

// Login runs the login program of an account and answers when it ends; a cancelled login answers without an error.
func (a *Accounts) Login(plugin, id string, answer func(error)) {
	record, err := a.record(plugin, id)
	if err == nil {
		err = a.refuseProvided(plugin, record)
	}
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
		err = a.refuseProvided(plugin, record)
	}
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

// KeySet stores the key of an account of a custom provider with accountKeySet; an empty value is refused before the keychain.
func (a *Accounts) KeySet(plugin, id, value string, answer func(error)) {
	_, err := a.provided(plugin, id, noKey)
	if err == nil && value == "" {
		err = fmt.Errorf("the key of account %s is empty", id)
	}
	if err != nil {
		answer(err)
		return
	}
	a.shell.calls.Call("accountKeySet", map[string]any{"plugin": plugin, "id": id, "value": value}, func(_ any, err error) {
		if err == nil {
			a.keyState(plugin, id, true)
		}
		answer(err)
	})
}

// KeyClear deletes the key of an account of a custom provider with accountKeyDelete.
func (a *Accounts) KeyClear(plugin, id string, answer func(error)) {
	if _, err := a.provided(plugin, id, noKey); err != nil {
		answer(err)
		return
	}
	a.shell.calls.Call("accountKeyDelete", map[string]any{"plugin": plugin, "id": id}, func(_ any, err error) {
		if err == nil {
			a.keyState(plugin, id, false)
		}
		answer(err)
	})
}

// changeModels changes the model mapping of the account id of plugin with next, which answers its refusal against the rows that stand;
// the change takes the stored records as its base, as every account command does (docs/spec/plugins.md#model-mapping).
func (a *Accounts) changeModels(plugin, id string, next func(models []accountModel) ([]accountModel, error), answer func(error)) {
	if _, err := a.provided(plugin, id, noModels); err != nil {
		answer(err)
		return
	}
	a.change(plugin, func(stored []accountRecord) ([]accountRecord, error) {
		for index, record := range stored {
			if record.ID != id {
				continue
			}
			if record.Models == nil {
				return nil, noModels(id)
			}
			models, err := next(slices.Clone(*record.Models))
			if err != nil {
				return nil, err
			}
			stored[index].Models = &models
			return stored, nil
		}
		return nil, fmt.Errorf("account %s is not defined", id)
	}, answer)
}

// modelRow checks that row, counted from 1, is a row of models of the account id.
func modelRow(id string, models []accountModel, row int) error {
	if row < 1 || row > len(models) {
		return fmt.Errorf("account %s has no models row %d", id, row)
	}
	return nil
}

// ModelAdd appends the empty row {alias: "", model: ""} to the model mapping of an account of a custom provider.
func (a *Accounts) ModelAdd(plugin, id string, answer func(error)) {
	a.changeModels(plugin, id, func(models []accountModel) ([]accountModel, error) {
		return append(models, accountModel{}), nil
	}, answer)
}

// ModelSet replaces the row number row, counted from 1, of the model mapping of an account of a custom provider.
func (a *Accounts) ModelSet(plugin, id string, row int, alias, model string, answer func(error)) {
	a.changeModels(plugin, id, func(models []accountModel) ([]accountModel, error) {
		if err := modelRow(id, models, row); err != nil {
			return nil, err
		}
		models[row-1] = accountModel{Alias: alias, Model: model}
		return models, nil
	}, answer)
}

// ModelRemove removes the row number row, counted from 1, of the model mapping of an account of a custom provider.
func (a *Accounts) ModelRemove(plugin, id string, row int, answer func(error)) {
	a.changeModels(plugin, id, func(models []accountModel) ([]accountModel, error) {
		if err := modelRow(id, models, row); err != nil {
			return nil, err
		}
		return slices.Delete(models, row-1, row), nil
	}, answer)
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
		// An account of a kind has no provider, no key and no mapping; an account of a provider has no key state before its first read.
		if provider := a.providerOf(plugin, record); provider != nil {
			views[i].Provider = &provider.ID
			if key, read := a.keys[plugin][record.ID]; read {
				views[i].Key = &key
			}
			// default: a record of a provider holds models, which recordsReason checked.
			models := []accountModel{}
			if record.Models != nil {
				models = *record.Models
			}
			errors := modelErrors(models, provider.Interface)
			rows := make([]AccountModelRow, len(models))
			for at, row := range models {
				rows[at] = AccountModelRow{Alias: row.Alias, Model: row.Model}
				if errors[at] != "" {
					rows[at].Error = &errors[at]
				}
			}
			views[i].Models = &rows
		}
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

// accountParams are the parameters of the account commands. Key is the key of an add and Value the key of key-set, both secret
// parameters; Row, Alias and Model are the members of the model commands.
type accountParams struct {
	Plugin string  `json:"plugin"`
	ID     string  `json:"id"`
	Kind   string  `json:"kind"`
	Key    *string `json:"key"`
	Value  string  `json:"value"`
	Row    int     `json:"row"`
	Alias  string  `json:"alias"`
	Model  string  `json:"model"`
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
		s.accounts.Add(value.Plugin, value.ID, value.Kind, value.Key, func(id string, err error) {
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
	later(s, "core.accounts.key-set", func(value accountParams, answer func(any, error)) {
		s.accounts.KeySet(value.Plugin, value.ID, value.Value, done(value.Plugin, answer))
	})
	later(s, "core.accounts.key-clear", func(value accountParams, answer func(any, error)) {
		s.accounts.KeyClear(value.Plugin, value.ID, done(value.Plugin, answer))
	})
	later(s, "core.accounts.model-add", func(value accountParams, answer func(any, error)) {
		s.accounts.ModelAdd(value.Plugin, value.ID, done(value.Plugin, answer))
	})
	later(s, "core.accounts.model-set", func(value accountParams, answer func(any, error)) {
		s.accounts.ModelSet(value.Plugin, value.ID, value.Row, value.Alias, value.Model, done(value.Plugin, answer))
	})
	later(s, "core.accounts.model-remove", func(value accountParams, answer func(any, error)) {
		s.accounts.ModelRemove(value.Plugin, value.ID, value.Row, done(value.Plugin, answer))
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
