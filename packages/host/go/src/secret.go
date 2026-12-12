package host

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"regexp"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/sok/go/src"
)

// plainSecretService is the keychain service of the secret settings of the default configuration directory
// (docs/spec/settings.md#secret-settings). Each item is the generic password of the service of the configuration directory and the
// account `<plugin>/<key>`.
const plainSecretService = "app.soksak.plugin-secret"

// DefaultConfigDirectory is the configuration directory that the host opens without --config-dir: the user configuration directory
// of the system joined with the application identifier (docs/spec/projects.md#persistence).
func DefaultConfigDirectory(identifier string) (string, error) {
	config, err := os.UserConfigDir()
	if err != nil {
		return "", err
	}
	return filepath.Join(config, identifier), nil
}

// normalizedDirectory is the absolute path of directory without a trailing slash, with symbolic links resolved when it exists.
func normalizedDirectory(directory string) string {
	absolute, err := filepath.Abs(directory)
	if err != nil {
		return filepath.Clean(directory)
	}
	if resolved, err := filepath.EvalSymlinks(absolute); err == nil {
		return resolved
	}
	return absolute
}

// secretServiceOf is the keychain service of the configuration directory configDir: the plain service when it is the default
// directory defaultDir, compared after the same normalization, and otherwise the plain service with the first 12 hexadecimal
// digits of the SHA-256 of the normalized path. An empty defaultDir names no default directory (docs/spec/settings.md#secret-settings).
func secretServiceOf(configDir, defaultDir string) string {
	config := normalizedDirectory(configDir)
	if defaultDir != "" && normalizedDirectory(defaultDir) == config {
		return plainSecretService
	}
	digest := sha256.Sum256([]byte(config))
	return plainSecretService + "." + hex.EncodeToString(digest[:])[:12]
}

// secretService is the keychain service of the configuration directory of the host. The default directory is that of the identifier
// of the framework adapter; a host whose default directory is unknown has none and uses the hashed service.
func (h *Host) secretService() string {
	defaultDir := ""
	if identifier, err := sok.IdentityOf(framework.ApplicationName()); err == nil {
		if directory, err := DefaultConfigDirectory(identifier); err == nil {
			defaultDir = directory
		}
	}
	return secretServiceOf(h.configDir, defaultDir)
}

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
func secretSet(service, plugin, key, value string) error {
	account, err := secretAccount(plugin, key)
	if err != nil {
		return err
	}
	_, err = mainThreadResult(func() (struct{}, error) {
		current, err := platform.Current()
		if err != nil {
			return struct{}{}, err
		}
		return struct{}{}, current.SecretSet(service, account, []byte(value))
	})
	return err
}

func secretGet(service, plugin, key string) (SecretValue, error) {
	account, err := secretAccount(plugin, key)
	if err != nil {
		return SecretValue{}, err
	}
	return mainThreadResult(func() (SecretValue, error) {
		current, err := platform.Current()
		if err != nil {
			return SecretValue{}, err
		}
		value, found, err := current.SecretGet(service, account)
		if err != nil {
			return SecretValue{}, err
		}
		return SecretValue{Found: found, Value: string(value)}, nil
	})
}

