package host

import (
	"bytes"
	"encoding/json"
	"fmt"
	"sort"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// SecretMark is the text that a record shows in place of a secret parameter value (docs/spec/exposure.md#command-parameters).
const SecretMark = "<secret>"

// SecretParamsShown returns the parameters as a record of their run shows them: each member whose property of the schema has
// `secret: true` is SecretMark, and the other members are unchanged. The command receives raw itself. A schema that cannot be read
// is shown as null, so no value of it reaches a record; parameters that are not an object carry no member to mark and are unchanged.
func SecretParamsShown(schema any, raw json.RawMessage) json.RawMessage {
	text, err := json.Marshal(schema)
	if err != nil {
		return json.RawMessage("null")
	}
	var declared map[string]any
	if err := decodeNumbers(text, &declared); err != nil {
		return json.RawMessage("null")
	}
	var params map[string]any
	if err := decodeNumbers(raw, &params); err != nil || params == nil {
		return raw
	}
	// default: a schema without an object of properties declares no secret member, so the nil map marks no member.
	properties, _ := declared["properties"].(map[string]any)
	marked := false
	for key := range params {
		// default: a member whose property is not an object declares no secret value, so the nil property marks nothing.
		property, _ := properties[key].(map[string]any)
		// default: the member is secret only when its property declares secret true; any other value declares none.
		if secret, _ := property["secret"].(bool); secret {
			params[key] = SecretMark
			marked = true
		}
	}
	if !marked {
		return raw
	}
	var shown bytes.Buffer
	encoder := json.NewEncoder(&shown)
	encoder.SetEscapeHTML(false)
	if err := encoder.Encode(params); err != nil {
		return json.RawMessage("null")
	}
	return json.RawMessage(bytes.TrimSuffix(shown.Bytes(), []byte("\n")))
}

// CommandParamsRefusal is the refusal of the parameters of the command name by its params schema, or "" when the command may run
// (docs/spec/exposure.md#command-parameters): the first member in code point order that properties of the schema does not name, then
// the first member of required that the parameters lack, then parameters that do not match the schema otherwise. The registry of the
// mygo workbench and the endpoint of the host refuse a command with it. The check is written here and not taken from a JSON Schema
// library, because the registry of the page and the Rust host answer the same texts, which the libraries of the three languages word
// differently.
func CommandParamsRefusal(name string, schema any, raw json.RawMessage) string {
	// The schema is read again as JSON, and both are decoded with numbers as json.Number, as the matcher of the reader takes them.
	text, err := json.Marshal(schema)
	if err != nil {
		return fmt.Sprintf("the params schema of %s is not JSON: %v", name, err)
	}
	var declared, params map[string]any
	if err := decodeNumbers(text, &declared); err != nil || declared == nil {
		return fmt.Sprintf("the params schema of %s is not an object", name)
	}
	if err := decodeNumbers(raw, &params); err != nil || params == nil {
		return fmt.Sprintf("params of %s must be an object", name)
	}
	// default: a schema without properties declares no parameter, and one without required requires none.
	properties, _ := declared["properties"].(map[string]any)
	names := make([]string, 0, len(params))
	for key := range params {
		names = append(names, key)
	}
	sort.Strings(names)
	for _, key := range names {
		if _, ok := properties[key]; !ok {
			return fmt.Sprintf("command %s: unknown parameter %s", name, key)
		}
	}
	// default: a schema without required requires none.
	required, _ := declared["required"].([]any)
	for _, key := range required {
		// default: required is a list of property names in a declared schema (the manifest reader checkSchema and the host tables).
		member, _ := key.(string)
		if _, present := params[member]; !present {
			return fmt.Sprintf("command %s: parameter %s is required", name, member)
		}
	}
	if !sok.MatchesSchema(declared, params) {
		return "invalid params for " + name
	}
	return ""
}

// decodeNumbers decodes JSON text into into with numbers as json.Number.
func decodeNumbers(text []byte, into any) error {
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.UseNumber()
	return decoder.Decode(into)
}
