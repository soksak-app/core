package pagewire

// Package pagewire reads the cases of the page wire (docs/spec/cases/page-wire/README.md) and compares the replies of a producer with
// the replies of a case. The producers of the cases are the test packages of the host: the producer without windows runs each case in
// process, and the windowed producer matches each call line of the page with the next unplayed call step (Matcher).

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path"
	"path/filepath"
	"reflect"
	"regexp"
	"slices"
	"sort"
	"strconv"
	"strings"
)

var variablePattern = regexp.MustCompile(`^\$[a-z][a-z0-9-]*$`)

// Case is one case file. Its members are the members of the README table; an unknown member is refused.
type Case struct {
	Name        string                  `json:"name"`
	Description string                  `json:"description"`
	Replay      *bool                   `json:"replay"`
	Reason      string                  `json:"reason"`
	Window      *bool                   `json:"window"`
	Filter      []string                `json:"filter"`
	Writer      *Writer                 `json:"writer"`
	Variables   map[string]VariableSpec `json:"variables"`
	Projects    []Project               `json:"projects"`
	Workspace   *Workspace              `json:"workspace"`
	Commands    []Command               `json:"commands"`
	// Start is the name of a start case of the folder, whose steps play before the steps of this case; nil when the member is absent.
	Start *string `json:"start"`
	Steps []Step  `json:"steps"`
}

// Command is a page action of a window case: the producer runs the declared command Name with Params before the step with the index
// Before, as a line `command <json>` on the standard input of the child.
type Command struct {
	Before int             `json:"before"`
	Name   string          `json:"name"`
	Params json.RawMessage `json:"params"`
}

// Project is a project of the registry that the producer registers before the steps. Root names a string variable whose value the
// producer chooses: the producer creates a folder for it. Files maps a path relative to the root to the JSON object written there.
type Project struct {
	ID    string                     `json:"id"`
	Root  string                     `json:"root"`
	Files map[string]json.RawMessage `json:"files"`
}

// Workspace is the workspace document of the start (docs/spec/cases/page-wire/README.md#members): the stored form of each file of the
// configuration directory that the window run writes before the start. A member that is absent leaves its file absent.
type Workspace struct {
	Settings   map[string]any `json:"settings"`
	Projects   map[string]any `json:"projects"`
	PluginData map[string]any `json:"plugin-data"`
	// ProjectFiles maps the root variable of a project (`$name`) to the files of its folder, each path relative to the root with the
	// exact stored text of the file, which the window run writes verbatim.
	ProjectFiles map[string]map[string]string `json:"projectFiles"`
}

// checkWorkspace refuses a stored form whose format differs from the format of its file, a project root that names no declared string
// variable, and a case that names the registry in both the projects member and the workspace projects.
func checkWorkspace(file string, kase Case) error {
	workspace := kase.Workspace
	if workspace == nil {
		return nil
	}
	if workspace.Settings != nil {
		if err := checkFormat(file, "settings", workspace.Settings, 1, ""); err != nil {
			return err
		}
	}
	if workspace.PluginData != nil {
		if err := checkFormat(file, "plugin-data", workspace.PluginData, 1, "plugins"); err != nil {
			return err
		}
	}
	for root, files := range workspace.ProjectFiles {
		if !variablePattern.MatchString(root) {
			return fmt.Errorf("%s: a projectFiles root must be a variable of the form $name, not %s", file, root)
		}
		if spec, declared := kase.Variables[root[1:]]; !declared || !slices.Contains(spec.Types(), "string") {
			return fmt.Errorf("%s: the projectFiles root %s names no declared string variable", file, root)
		}
		for name := range files {
			if path.IsAbs(name) || path.Clean(name) != name || strings.HasPrefix(name, "../") || name == ".." {
				return fmt.Errorf("%s: the projectFiles path %q must be a relative path inside the root of %s", file, name, root)
			}
		}
	}
	if workspace.Projects == nil {
		return nil
	}
	if len(kase.Projects) > 0 {
		return fmt.Errorf("%s: the projects member and workspace projects name the same registry", file)
	}
	if err := checkFormat(file, "projects", workspace.Projects, 4, "projects"); err != nil {
		return err
	}
	list, ok := workspace.Projects["projects"].([]any)
	if !ok {
		return fmt.Errorf("%s: workspace projects must hold the array projects", file)
	}
	for _, item := range list {
		project, ok := item.(map[string]any)
		if !ok {
			return fmt.Errorf("%s: a workspace project is not an object", file)
		}
		root, ok := project["root"].(string)
		if !ok || !variablePattern.MatchString(root) {
			return fmt.Errorf("%s: a workspace project root must be a variable of the form $name", file)
		}
		if spec, declared := kase.Variables[root[1:]]; !declared || !slices.Contains(spec.Types(), "string") {
			return fmt.Errorf("%s: the workspace project root %s names no declared string variable", file, root)
		}
	}
	return nil
}