func secretDelete(service, plugin, key string) error {
	account, err := secretAccount(plugin, key)
	if err != nil {
		return err
	}
	_, err = mainThreadResult(func() (struct{}, error) {
		current, err := platform.Current()
		if err != nil {
			return struct{}{}, err
		}
		return struct{}{}, current.SecretDelete(service, account)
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
	return secretSet(h.secretService(), req.Plugin, req.Key, req.Value)
}

// SecretGet reads a secret setting of a plugin for the workbench page.
func (h *Host) SecretGet(ctx context.Context, reqJSON json.RawMessage) (SecretValue, error) {
	req, err := argument[SecretRequest]("request", reqJSON)
	if err != nil {
		return SecretValue{}, err
	}
	return secretGet(h.secretService(), req.Plugin, req.Key)
}

// SecretDelete removes a secret setting of a plugin; a missing item is not an error.
func (h *Host) SecretDelete(ctx context.Context, reqJSON json.RawMessage) error {
	req, err := argument[SecretRequest]("request", reqJSON)
	if err != nil {
		return err
	}
	return secretDelete(h.secretService(), req.Plugin, req.Key)
}

// AccountKeyRequest names the account of a custom provider of a plugin and carries the value of a set. Value stays raw, so a value that
// is not a text takes the refusal of the account key and never the argument error, which would describe it.
type AccountKeyRequest struct {
	Plugin string          `json:"plugin"`
	ID     string          `json:"id"`
	Value  json.RawMessage `json:"value,omitempty"`
}

// accountKeyAccount returns the account of the keychain item of the key of the account id of plugin, `<plugin>/account/<id>`, which no
// secret setting names because a setting key holds no `/` (docs/spec/plugins.md#custom-providers). The plugin and the id are checked as
// accountHomeCreate checks them.
func accountKeyAccount(plugin, id string) (string, error) {
	if !accountPluginIdentifier.MatchString(plugin) {
		return "", fmt.Errorf("account home: plugin %s is not a plugin identifier", plugin)
	}
	if !accountIdentifier.MatchString(id) {
		return "", fmt.Errorf("account home %s is not an account identifier", id)
	}
	return plugin + "/account/" + id, nil
}

// accountKeyFailure is the answer of a keychain failure for the key of the account id; the reason of the store never holds the value.
func accountKeyFailure(id string, err error) error {
	if err == nil {
		return nil
	}
	return fmt.Errorf("account key %s: %w", id, err)
}

// accountKeySet, accountKeyGet and accountKeyDelete reach the keychain on the main thread, as secretSet does, after the checks of the
// plugin, the id and the value on the calling goroutine (docs/spec/native-surfaces.md#account-runs).
func accountKeySet(service, plugin, id string, raw json.RawMessage) error {
	account, err := accountKeyAccount(plugin, id)
	if err != nil {
		return err
	}
	var value string
	if len(raw) == 0 || json.Unmarshal(raw, &value) != nil || value == "" {
		return fmt.Errorf("account key %s: the value is not a non-empty text", id)
	}
	_, err = mainThreadResult(func() (struct{}, error) {
		current, err := platform.Current()
		if err != nil {
			return struct{}{}, err
		}
		return struct{}{}, current.SecretSet(service, account, []byte(value))
	})
	return accountKeyFailure(id, err)
}

func accountKeyGet(service, plugin, id string) (SecretValue, error) {
	account, err := accountKeyAccount(plugin, id)
	if err != nil {
		return SecretValue{}, err
	}
	stored, err := mainThreadResult(func() (SecretValue, error) {
		current, err := platform.Current()
		if err != nil {
			return SecretValue{}, err
		}
		value, found, err := current.SecretGet(service, account)
		if err != nil {
			return SecretValue{}, err
		}
		return SecretValue{Found: found, Value: string(value)}, nil
	})
	return stored, accountKeyFailure(id, err)
}

func accountKeyDelete(service, plugin, id string) error {
	account, err := accountKeyAccount(plugin, id)
	if err != nil {
		return err
	}
	_, err = mainThreadResult(func() (struct{}, error) {
		current, err := platform.Current()
		if err != nil {
			return struct{}{}, err
		}
		return struct{}{}, current.SecretDelete(service, account)
	})
	return accountKeyFailure(id, err)
}

// AccountKeySet stores the key of an account of a custom provider for the workbench page; a view cannot send it, because
// surfaceHostCalls does not name it (docs/spec/native-surfaces.md#account-runs).
func (h *Host) AccountKeySet(ctx context.Context, reqJSON json.RawMessage) error {
	req, err := argument[AccountKeyRequest]("request", reqJSON)
	if err != nil {
		return err
	}
	return accountKeySet(h.secretService(), req.Plugin, req.ID, req.Value)
}

// AccountKeyGet answers whether the key of an account of a custom provider is stored, and its value, to the workbench page only.
func (h *Host) AccountKeyGet(ctx context.Context, reqJSON json.RawMessage) (SecretValue, error) {
	req, err := argument[AccountKeyRequest]("request", reqJSON)
	if err != nil {
		return SecretValue{}, err
	}
	return accountKeyGet(h.secretService(), req.Plugin, req.ID)
}

// AccountKeyDelete removes the key of an account of a custom provider; a missing item is not an error.
func (h *Host) AccountKeyDelete(ctx context.Context, reqJSON json.RawMessage) error {
	req, err := argument[AccountKeyRequest]("request", reqJSON)
	if err != nil {
		return err
	}
	return accountKeyDelete(h.secretService(), req.Plugin, req.ID)
}
