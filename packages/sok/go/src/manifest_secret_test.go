package sok

import (
	"strings"
	"testing"
)

// secretManifest returns the valid manifest whose only setting is the item given (docs/spec/settings.md#secret-settings).
func secretManifest(item map[string]any) map[string]any {
	manifest := valuesManifest("Text", 1)
	section := manifest["settings"].([]any)[0].(map[string]any)["sections"].([]any)[0].(map[string]any)
	section["items"] = []any{item}
	return manifest
}

// secretItem returns a secret Text item whose consumer is the plugin probe.
func secretItem() map[string]any {
	return map[string]any{"component": "Text", "key": "probe.token", "label": "Token", "kind": "secret", "consumer": "probe"}
}

// A Text item of kind secret with its consumer is accepted (docs/spec/settings.md#secret-settings).
// contract: manifest.secret-text.with-consumer-is-accepted
func TestSecretTextItemWithConsumerIsAccepted(t *testing.T) {
	if err := ValidateManifest(secretManifest(secretItem())); err != nil {
		t.Fatalf("a secret item with its consumer is refused: %v", err)
	}
}

// A secret item is refused for each field that the declaration does not take, or for a missing or invalid consumer.
// contract: manifest.secret-text.refuses-what-it-does-not-take
func TestSecretTextItemRefusesWhatItDoesNotTake(t *testing.T) {
	cases := map[string]struct {
		patch func(map[string]any)
		want  string
	}{
		"no consumer":        {func(i map[string]any) { delete(i, "consumer") }, "consumer is required"},
		"consumer not an id": {func(i map[string]any) { i["consumer"] = "Not An Id" }, "consumer must be a plugin id"},
		"default":            {func(i map[string]any) { i["default"] = "x" }, "takes no default"},
		"maxLength":          {func(i map[string]any) { i["maxLength"] = 9 }, "unknown field maxLength"},
		"scope":              {func(i map[string]any) { i["scope"] = "global" }, "takes no scope"},
	}
	for name, c := range cases {
		item := secretItem()
		c.patch(item)
		err := ValidateManifest(secretManifest(item))
		if err == nil || !strings.Contains(err.Error(), c.want) {
			t.Fatalf("%s: the secret item is accepted or refused by another reason: %v", name, err)
		}
	}
}
