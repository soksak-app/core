package workbench

import (
	"encoding/json"
	"fmt"
	"maps"
	"strings"
)

// The core commands of the secret settings and the status core.settings.secret (docs/spec/settings.md#secret-settings). The keychain
// holds each value; the status reports "set" or "unset" for each declared secret key. The state of each key is read when the settings
// page opens, so a key that no command touched also has its stored state.

// secretParam is the parameter of the commands of a secret setting. Value is set only by core.settings.secret.set.
type secretParam struct {
	Plugin string  `json:"plugin"`
	Key    string  `json:"key"`
	Value  *string `json:"value"`
}

// secretDefinition returns the declared secret setting of plugin and key, and refuses any other key before the keychain is called.
func (s *Shell) secretDefinition(plugin, key string) (SettingDefinition, error) {
	for _, definition := range s.settings.Definitions {
		if definition.Key == plugin+"."+key && definition.Type == "secret" {
			return definition, nil
		}
	}
	return SettingDefinition{}, fmt.Errorf("secret %s.%s is not a declared secret setting", plugin, key)
}

// secretValue is the answer of the host call secretGet: found tells whether the keychain holds an item of the account.
type secretValue struct {
	Found bool   `json:"found"`
	Value string `json:"value"`
}

// registerSecretCommands adds the commands core.settings.secret.set, .clear and .read and the status core.settings.secret.
// secretCall runs the host call name with argument and answers it in a later step of the main thread.
type secretCall func(name string, argument any, answer func(value any, err error))

func (s *Shell) registerSecretCommands(hostCall secretCall) {
	s.secretStates = map[string]string{}
	// A platform without a keychain answers each keychain call with the refusal `not implemented on <os>`, which the shell keeps for the
	// secret rows (docs/spec/settings.md#secret-settings).
	call := func(name string, argument any, answer func(value any, err error)) {
		hostCall(name, argument, func(value any, err error) {
			if err != nil && strings.HasPrefix(err.Error(), "not implemented on ") {
				s.secretRefusal = err.Error()
			}
			answer(value, err)
		})
	}
	s.secretHostCall = call
	s.registry.CommandLater("core.settings.secret.set", func(raw json.RawMessage, answer func(any, error)) {
		p, err := params[secretParam](raw)
		if err != nil {
			answer(nil, fmt.Errorf("core.settings.secret.set: %w", err))
			return
		}
		if _, err := s.secretDefinition(p.Plugin, p.Key); err != nil {
			answer(nil, err)
			return
		}
		if p.Value == nil {
			answer(nil, fmt.Errorf("secret %s.%s: the value is not a text", p.Plugin, p.Key))
			return
		}
		call("secretSet", map[string]string{"plugin": p.Plugin, "key": p.Key, "value": *p.Value}, func(_ any, err error) {
			if err != nil {
				answer(nil, fmt.Errorf("secret %s.%s: %w", p.Plugin, p.Key, err))
				return
			}
			s.secretStates[p.Plugin+"."+p.Key] = "set"
			answer(nil, nil)
		})
	})
	s.registry.CommandLater("core.settings.secret.clear", func(raw json.RawMessage, answer func(any, error)) {
		p, err := params[secretParam](raw)
		if err != nil {
			answer(nil, fmt.Errorf("core.settings.secret.clear: %w", err))
			return
		}
		if _, err := s.secretDefinition(p.Plugin, p.Key); err != nil {
			answer(nil, err)
			return
		}
		call("secretDelete", map[string]string{"plugin": p.Plugin, "key": p.Key}, func(_ any, err error) {
			if err != nil {
				answer(nil, fmt.Errorf("secret %s.%s: %w", p.Plugin, p.Key, err))
				return
			}
			s.secretStates[p.Plugin+"."+p.Key] = "unset"
			answer(nil, nil)
		})
	})
	// The read runs on the surface of its caller, which names the plugin that asks; only the consumer of the setting receives the value.
	s.registry.CommandLaterOnSurface("core.settings.secret.read", func(raw json.RawMessage, surface string, answer func(any, error)) {
		p, err := params[secretParam](raw)
		if err != nil {
			answer(nil, fmt.Errorf("core.settings.secret.read: %w", err))
			return
		}
		if err := s.secretConsumed(p.Plugin, p.Key, surface); err != nil {
			answer(nil, err)
			return
		}
		s.secretStored(p.Plugin, p.Key, func(value string, found bool, err error) {
			switch {
			case err != nil:
				answer(nil, err)
			case !found:
				answer(map[string]any{"value": nil}, nil)
			default:
				answer(map[string]any{"value": value}, nil)
			}
		})
	})
	s.registry.Status("core.settings.secret", func() any { return maps.Clone(s.secretStates) })
}

