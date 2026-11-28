package host

import (
	"context"
	"encoding/json"
	"fmt"
	"regexp"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// secretService is the keychain service of the secret settings (docs/spec/settings.md#secret-settings). Each item is the
// generic password of this service and the account `<plugin>/<key>`.
const secretService = "app.soksak.plugin-secret"

// secretKeyIdentifier is the form of a secret setting key, the key of a settings item of the manifest.
var secretKeyIdentifier = regexp.MustCompile(`^[a-z][A-Za-z0-9-]*(\.[a-z][A-Za-z0-9-]*)*$`)

// SecretRequest names the secret setting of a plugin and carries the value of a set.
type SecretRequest struct {
	Plugin string `json:"plugin"`
	Key    string `json:"key"`
	Value  string `json:"value"`
}

// SecretValue is the value of a secret setting, with found false when no item exists.
type SecretValue struct {
	Found bool   `json:"found"`
	Value string `json:"value"`
}

// secretAccount returns the account of the keychain item of plugin and key. A plugin id or a key that does not match its form is
// refused before the keychain is called, and the refusal names the argument and never the value.
func secretAccount(plugin, key string) (string, error) {
	if !accountPluginIdentifier.MatchString(plugin) {
		return "", fmt.Errorf("secret plugin id %q does not match the identifier form", plugin)
	}
	if !secretKeyIdentifier.MatchString(key) {
		return "", fmt.Errorf("secret key %q does not match the identifier form", key)
	}
	return plugin + "/" + key, nil
}

// secretSet, secretGet and secretDelete reach the keychain on the main thread, which the darwin store requires; the plugin id and the
// key are checked on the calling goroutine first, so a refused argument never reaches the main thread.
func secretSet(plugin, key, value string) error {
	account, err := secretAccount(plugin, key)
	if err != nil {
		return err
	}
	_, err = mainThreadResult(func() (struct{}, error) {
		current, err := platform.Current()
		if err != nil {
			return struct{}{}, err
		}
		return struct{}{}, current.SecretSet(secretService, account, []byte(value))
	})
	return err
}

func secretGet(plugin, key string) (SecretValue, error) {
	account, err := secretAccount(plugin, key)
	if err != nil {
		return SecretValue{}, err
	}
	return mainThreadResult(func() (SecretValue, error) {
		current, err := platform.Current()
		if err != nil {
			return SecretValue{}, err
		}
		value, found, err := current.SecretGet(secretService, account)
		if err != nil {
			return SecretValue{}, err
		}
		return SecretValue{Found: found, Value: string(value)}, nil
	})
}

func secretDelete(plugin, key string) error {
	account, err := secretAccount(plugin, key)
	if err != nil {
		return err
	}
	_, err = mainThreadResult(func() (struct{}, error) {
		current, err := platform.Current()
		if err != nil {
			return struct{}{}, err
		}
		return struct{}{}, current.SecretDelete(secretService, account)
	})
	return err
}

// SecretSet writes a secret setting of a plugin. The workbench page calls it; a view cannot, because the host refuses the name
// secretSet on the view side (surfaceHostCalls, docs/spec/host-contract.md#contract-cases, settings.secret.host-calls).
func (h *Host) SecretSet(ctx context.Context, reqJSON json.RawMessage) error {
	req, err := argument[SecretRequest]("request", reqJSON)
	if err != nil {
		return err
	}
	return secretSet(req.Plugin, req.Key, req.Value)
}

// SecretGet reads a secret setting of a plugin for the workbench page.
func (h *Host) SecretGet(ctx context.Context, reqJSON json.RawMessage) (SecretValue, error) {
	req, err := argument[SecretRequest]("request", reqJSON)
	if err != nil {
		return SecretValue{}, err
	}
	return secretGet(req.Plugin, req.Key)
}

// SecretDelete removes a secret setting of a plugin; a missing item is not an error.
func (h *Host) SecretDelete(ctx context.Context, reqJSON json.RawMessage) error {
	req, err := argument[SecretRequest]("request", reqJSON)
	if err != nil {
		return err
	}
	return secretDelete(req.Plugin, req.Key)
}
