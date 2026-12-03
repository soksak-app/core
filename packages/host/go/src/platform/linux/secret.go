//go:build linux

package linux

// The Secret Service of the session bus holds a secret setting value as one item of the service and the account
// (docs/spec/settings.md#secret-settings). The shared native library stores the item through libsecret (secret.h), and this file
// binds it as the Linux module binds every operation of the library (docs/spec/hosts.md#linux-state), so the Go and the Rust hosts
// store the same item. The calls run on the calling thread and start no subprocess.

import (
	"encoding/base64"
	"encoding/json"
	"fmt"
)

var (
	spSecretSet    func(service, account string, value *byte, length uintptr) *byte
	spSecretGet    func(service, account string) *byte
	spSecretDelete func(service, account string) *byte
)

func init() {
	bind("sp_secret_set", &spSecretSet)
	bind("sp_secret_get", &spSecretGet)
	bind("sp_secret_delete", &spSecretDelete)
}

// secretResult is the UTF-8 JSON result of a store call (packages/native/include/secret.h).
type secretResult struct {
	Status string `json:"status"`
	Value  string `json:"value"`
	Error  string `json:"error"`
}

// secretCall checks the texts, starts the library and reads the result of call: an error result is the error.
func secretCall(service, account string, call func() *byte) (secretResult, error) {
	if err := withoutNul("secret service", service); err != nil {
		return secretResult{}, err
	}
	if err := withoutNul("secret account", account); err != nil {
		return secretResult{}, err
	}
	if err := ensureNative(); err != nil {
		return secretResult{}, fmt.Errorf("secret store: %w", err)
	}
	pointer := call()
	if pointer == nil {
		return secretResult{}, fmt.Errorf("secret native call returned null")
	}
	text := ownedText(pointer)
	var result secretResult
	if err := json.Unmarshal([]byte(text), &result); err != nil {
		return secretResult{}, fmt.Errorf("invalid secret response: %w", err)
	}
	switch result.Status {
	case "ok", "absent":
		return result, nil
	case "error":
		if result.Error == "" {
			return secretResult{}, fmt.Errorf("secret error without its text: %s", text)
		}
		return secretResult{}, fmt.Errorf("%s", result.Error)
	}
	return secretResult{}, fmt.Errorf("invalid secret status: %s", text)
}

// SecretSet writes value as the item of service and account, replacing an earlier value.
func (implementation) SecretSet(service, account string, value []byte) error {
	var bytes *byte
	if len(value) > 0 {
		bytes = &value[0]
	}
	_, err := secretCall(service, account, func() *byte { return spSecretSet(service, account, bytes, uintptr(len(value))) })
	return err
}

// SecretGet returns the value of the item of service and account. found is false when no item exists.
func (implementation) SecretGet(service, account string) (value []byte, found bool, err error) {
	result, err := secretCall(service, account, func() *byte { return spSecretGet(service, account) })
	if err != nil {
		return nil, false, err
	}
	if result.Status == "absent" {
		return nil, false, nil
	}
	value, err = base64.StdEncoding.DecodeString(result.Value)
	if err != nil {
		return nil, false, fmt.Errorf("invalid secret value of account %s: %w", account, err)
	}
	return value, true, nil
}

// SecretDelete removes the item of service and account. A missing item is not an error.
func (implementation) SecretDelete(service, account string) error {
	_, err := secretCall(service, account, func() *byte { return spSecretDelete(service, account) })
	return err
}
