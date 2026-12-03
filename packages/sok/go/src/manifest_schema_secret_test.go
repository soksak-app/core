package sok

import "testing"

// schemaSecretManifest is setupStatusManifest without settings whose command probe.add takes the parameter token, which its schema marks
// secret, and the schema value given for secret.
func schemaSecretManifest(secret any) map[string]any {
	manifest := setupStatusManifest()
	delete(manifest, "settings")
	command := manifest["exposes"].(map[string]any)["commands"].([]any)[0].(map[string]any)
	command["params"] = map[string]any{"type": "object", "properties": map[string]any{
		"token": map[string]any{"type": "array", "secret": secret, "items": map[string]any{"type": "string"}},
	}}
	return manifest
}

// A schema takes the keyword secret with a boolean, as the reader of the plugin API does (docs/spec/exposure.md#entry-fields), and
// refuses another value.
// contract: manifest.schema.takes-secret
func TestASchemaTakesSecret(t *testing.T) {
	if err := ValidateManifest(schemaSecretManifest(true)); err != nil {
		t.Fatalf("a schema with secret true is refused: %v", err)
	}
	err := ValidateManifest(schemaSecretManifest("yes"))
	if err == nil {
		t.Fatal("a schema with secret \"yes\" was accepted")
	}
	if want := "probe exposes probe.add params.token: secret must be a boolean"; err.Error() != want {
		t.Fatalf("error = %q, want %q", err.Error(), want)
	}
}