// secretConsumed refuses a key that is not a declared secret setting, and a caller surface whose plugin is not the consumer of the setting,
// before the keychain is called.
func (s *Shell) secretConsumed(plugin, key, surface string) error {
	definition, err := s.secretDefinition(plugin, key)
	if err != nil {
		return err
	}
	if s.surfacePlugin(surface) != definition.Consumer {
		return fmt.Errorf("secret %s.%s is read by %s only", plugin, key, definition.Consumer)
	}
	return nil
}

// secretStored reads the stored value of a declared key for its consumer, which secretConsumed checked, and records the stored state of the
// key; found is false when the keychain holds no item. core.settings.secret.read returns the value, and core.session.secrets sends it only
// to the sidecar of a session.
func (s *Shell) secretStored(plugin, key string, answer func(value string, found bool, err error)) {
	s.secretHostCall("secretGet", map[string]string{"plugin": plugin, "key": key}, func(answered any, err error) {
		if err != nil {
			answer("", false, fmt.Errorf("secret %s.%s: %w", plugin, key, err))
			return
		}
		var stored secretValue
		if err := jsonRoundTrip(answered, &stored); err != nil {
			answer("", false, fmt.Errorf("secret %s.%s: %w", plugin, key, err))
			return
		}
		if stored.Found {
			s.secretStates[plugin+"."+key] = "set"
		} else {
			s.secretStates[plugin+"."+key] = "unset"
		}
		answer(stored.Value, stored.Found, nil)
	})
}

// jsonRoundTrip decodes the JSON form of value into target, so that a host answer of a struct and of a map read the same way.
func jsonRoundTrip(value any, target any) error {
	raw, err := json.Marshal(value)
	if err != nil {
		return err
	}
	return json.Unmarshal(raw, target)
}

// loadSecretStates reads each declared secret key from the keychain when the settings page opens, so the status holds the stored state
// of a key that no command touched (docs/spec/settings.md#secret-settings). A key whose read fails has no state, and its error shows in
// the error display of the key.
func (s *Shell) loadSecretStates() {
	for _, definition := range s.settings.Definitions {
		if definition.Type != "secret" {
			continue
		}
		plugin, key := definition.Plugin, strings.TrimPrefix(definition.Key, definition.Plugin+".")
		place := "secret " + plugin + "." + key
		s.secretHostCall("secretGet", map[string]string{"plugin": plugin, "key": key}, func(answered any, err error) {
			if err != nil {
				s.errors.ShowFrom(workbenchErrorPlace, place, fmt.Sprintf("secret %s.%s: %v", plugin, key, err), "")
				return
			}
			var stored secretValue
			if err := jsonRoundTrip(answered, &stored); err != nil {
				s.errors.ShowFrom(workbenchErrorPlace, place, fmt.Sprintf("secret %s.%s: %v", plugin, key, err), "")
				return
			}
			s.errors.HideFrom(workbenchErrorPlace, place)
			if stored.Found {
				s.secretStates[plugin+"."+key] = "set"
			} else {
				s.secretStates[plugin+"."+key] = "unset"
			}
			s.options.Invalidate()
		})
	}
}