// checkFormat refuses a stored document whose format is not format. A document whose member is named holds only the format and that
// member; settings.json holds its settings as its own keys, so its member is empty and every key is a setting.
func checkFormat(file, name string, document map[string]any, format float64, member string) error {
	if found, ok := document["format"].(float64); !ok || found != format {
		return fmt.Errorf("%s: workspace %s format must be %v, found %v", file, name, format, document["format"])
	}
	for key := range document {
		if member != "" && key != "format" && key != member {
			return fmt.Errorf("%s: workspace %s holds the member %s, which the stored form does not have", file, name, key)
		}
	}
	return nil
}

// Compose composes a case with its start member: the steps of the start case play first, and its variables and filter apply to the case,
// which keeps its own variables and filter where it has them. The refusal texts are those of the page-wire reader (test/runtime/page-wire.js).
func Compose(own Case, directory string) (Case, error) {
	if own.Start == nil {
		return own, nil
	}
	if *own.Start == "" {
		return Case{}, fmt.Errorf("%s: start must name a start case", own.Name)
	}
	file := filepath.Join(directory, *own.Start+".json")
	start, err := Read(file)
	if err != nil {
		return Case{}, fmt.Errorf("%s: %w", file, err)
	}
	if start.Start != nil {
		return Case{}, fmt.Errorf("%s: the start case %s names a start case of its own", own.Name, *own.Start)
	}
	// A case holds no start steps of its own: its first steps must not repeat the steps of the start case.
	if len(start.Steps) > 0 && len(own.Steps) >= len(start.Steps) && sameSteps(own.Steps[:len(start.Steps)], start.Steps) {
		return Case{}, fmt.Errorf("%s: the case copies the steps of its start case %s, which the start member plays", own.Name, *own.Start)
	}
	variables := map[string]VariableSpec{}
	for name, spec := range start.Variables {
		variables[name] = spec
	}
	for name, spec := range own.Variables {
		variables[name] = spec
	}
	composed := own
	composed.Steps = append(append([]Step{}, start.Steps...), own.Steps...)
	composed.Variables = variables
	if own.Filter == nil {
		composed.Filter = start.Filter
	}
	// The steps of the start case play in the case, so a case whose start case needs a window needs a window.
	if start.Window != nil && *start.Window {
		composed.Window = start.Window
	}
	return composed, nil
}

// sameSteps reports whether two lists of steps hold the same JSON values, which is how the page-wire readers compare a step.
func sameSteps(a, b []Step) bool {
	for i := range a {
		left, errA := stepValue(a[i])
		right, errB := stepValue(b[i])
		if errA != nil || errB != nil || !reflect.DeepEqual(left, right) {
			return false
		}
	}
	return true
}

// stepValue decodes the JSON of a step, so that the spacing of the case file does not change a comparison.
func stepValue(step Step) (any, error) {
	encoded, err := json.Marshal(step)
	if err != nil {
		return nil, err
	}
	var value any
	err = json.Unmarshal(encoded, &value)
	return value, err
}

// Writer is the state of the event writer of the host that the case runs against. Without the member, the writer has no policy file.
type Writer struct {
	Policy bool `json:"policy"`
}

// VariableSpec is a value that the host or the page chooses. Type is one type name or a list of them. The producer accepts any
// value of the type in a reply, and it sends Example in place of a page variable of a call; Source is "host" (the default) or "page".
type VariableSpec struct {
	Type    json.RawMessage `json:"type"`
	Example json.RawMessage `json:"example"`
	Source  string          `json:"source"`
}

// Types returns the type names of the variable.
func (spec VariableSpec) Types() []string {
	var many []string
	if err := json.Unmarshal(spec.Type, &many); err == nil {
		return many
	}
	var one string
	if err := json.Unmarshal(spec.Type, &one); err == nil {
		return []string{one}
	}
	return nil
}

