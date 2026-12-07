package workbench

import (
	"encoding/json"
	"errors"
	"slices"
	"strings"
	"testing"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// secretShell returns a shell whose settings declare the secret setting token of plugin tty, consumed by plugin db. The host calls of
// the shell answer from keychain, a map of the items of the keychain by plugin and key, as the secret host calls of the host do; the
// surface sur-db belongs to plugin db and the surface sur-tty to plugin tty.
func secretShell(t *testing.T, keychain map[string]string) *Shell {
	t.Helper()
	return secretShellCalling(t, keychainCall(keychain))
}

// secretShellCalling returns the shell of secretShell whose secret host calls run call.
func secretShellCalling(t *testing.T, call secretCall) *Shell {
	t.Helper()
	store, err := NewSettingsStore(nil, nil)
	if err != nil {
		t.Fatalf("the settings store is refused: %v", err)
	}
	store.Definitions = []SettingDefinition{{Key: "tty.token", Plugin: "tty", Type: "secret", Consumer: "db"}}
	declared := &Declarations{
		Commands: map[string]bool{"core.settings.secret.set": true, "core.settings.secret.clear": true, "core.settings.secret.read": true},
		Statuses: map[string]bool{"core.settings.secret": true},
		params: map[string]json.RawMessage{
			"core.settings.secret.set":   json.RawMessage(`{"type":"object","properties":{"plugin":{"type":"string"},"key":{"type":"string"},"value":{"type":"string"}}}`),
			"core.settings.secret.clear": json.RawMessage(`{"type":"object","properties":{"plugin":{"type":"string"},"key":{"type":"string"}}}`),
			"core.settings.secret.read":  json.RawMessage(`{"type":"object","properties":{"plugin":{"type":"string"},"key":{"type":"string"}}}`),
		},
	}
	s := &Shell{settings: store, registry: NewRegistry(declared)}
	s.surfaces.held = map[string]*heldSurface{
		"sur-db":  {tab: layout.Tab{Plugin: "db"}},
		"sur-tty": {tab: layout.Tab{Plugin: "tty"}},
	}
	s.registerSecretCommands(call)
	return s
}

// keychainCall answers the secret host calls from keychain, a map of the items of the keychain by plugin and key.
func keychainCall(keychain map[string]string) secretCall {
	return func(name string, argument any, answer func(value any, err error)) {
		raw, err := json.Marshal(argument)
		if err != nil {
			answer(nil, err)
			return
		}
		var item struct {
			Plugin string `json:"plugin"`
			Key    string `json:"key"`
			Value  string `json:"value"`
		}
		if err := json.Unmarshal(raw, &item); err != nil {
			answer(nil, err)
			return
		}
		account := item.Plugin + "." + item.Key
		switch name {
		case "secretSet":
			keychain[account] = item.Value
			answer(nil, nil)
		case "secretDelete":
			delete(keychain, account)
			answer(nil, nil)
		case "secretGet":
			value, found := keychain[account]
			answer(map[string]any{"found": found, "value": value}, nil)
		default:
			answer(nil, nil)
		}
	}
}

// runSecret runs the command name on surface, and returns its value or its error.
func runSecret(t *testing.T, s *Shell, name, surface, params string) (any, error) {
	t.Helper()
	var value any
	var failure error
	answered := false
	s.registry.RunLaterOn(name, json.RawMessage(params), surface, func(v any, err error) {
		value, failure, answered = v, err, true
	})
	if !answered {
		t.Fatalf("%s did not answer", name)
	}
	return value, failure
}

// The set and clear commands write and remove the keychain item of the plugin and key, and the status core.settings.secret reports each
// key as set or unset (docs/spec/settings.md#secret-settings).
func TestSecretSetAndClearWriteAndRemoveTheItemAndReportItsState(t *testing.T) {
	keychain := map[string]string{}
	s := secretShell(t, keychain)
	if _, err := runSecret(t, s, "core.settings.secret.set", "sur-tty", `{"plugin":"tty","key":"token","value":"s3cret"}`); err != nil {
		t.Fatalf("set is refused: %v", err)
	}
	if keychain["tty.token"] != "s3cret" {
		t.Fatalf("set stored %q; want the typed value", keychain["tty.token"])
	}
	if got := statusOf(t, s, "tty.token"); got != "set" {
		t.Fatalf("status after set is %q; want set", got)
	}
	if _, err := runSecret(t, s, "core.settings.secret.clear", "sur-tty", `{"plugin":"tty","key":"token"}`); err != nil {
		t.Fatalf("clear is refused: %v", err)
	}
	if _, ok := keychain["tty.token"]; ok {
		t.Fatalf("clear left the keychain item in place")
	}
	if got := statusOf(t, s, "tty.token"); got != "unset" {
		t.Fatalf("status after clear is %q; want unset", got)
	}
}

// The read command returns the value to the plugin named by the consumer of the setting, and refuses any other caller by name.
func TestSecretReadReturnsTheValueToTheConsumerOnly(t *testing.T) {
	s := secretShell(t, map[string]string{"tty.token": "s3cret"})
	value, err := runSecret(t, s, "core.settings.secret.read", "sur-db", `{"plugin":"tty","key":"token"}`)
	if err != nil {
		t.Fatalf("read by the consumer is refused: %v", err)
	}
	if got := value.(map[string]any)["value"]; got != "s3cret" {
		t.Fatalf("read returned %v; want the stored value", got)
	}
	_, err = runSecret(t, s, "core.settings.secret.read", "sur-tty", `{"plugin":"tty","key":"token"}`)
	if err == nil || err.Error() != "secret tty.token is read by db only" {
		t.Fatalf("read by another plugin returned %v; want the refusal secret tty.token is read by db only", err)
	}
}

// A read of a key with no stored value returns no value and is not an error.
func TestSecretReadOfAnUnsetKeyReturnsNoValue(t *testing.T) {
	s := secretShell(t, map[string]string{})
	value, err := runSecret(t, s, "core.settings.secret.read", "sur-db", `{"plugin":"tty","key":"token"}`)
	if err != nil {
		t.Fatalf("read of an unset key is refused: %v", err)
	}
	if got := value.(map[string]any)["value"]; got != nil {
		t.Fatalf("read of an unset key returned %v; want no value", got)
	}
}

// A key that the settings do not declare as a secret is refused before the keychain is called.
func TestSecretCommandsRefuseAKeyThatIsNotASecretSetting(t *testing.T) {
	keychain := map[string]string{}
	s := secretShell(t, keychain)
	_, err := runSecret(t, s, "core.settings.secret.set", "sur-tty", `{"plugin":"tty","key":"other","value":"x"}`)
	if err == nil || !strings.Contains(err.Error(), "secret tty.other is not a declared secret setting") {
		t.Fatalf("set of an undeclared key returned %v; want the refusal", err)
	}
	if len(keychain) != 0 {
		t.Fatalf("set of an undeclared key reached the keychain: %v", keychain)
	}
}

// The declaration reader keeps a secret Text item as the secret type with its consumer, and refuses one without a consumer by name.
func TestSecretTextItemKeepsItsConsumer(t *testing.T) {
	definition, err := lowerDeclaredItem("tty", DeclaredItem{Component: "Text", Key: "token", Kind: "secret", Consumer: "db"})
	if err != nil {
		t.Fatalf("the secret item is refused: %v", err)
	}
	if definition.Type != "secret" || definition.Consumer != "db" {
		t.Fatalf("the secret item lowered to type %q consumer %q; want secret and db", definition.Type, definition.Consumer)
	}
	if _, err := lowerDeclaredItem("tty", DeclaredItem{Component: "Text", Key: "token", Kind: "secret"}); err == nil ||
		!strings.Contains(err.Error(), "consumer") {
		t.Fatalf("a secret item without a consumer returned %v; want a refusal that names the consumer", err)
	}
}

// statusOf reads the status core.settings.secret and returns the state of the key.
func statusOf(t *testing.T, s *Shell, key string) string {
	t.Helper()
	value, err := s.registry.Read("core.settings.secret")
	if err != nil {
		t.Fatalf("status core.settings.secret is refused: %v", err)
	}
	state := value.(map[string]string)[key]
	return state
}

// Opening the settings page reads each declared secret key from the keychain, so a key that no command touched reports its stored
// state (docs/spec/settings.md#secret-settings).
func TestOpeningTheSettingsReadsTheStoredStateOfEachSecretKey(t *testing.T) {
	s := secretShell(t, map[string]string{"tty.token": "s3cret"})
	s.errors = NewShownErrors(func(string) {})
	s.options = ShellOptions{Invalidate: func() {}}
	s.loadSecretStates()
	if got := statusOf(t, s, "tty.token"); got != "set" {
		t.Fatalf("status of an untouched key with a stored value is %q; want set", got)
	}
}

// A platform without a keychain answers each keychain call with the refusal `not implemented on <os>`. Once a call answered it, every
// secret row draws its field and both buttons disabled, and its description line shows the refusal in place of the declared description
// (docs/spec/settings.md#secret-settings).
func TestASecretRowIsDisabledWithTheRefusalOfAPlatformWithoutAKeychain(t *testing.T) {
	refused := false
	keychain := keychainCall(map[string]string{})
	s := secretShellCalling(t, func(name string, argument any, answer func(value any, err error)) {
		if refused {
			answer(nil, errors.New("not implemented on linux"))
			return
		}
		keychain(name, argument, answer)
	})
	item := DeclaredItem{Component: "Text", Key: "token", Kind: "secret", Label: "토큰", Description: "API 토큰."}
	row := func() settingsRow {
		t.Helper()
		b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
		row, err := s.secretRow(b, item, "tty")
		if err != nil {
			t.Fatal(err)
		}
		return row
	}
	disabled := func(row settingsRow) []bool {
		var states []bool
		for _, control := range row.controls {
			states = append(states, control.Disabled)
		}
		return states
	}
	if shown := row(); shown.disabled || shown.description != "API 토큰." || slices.Contains(disabled(shown), true) {
		t.Fatalf("the row before a refusal is disabled %v with the description %q and the disabled controls %v", shown.disabled, shown.description, disabled(shown))
	}
	refused = true
	if _, err := runSecret(t, s, "core.settings.secret.set", "", `{"plugin":"tty","key":"token","value":"x"}`); err == nil || err.Error() != "secret tty.token: not implemented on linux" {
		t.Fatalf("the set on a platform without a keychain returned %v", err)
	}
	shown := row()
	if !shown.disabled || shown.description != "not implemented on linux" || !slices.Equal(disabled(shown), []bool{true, true, true}) {
		t.Fatalf("the row after the refusal is disabled %v with the description %q and the disabled controls %v", shown.disabled, shown.description, disabled(shown))
	}
}

// A secret item with dependsOn follows the rule of every dependent item: it is the sub row under its switch, a key of the same plugin,
// and its field and both buttons take no press while the switch is off (docs/spec/settings.md#dependency-and-validation-rules).
func TestADependentSecretRowIsTheSubRowOfItsSwitchAndIsDisabledWhileTheSwitchIsOff(t *testing.T) {
	s := secretShell(t, map[string]string{})
	item := DeclaredItem{Component: "Text", Key: "token", Kind: "secret", Label: "토큰", DependsOn: "remote"}
	row := func() settingsRow {
		t.Helper()
		b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
		row, err := s.secretRow(b, item, "tty")
		if err != nil {
			t.Fatal(err)
		}
		return row
	}
	disabled := func(row settingsRow) []bool {
		var states []bool
		for _, control := range row.controls {
			states = append(states, control.Disabled)
		}
		return states
	}
	s.settings.common["tty.remote"] = false
	if shown := row(); !shown.indent || !shown.disabled || !slices.Equal(disabled(shown), []bool{true, true, true}) {
		t.Fatalf("the row under an off switch is indented %v and disabled %v with the disabled controls %v", shown.indent, shown.disabled, disabled(shown))
	}
	s.settings.common["tty.remote"] = true
	if shown := row(); !shown.indent || shown.disabled || slices.Contains(disabled(shown), true) {
		t.Fatalf("the row under an on switch is indented %v and disabled %v with the disabled controls %v", shown.indent, shown.disabled, disabled(shown))
	}
	s.settings.common["tty.remote"] = "on"
	b := &settingsBuilder{model: &settingsModel{labels: map[string]string{}}, counts: map[string]int{}, descriptions: map[string]string{}}
	if _, err := s.secretRow(b, item, "tty"); err == nil || err.Error() != "the item tty.token depends on tty.remote, which holds no switch value: on" {
		t.Fatalf("a parent without a switch value gave %v", err)
	}
}