// Step is one call step, one reply step, one notice step, one listen step, one change step or one close step.
type Step struct {
	Call   *Call           `json:"call"`
	Reply  *Reply          `json:"reply"`
	Notice *Notice         `json:"notice"`
	Listen *Listen         `json:"listen"`
	Change json.RawMessage `json:"change"`
	Close  json.RawMessage `json:"close"`
}

// Listen is the registration of a listener that the page makes for an event of the host. Error is the text that the registration
// rejects with, and it is absent when the registration succeeds. Held is the reader's: the reader settles a held registration when the test releases it.
type Listen struct {
	Event            string  `json:"event"`
	Error            *string `json:"error"`
	Held             bool    `json:"held"`
	UnsubscribeError *string `json:"unsubscribeError"`
}

// Notice is a notice that the host sends to the listeners of the page.
type Notice struct {
	Event   string          `json:"event"`
	Payload json.RawMessage `json:"payload"`
}

type Call struct {
	Name    string          `json:"name"`
	Payload json.RawMessage `json:"payload"`
	Cids    []string        `json:"cids"`
}

// Reply holds either the result, which is null when the host answers nothing, or the error text. Held is the reader's: the reader
// settles a held reply when the test releases it, and the producer compares the reply as any other.
type Reply struct {
	Result json.RawMessage `json:"result"`
	Error  *string         `json:"error"`
	Held   bool            `json:"held"`
}

// Read decodes a case file and refuses a member that the format does not declare.
func Read(file string) (Case, error) {
	data, err := os.ReadFile(file)
	if err != nil {
		return Case{}, err
	}
	decoder := json.NewDecoder(bytes.NewReader(data))
	decoder.DisallowUnknownFields()
	var kase Case
	if err := decoder.Decode(&kase); err != nil {
		return Case{}, fmt.Errorf("%s: %w", file, err)
	}
	if err := checkWorkspace(file, kase); err != nil {
		return Case{}, err
	}
	for _, step := range kase.Steps {
		workspace, isWorkspace, err := WorkspaceChange(step.Change)
		if err != nil {
			return Case{}, fmt.Errorf("%s: change: %w", file, err)
		}
		if isWorkspace {
			// The stored form of a change is checked as the workspace member of the case, with the registry of the case.
			if err := checkWorkspace(file, Case{Workspace: workspace, Projects: kase.Projects, Variables: kase.Variables}); err != nil {
				return Case{}, err
			}
		}
	}
	return kase, nil
}

// WorkspaceChange decodes a change step of the workspace state: its value is the stored form of the workspace that the window run writes
// before the notice that follows it (docs/spec/cases/page-wire/README.md#steps). It returns false for any other state, and the reader
// refuses a value that holds a member other than the three stored files.
func WorkspaceChange(raw json.RawMessage) (*Workspace, bool, error) {
	if len(raw) == 0 || string(raw) == "null" {
		return nil, false, nil
	}
	var change struct {
		State string          `json:"state"`
		Value json.RawMessage `json:"value"`
	}
	if err := json.Unmarshal(raw, &change); err != nil {
		return nil, false, err
	}
	if change.State != "workspace" {
		return nil, false, nil
	}
	decoder := json.NewDecoder(bytes.NewReader(change.Value))
	decoder.DisallowUnknownFields()
	var workspace Workspace
	if err := decoder.Decode(&workspace); err != nil {
		return nil, true, fmt.Errorf("the workspace value: %w", err)
	}
	return &workspace, true, nil
}

// Difference returns the first difference between the reply of the case and the reply of the host, or "" when they match.
// A string of the form $name in the case stands for any value of the declared type of that variable.
func Difference(expected json.RawMessage, actual any, variables map[string]VariableSpec) string {
	encoded, err := json.Marshal(actual)
	if err != nil {
		return fmt.Sprintf("the reply cannot be serialized: %v", err)
	}
	got, err := decodeWithNumbers(encoded)
	if err != nil {
		return fmt.Sprintf("the reply is not JSON: %v", err)
	}
	var want any
	if len(expected) > 0 {
		if want, err = decodeWithNumbers(expected); err != nil {
			return fmt.Sprintf("the case reply is not JSON: %v", err)
		}
	}
	return match("reply", want, got, variables)
}

// decodeWithNumbers decodes JSON and keeps each number as its text, so an integer of the reply compares exactly.
func decodeWithNumbers(data []byte) (any, error) {
	decoder := json.NewDecoder(bytes.NewReader(data))
	decoder.UseNumber()
	var value any
	err := decoder.Decode(&value)
	return value, err
}

func match(path string, want, got any, variables map[string]VariableSpec) string {
	if text, ok := want.(string); ok && variablePattern.MatchString(text) {
		spec, declared := variables[text[1:]]
		if !declared {
			return fmt.Sprintf("%s: the variable %s is not declared", path, text)
		}
		if !slices.ContainsFunc(spec.Types(), func(typ string) bool { return hasType(got, typ) }) {
			return fmt.Sprintf("%s is %v, the variable %s has the type %s", path, got, text, string(spec.Type))
		}
		return ""
	}
	switch expected := want.(type) {
	case map[string]any:
		actual, ok := got.(map[string]any)
		if !ok {
			return fmt.Sprintf("%s: the case records an object, the reply is %v", path, got)
		}
		keys := map[string]bool{}
		for key := range expected {
			keys[key] = true
		}
		for key := range actual {
			keys[key] = true
		}
		names := make([]string, 0, len(keys))
		for key := range keys {
			names = append(names, key)
		}
		sort.Strings(names)
		for _, key := range names {
			expectedValue, held := expected[key]
			if !held {
				return fmt.Sprintf("%s: the reply has the field %s, which the case does not record", path, key)
			}
			value, present := actual[key]
			if !present {
				return fmt.Sprintf("%s: the reply lacks the field %s", path, key)
			}
			if difference := match(path+"."+key, expectedValue, value, variables); difference != "" {
				return difference
			}
		}
		return ""
	case []any:
		actual, ok := got.([]any)
		if !ok || len(actual) != len(expected) {
			return fmt.Sprintf("%s: the case records %d items, the reply is %v", path, len(expected), got)
		}
		for i := range expected {
			if difference := match(fmt.Sprintf("%s[%d]", path, i), expected[i], actual[i], variables); difference != "" {
				return difference
			}
		}
		return ""
	}
	if !reflect.DeepEqual(want, got) {
		return fmt.Sprintf("%s is %v, the case records %v", path, got, want)
	}
	return ""
}

// Examples returns the payload of a call with each page variable replaced by its example: the page chooses those values, and the
// producer sends the example as the value the page chose.
func Examples(payload json.RawMessage, variables map[string]VariableSpec) (json.RawMessage, error) {
	value, err := decodeWithNumbers(payload)
	if err != nil {
		return nil, fmt.Errorf("the payload is not JSON: %v", err)
	}
	var replace func(any) (any, error)
	replace = func(value any) (any, error) {
		switch v := value.(type) {
		case string:
			if !variablePattern.MatchString(v) {
				return v, nil
			}
			spec, declared := variables[v[1:]]
			if !declared || spec.Source != "page" {
				return nil, fmt.Errorf("the call uses %s, which is not a declared page variable", v)
			}
			return json.RawMessage(spec.Example), nil
		case map[string]any:
			for key, item := range v {
				replaced, err := replace(item)
				if err != nil {
					return nil, err
				}
				v[key] = replaced
			}
		case []any:
			for i, item := range v {
				replaced, err := replace(item)
				if err != nil {
					return nil, err
				}
				v[i] = replaced
			}
		}
		return value, nil
	}
	replaced, err := replace(value)
	if err != nil {
		return nil, err
	}
	return json.Marshal(replaced)
}

// hasType reports whether value is a JSON value of the type of a variable: integer, number, string, boolean, object, array or
// null.
func hasType(value any, typ string) bool {
	switch typ {
	case "object":
		_, ok := value.(map[string]any)
		return ok
	case "array":
		_, ok := value.([]any)
		return ok
	case "null":
		return value == nil
	case "integer":
		number, ok := value.(json.Number)
		if !ok {
			return false
		}
		_, err := strconv.ParseInt(number.String(), 10, 64)
		return err == nil
	case "number":
		_, ok := value.(json.Number)
		return ok
	case "string":
		_, ok := value.(string)
		return ok
	case "boolean":
		_, ok := value.(bool)
		return ok
	}
	return false
}
