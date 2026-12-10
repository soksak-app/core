// Storage of the common settings, the project settings and the project registry.

package host

import (
	"bytes"
	_ "embed"
	"encoding/json"
	"errors"
	"fmt"
	"net/url"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"sort"
	"strconv"
	"strings"
	"sync"

	"github.com/soksak-app/core/packages/host/go/src/platform"

	sokplatform "github.com/soksak-app/core/packages/sok/go/src/platform"
)

// Workspace reads and writes projects.json and settings.json of the configuration directory and the
// .soksak/settings.json of each project.
type Workspace struct {
	mu        sync.Mutex
	directory string
	// roleSeq counts the changes of the role of a tab in this session of the host, and roleRemoved names the tabs whose role
	// ended with their removal from the layout; the durable state of a role is its stored record (role_state.go).
	roleSeq     map[string]int
	roleRemoved map[string]bool
	// rolesSeq counts the changes of roles.json in this session of the host; the status core.roles carries it (roles.go).
	rolesSeq int
}

// PrepareConfigDirectory creates and normalizes the configuration directory that the storage and the service use together.
func PrepareConfigDirectory(path string) (string, error) {
	if path == "" {
		return "", fmt.Errorf("config directory is required")
	}
	absolute, err := filepath.Abs(path)
	if err != nil {
		return "", err
	}
	system, err := platform.Current()
	if err != nil {
		return "", err
	}
	if err := system.CreatePrivateDirectories(absolute); err != nil {
		return "", err
	}
	return filepath.EvalSymlinks(absolute)
}

// NewWorkspace returns the storage of the configuration directory directory.
func NewWorkspace(directory string) *Workspace {
	return &Workspace{directory: directory, roleSeq: map[string]int{}, roleRemoved: map[string]bool{}}
}

// Record is one JSON object.
type Record map[string]any

// workbenchDeclaration is the copy of packages/workbench/workbench.json, which make check-exposure holds equal to its source.
//
//go:embed workbench.json
var workbenchDeclaration []byte

// global are the common settings that the project settings cannot override (docs/spec/projects.md#persistence). The host sets the window title bar before the page starts
// from textSize of the common settings (docs/spec/native-surfaces.md#title-bar-height), and the memory of the application that the
// memory saver settings govern is shared by its projects (docs/spec/settings.md#values). The workbench refuses the same keys.
var global = declaredGlobal()

// declaredGlobal reads the global keys of the embedded declaration. The host does not start without them.
func declaredGlobal() []string {
	keys, err := globalKeysOf(workbenchDeclaration)
	if err != nil {
		panic(err.Error())
	}
	return keys
}

// globalKeysOf returns the keys of the setting items with scope global in the settingsPages of a declaration, in page order
// (docs/spec/settings.md#values). A declaration with the list settings.global is refused.
func globalKeysOf(data []byte) ([]string, error) {
	var declaration struct {
		Settings      map[string]json.RawMessage `json:"settings"`
		SettingsPages []struct {
			Sections []struct {
				Items []struct {
					Key   string `json:"key"`
					Scope string `json:"scope"`
				} `json:"items"`
			} `json:"sections"`
		} `json:"settingsPages"`
	}
	if err := json.Unmarshal(data, &declaration); err != nil {
		return nil, fmt.Errorf("workbench.json: %w", err)
	}
	if _, has := declaration.Settings["global"]; has {
		return nil, errors.New("workbench.json: settings.global is not read; the global keys are the items with scope global in settingsPages")
	}
	var keys []string
	for _, page := range declaration.SettingsPages {
		for _, section := range page.Sections {
			for _, item := range section.Items {
				if item.Scope == "global" {
					keys = append(keys, item.Key)
				}
			}
		}
	}
	if len(keys) == 0 {
		return nil, errors.New("workbench.json declares no setting item with scope global")
	}
	return keys, nil
}

// declaredChromeMetric reads a chrome metric of the embedded declaration as points, such as "38px". The host does not start without it.
func declaredChromeMetric(name string) float64 {
	var declaration struct {
		Chrome map[string]any `json:"chrome"`
	}
	if err := json.Unmarshal(workbenchDeclaration, &declaration); err != nil {
		panic(fmt.Sprintf("workbench.json: %v", err))
	}
	value, ok := declaration.Chrome[name].(string)
	if !ok {
		panic(fmt.Sprintf("workbench.json declares no chrome metric %s as a string", name))
	}
	points, ok := strings.CutSuffix(value, "px")
	if !ok {
		panic(fmt.Sprintf("chrome metric %s is %q, not a length in px", name, value))
	}
	number, err := strconv.ParseFloat(points, 64)
	if err != nil {
		panic(fmt.Sprintf("chrome metric %s is %q: %v", name, value, err))
	}
	return number
}

// GlobalKeys returns the keys that a project setting cannot hold.
func GlobalKeys() []string { return slices.Clone(global) }

// WorkspaceRequest is one storage operation. Kind is one of snapshot, add, patch, remove, move, settings, tabState,
// tabStatePut, notices, noticesPut, tabSession, tabSessionPut, tabSessions, tabFiles, tabFilesRemove, tabFilesMove, roles, rolesPut, rolesStatus, roleDefine, roleDefinitionRemove, role, rolePut,
// roleConfirm and roleRemove.
type WorkspaceRequest struct {
	Kind        string   `json:"kind"`
	ID          string   `json:"id,omitempty"`
	Project     Record   `json:"project,omitempty"`
	Patch       Record   `json:"patch,omitempty"`
	Remove      []string `json:"remove,omitempty"`
	Delta       *int     `json:"delta"`
	Tab         string   `json:"tab,omitempty"`
	Entry       Record   `json:"entry,omitempty"`
	Notices     any      `json:"notices,omitempty"`
	Regions     Record   `json:"regions,omitempty"`
	Roles       Record   `json:"roles,omitempty"`
	Role        any      `json:"role,omitempty"`
	Fingerprint string   `json:"fingerprint,omitempty"`
	// Plugin, Key, Base and Default are the members of the operation pluginData (docs/spec/plugins.md#plugin-data).
	Plugin  string          `json:"plugin,omitempty"`
	Key     string          `json:"key,omitempty"`
	Base    json.RawMessage `json:"base,omitempty"`
	Default json.RawMessage `json:"default,omitempty"`
	// To is the surface to which the operation tabFilesMove moves the tab files of Tab (docs/spec/projects.md#persistence).
	To string `json:"to,omitempty"`
}

// readProjects reads the projects of projects.json, which holds them under the `projects` member beside the format
// member of the stored form (docs/spec/installation.md#stored-data-formats).
// validateProjectsFolder accepts an absolute path or a path that starts with ~/, the base folder of new projects, with the text
// of the workbench (docs/spec/settings.md#values). The value is written as JSON without HTML escaping, as the workbench writes it.
func validateProjectsFolder(value any) error {
	if text, ok := value.(string); ok && (filepath.IsAbs(text) || strings.HasPrefix(text, "~/")) {
		return nil
	}
	var encoded bytes.Buffer
	encoder := json.NewEncoder(&encoded)
	encoder.SetEscapeHTML(false)
	if err := encoder.Encode(value); err != nil {
		return fmt.Errorf("Invalid setting projectsFolder: %w", err)
	}
	return fmt.Errorf("Invalid setting projectsFolder: %s is not an absolute path or a path that starts with ~/", strings.TrimSuffix(encoded.String(), "\n"))
}

// commonSettings reads the common settings file at path; a missing file holds no setting, and a projectsFolder of another form
// refuses the file with its path.
func commonSettings(path string) (Record, error) {
	settings, err := readStored(path, "settings.json", settingsFormat)
	if err != nil || settings == nil {
		return settings, err
	}
	if value, has := settings["projectsFolder"]; has {
		if err := validateProjectsFolder(value); err != nil {
			return nil, fmt.Errorf("%s: %w", path, err)
		}
	}
	return settings, nil
}

// projectSettings reads the overrides of the project settings file at path; a missing file holds no override.
func projectSettings(path string) (Record, error) {
	settings, err := readStored(path, "settings.json", settingsFormat)
	if err != nil {
		return nil, err
	}
	if settings == nil {
		settings = Record{}
	}
	for _, key := range global {
		if _, has := settings[key]; has {
			return nil, fmt.Errorf("%s: %s is global", path, key)
		}
	}
	// The format member is the carrier of the stored form, not a setting, so the snapshot does not show it
	// (docs/spec/installation.md#stored-data-formats).
	delete(settings, "format")
	return settings, nil
}

// checkProjects returns the error that names projects.json when a record has no valid id, root or identity, or an identity of
// another form than the platform's (docs/spec/projects.md#project-identity).
func checkProjects(registry string, projects []Record) error {
	current, err := platform.Current()
	if err != nil {
		return err
	}
	for _, p := range projects {
		id, idOK := p["id"].(string)
		root, rootOK := p["root"].(string)
		identity, identityOK := p["identity"].(string)
		if !idOK || !validProjectID(id) || !rootOK || root == "" || !identityOK || identity == "" {
			return fmt.Errorf("%s: invalid project record", registry)
		}
		if !current.ValidDirectoryIdentity(identity) {
			return fmt.Errorf("projects.json: project %s has the identity %s, not %s", root, identity, current.DirectoryIdentityForm())
		}
	}
	return nil
}

// snapshot returns the project list with the settings of each project, and the common settings. A refused projects.json is
// reported as projectsError with no project and a refused settings.json as settingsError with no common setting, so the page
// starts and shows each error; every write reads the file again and fails with its error without changing it
// (docs/spec/projects.md#settings).
func snapshot(directory string, projects []Record, projectsErr error) (Record, error) {
	document := Record{}
	if projectsErr != nil {
		document["projectsError"] = projectsErr.Error()
		projects = []Record{}
	}
	common, err := commonSettings(filepath.Join(directory, "settings.json"))
	if err != nil {
		document["settingsError"] = err.Error()
		common = nil
	}
	if common == nil {
		// default: a missing or refused settings.json holds no common settings.
		common = Record{}
	}
	for _, p := range projects {
		root, ok := p["root"].(string)
		if !ok {
			return nil, fmt.Errorf("invalid project root")
		}
		// A project settings file that is refused is reported at its project, which the page does not open, so the other
		// projects and the page start (docs/spec/projects.md#settings).
		settings, err := projectSettings(filepath.Join(root, ".soksak", "settings.json"))
		if err != nil {
			p["settingsError"] = err.Error()
			continue
		}
		p["settings"] = settings
	}
	// The format member is the carrier of the stored form, not a setting, so the snapshot does not show it
	// (docs/spec/installation.md#stored-data-formats).
	delete(common, "format")
	if plugins, err := readPluginData(filepath.Join(directory, "plugin-data.json")); err != nil {
		document["pluginDataError"] = err.Error()
	} else {
		document["pluginData"] = plugins
	}
	document["projects"] = projects
	document["common"] = common
	return document, nil
}

func readProjects(path string) ([]Record, error) {
	document, err := readProjectsDocument(path)
	if err != nil || document == nil {
		return []Record{}, err
	}
	projects := []Record{}
	if list, held := document["projects"].([]any); held {
		for _, item := range list {
			record, ok := item.(map[string]any)
			if !ok {
				return nil, fmt.Errorf("%s: a project is not an object", path)
			}
			projects = append(projects, Record(record))
		}
	}
	return projects, nil
}

// projectsFormat and settingsFormat are the current format numbers of the stored files that the host writes
// (docs/spec/installation.md#stored-data-formats).
const (
	projectsFormat = 5
	settingsFormat = 1
)

// writeProjects writes the projects under the `projects` member with the format member of the current form.
func writeProjects(path string, projects []Record) error {
	return writeJSON(path, Record{"format": projectsFormat, "projects": projects})
}

func readJSON(path string, into any) error {
	data, err := sokplatform.ReadSharedFile(path)
	if os.IsNotExist(err) {
		return nil
	}
	if err != nil {
		return err
	}
	if bytes.Equal(bytes.TrimSpace(data), []byte("null")) {
		return fmt.Errorf("%s: expected JSON object or array", path)
	}
	if err = json.Unmarshal(data, into); err != nil {
		return fmt.Errorf("%s: %w", path, err)
	}
	return nil
}

// readStoredValue reads a stored file as JSON. A missing file reads as present false.
func readStoredValue(path string) (value any, present bool, err error) {
	if _, err := os.Stat(path); os.IsNotExist(err) {
		return nil, false, nil
	}
	if err := readJSON(path, &value); err != nil {
		return nil, false, err
	}
	return value, true, nil
}

// formatHolds reports whether the format member of a stored object is the number that the contract requires.
func formatHolds(document map[string]any, format int) bool {
	number, held := document["format"].(float64)
	return held && number == float64(format)
}

// readStored reads a stored file that carries its format in the member format. A missing file reads as nil. A file that is
// not an object, or whose format member is absent or another number, is refused with the file and the number it requires
// (docs/spec/installation.md#stored-data-formats).
func readStored(path, name string, format int) (Record, error) {
	value, present, err := readStoredValue(path)
	if err != nil || !present {
		return nil, err
	}
	document, ok := value.(map[string]any)
	if !ok || !formatHolds(document, format) {
		return nil, formatMustBe(path, name, format)
	}
	return Record(document), nil
}

// readProjectsDocument reads projects.json. A file of another format is refused with the format it holds: the compact JSON text of
// its format member, or null when the member is absent or the file is not an object (docs/spec/agent-roles.md#tab-role-state).
func readProjectsDocument(path string) (Record, error) {
	value, present, err := readStoredValue(path)
	if err != nil || !present {
		return nil, err
	}
	document, ok := value.(map[string]any)
	// Format 4 holds the members of format 5 without its optional members, so it reads as format 5 with the same members and
	// the next write stores format 5: the single exception of the rule (docs/spec/installation.md#stored-data-formats).
	if ok && (formatHolds(document, projectsFormat) || formatHolds(document, projectsFormat-1)) {
		document["format"] = float64(projectsFormat)
		return Record(document), nil
	}
	var found any
	if ok {
		found = document["format"]
	}
	text, err := jsonText(found)
	if err != nil {
		return nil, err
	}
	return nil, fmt.Errorf("%s: projects: format must be %d, found %s", path, projectsFormat, text)
}

// pluginDataFormat is the format of plugin-data.json (docs/spec/installation.md#stored-data-formats).
const pluginDataFormat = 1

// readPluginData reads the plugin keys of plugin-data.json: an object of plugin ids, each an object of keys. A missing file holds no keys
// (docs/spec/plugins.md#plugin-data).
func readPluginData(path string) (Record, error) {
	document, err := readStored(path, "plugin-data.json", pluginDataFormat)
	if err != nil || document == nil {
		return Record{}, err
	}
	plugins, ok := document["plugins"].(map[string]any)
	if !ok || len(document) != 2 {
		return nil, fmt.Errorf("%s: plugin-data.json must hold only format and the object plugins", path)
	}
	for plugin, keys := range plugins {
		if _, ok := keys.(map[string]any); !ok {
			return nil, fmt.Errorf("%s: plugins.%s must be an object", path, plugin)
		}
	}
	return Record(plugins), nil
}

// putPluginData stores one entry of a plugin key in plugin-data.json and leaves the other keys. With base and default it stores the entry
// only when the stored value, or default for a key that stores no entry, equals base as a JSON value, and answers whether it stored the
// entry (docs/spec/plugins.md#plugin-data).
func putPluginData(path string, req WorkspaceRequest) (bool, error) {
	// The entry is read as the decoded JSON that a request of a page carries, so a caller in Go that gives Go numbers is checked alike.
	encoded, err := json.Marshal(req.Entry)
	if err != nil {
		return false, err
	}
	var entry Record
	if err := json.Unmarshal(encoded, &entry); err != nil {
		return false, err
	}
	switch {
	case req.Plugin == "":
		return false, errors.New("pluginData requires plugin")
	case req.Key == "":
		return false, errors.New("pluginData requires key")
	case !isDataEntry(entry):
		return false, errors.New("pluginData requires entry")
	case (req.Base == nil) != (req.Default == nil):
		return false, errors.New("pluginData requires base and default")
	}
	plugins, err := readPluginData(path)
	if err != nil {
		return false, err
	}
	keys, _ := plugins[req.Plugin].(map[string]any) // silent: a plugin that stores no keys starts from none.
	if keys == nil {
		keys = map[string]any{}
	}
	if req.Base != nil {
		var standing, base any
		if err := json.Unmarshal(req.Default, &standing); err != nil {
			return false, fmt.Errorf("pluginData default: %w", err)
		}
		if err := json.Unmarshal(req.Base, &base); err != nil {
			return false, fmt.Errorf("pluginData base: %w", err)
		}
		if stored, held := keys[req.Key].(map[string]any); held {
			standing = stored["value"]
		}
		// Both values are decoded JSON, so the order of members, the form of a number and the escapes of a text make no difference,
		// and numbers compare as double-precision numbers.
		if !reflect.DeepEqual(standing, base) {
			return false, nil
		}
	}
	keys[req.Key] = map[string]any(entry)
	plugins[req.Plugin] = keys
	if err := writeJSON(path, Record{"format": pluginDataFormat, "plugins": plugins}); err != nil {
		return false, err
	}
	EmitHost(LevelInfo, "host.workspace.plugin-data", map[string]any{"plugin": req.Plugin, "key": req.Key})
	return true, nil
}

// isDataEntry tells whether a stored entry has the current form: exactly a positive integer format and a value.
func isDataEntry(entry Record) bool {
	format, held := entry["format"].(float64)
	_, valued := entry["value"]
	return len(entry) == 2 && held && valued && format >= 1 && format == float64(int64(format))
}

// formatMustBe is the refusal of a stored file whose format is not the number that its contract requires.
func formatMustBe(path, name string, format int) error {
	return fmt.Errorf("%s: %s: format must be %d", path, name, format)
}

// storedText returns the text of a stored file that holds value, with two spaces of indent and without a line end, as JSON.stringify
// writes it, so the three hosts write the same text of one value (docs/spec/installation.md#stored-data-formats): the encoder
// writes <, > and & as themselves, and pageText writes U+2028, U+2029 and the number -0 as JSON.stringify does.
func storedText(value any) ([]byte, error) {
	var out bytes.Buffer
	encoder := json.NewEncoder(&out)
	encoder.SetEscapeHTML(false)
	encoder.SetIndent("", "  ")
	if err := encoder.Encode(value); err != nil {
		return nil, err
	}
	return pageText(bytes.TrimSuffix(out.Bytes(), []byte("\n"))), nil
}

// pageText rewrites the JSON text data of encoding/json in the form of JSON.stringify: the escapes \u2028 and \u2029, which
// encoding/json writes in every text, become the characters, and a number -0 becomes 0. An escaped reverse solidus keeps the text
// after it, so a text that holds the letters \u2028 keeps them.
func pageText(data []byte) []byte {
	out := make([]byte, 0, len(data))
	inText := false
	for at := 0; at < len(data); at++ {
		c := data[at]
		switch {
		case inText && c == '\\' && at+5 < len(data) && string(data[at+1:at+5]) == "u202" && (data[at+5] == '8' || data[at+5] == '9'):
			out = append(out, 0xE2, 0x80, 0xA8+data[at+5]-'8')
			at += 5
		case inText && c == '\\' && at+1 < len(data):
			out = append(out, c, data[at+1])
			at++
		case c == '"':
			inText = !inText
			out = append(out, c)
		case !inText && c == '-' && at+1 < len(data) && data[at+1] == '0' && (at+2 == len(data) || !strings.ContainsRune("0123456789.eE", rune(data[at+2]))):
			out = append(out, '0')
			at++
		default:
			out = append(out, c)
		}
	}
	return out
}

func writeJSON(path string, value any) error {
	data, err := storedText(value)
	if err != nil {
		return err
	}
	system, err := platform.Current()
	if err != nil {
		return err
	}
	if err = system.CreatePrivateDirectories(filepath.Dir(path)); err != nil {
		return err
	}
	file, err := os.CreateTemp(filepath.Dir(path), ".settings-*")
	if err != nil {
		return err
	}
	defer os.Remove(file.Name())
	if _, err = file.Write(append(data, '\n')); err == nil {
		err = file.Sync()
	}
	closeErr := file.Close()
	if err != nil {
		return err
	}
	if closeErr != nil {
		return closeErr
	}
	return sokplatform.ReplaceFile(file.Name(), path)
}

// tabStateFormat is the format of tab-state.json, the tab state store of the memory saver (docs/spec/projects.md#persistence).
const tabStateFormat = 1

// readTabState returns the document of tab-state.json as stored, or nil when the file does not exist; the page reader
// checks its format.
func readTabState(path string) (any, error) {
	document, err := readStored(path, "tab-state.json", tabStateFormat)
	if err != nil || document == nil {
		return nil, err
	}
	return document, nil
}

// putTabState sets the entry of tab, or removes it when entry is nil, in tab-state.json and returns the size of the
// written file. Each put changes one entry, so windows that write different tabs keep each other's entries.
func putTabState(path, tab string, entry Record) (any, error) {
	if tab == "" {
		return nil, errors.New("tab state put requires a tab")
	}
	if entry != nil {
		if err := CheckTabStateEntry(tab, entry); err != nil {
			return nil, err
		}
	}
	document, err := readStored(path, "tab-state.json", tabStateFormat)
	if err != nil {
		return nil, err
	}
	tabs := map[string]any{}
	if document != nil {
		stored, ok := document["tabs"].(map[string]any)
		if !ok {
			return nil, fmt.Errorf("%s: tab state tabs is not an object", path)
		}
		tabs = stored
	}
	if entry == nil {
		delete(tabs, tab)
	} else {
		tabs[tab] = entry
	}
	if err := writeJSON(path, Record{"format": tabStateFormat, "tabs": tabs}); err != nil {
		return nil, err
	}
	info, err := os.Stat(path)
	if err != nil {
		return nil, err
	}
	return int(info.Size()), nil
}

// noticesFormat is the format of notices.json, the notice center store (docs/spec/notifications.md#notice-center).
const noticesFormat = 2

// readNotices returns the document of notices.json as stored, or nil when the file does not exist; a document of another
// format is refused with the path of the file.
func readNotices(path string) (any, error) {
	document, err := readStored(path, "notices.json", noticesFormat)
	if err != nil || document == nil {
		return nil, err
	}
	return document, nil
}

// putNotices replaces the list of notices in notices.json and returns the size of the written file. A value that is not a list
// is refused before the file is read, so a refused put leaves the file unchanged.
func putNotices(path string, notices any) (any, error) {
	list, ok := notices.([]any)
	if !ok {
		return nil, errors.New("notices put requires a list of notices")
	}
	if _, err := readStored(path, "notices.json", noticesFormat); err != nil {
		return nil, err
	}
	if err := writeJSON(path, Record{"format": noticesFormat, "notices": list}); err != nil {
		return nil, err
	}
	info, err := os.Stat(path)
	if err != nil {
		return nil, err
	}
	return int(info.Size()), nil
}

// tabLabelMax is the longest label of a tab state entry in characters, Unicode scalar values (docs/spec/native-host.md).
const tabLabelMax = 256

// CheckTabStateEntry refuses an entry that is empty or holds a field other than state {format, value}, kept true and
// a label of 1 to tabLabelMax characters; the first invalid field in name order is named.
func CheckTabStateEntry(tab string, entry Record) error {
	if len(entry) == 0 {
		return fmt.Errorf("invalid tab state entry of %s: empty", tab)
	}
	keys := make([]string, 0, len(entry))
	for key := range entry {
		keys = append(keys, key)
	}
	sort.Strings(keys)
	for _, key := range keys {
		value := entry[key]
		valid := false
		switch key {
		case "kept":
			valid = value == true
		case "label":
			text, ok := value.(string)
			valid = ok && text != "" && len([]rune(text)) <= tabLabelMax
		case "state":
			if state, ok := value.(map[string]any); ok {
				_, hasValue := state["value"]
				valid = len(state) == 2 && hasValue && positiveInteger(state["format"])
			}
		}
		if !valid {
			return fmt.Errorf("invalid tab state entry of %s: %s", tab, key)
		}
	}
	return nil
}

// tabSessionFormat is the format of tab-sessions/<name>.json, the session history of the document regions of one tab or
// section surface (docs/spec/projects.md#persistence).
const tabSessionFormat = 1

// tabSessionNameLimit is the largest file name <name>.json of a session file, in bytes: one file name of the file systems of the hosts.
const tabSessionNameLimit = 255

// tabSessionName returns the file name of the session of tab without .json: the RFC 3986 percent-encoding of the id, which keeps the
// unreserved characters (letters, digits, "-", ".", "_", "~") and writes every other byte as %XX with uppercase hex digits. The
// standard library has no RFC 3986 encoder: url.PathEscape keeps ":", and url.QueryEscape writes a space as "+".
func tabSessionName(tab string) string {
	const hex = "0123456789ABCDEF"
	var name strings.Builder
	for i := 0; i < len(tab); i++ {
		c := tab[i]
		if 'a' <= c && c <= 'z' || 'A' <= c && c <= 'Z' || '0' <= c && c <= '9' || c == '-' || c == '.' || c == '_' || c == '~' {
			name.WriteByte(c)
			continue
		}
		name.WriteByte('%')
		name.WriteByte(hex[c>>4])
		name.WriteByte(hex[c&15])
	}
	return name.String()
}

// tabSessionPath returns the session file of tab in directory. The store takes any non-empty surface id and reads no form of it
// (docs/spec/exposure.md#surface-ids); the encoding holds no "/", so the file stands in the folder. An empty id and an id whose file name
// exceeds tabSessionNameLimit are refused.
func tabSessionPath(directory, tab string) (string, error) {
	if tab == "" {
		return "", errors.New("tab session requires a tab")
	}
	file := tabSessionName(tab) + ".json"
	if len(file) > tabSessionNameLimit {
		return "", fmt.Errorf("tab session file name of %s exceeds %d bytes", tab, tabSessionNameLimit)
	}
	return filepath.Join(directory, "tab-sessions", file), nil
}

// readTabSession returns the document of the session file of tab, or nil when the file does not exist; a document of
// another format or without a regions object is refused with the path of the file.
func readTabSession(directory, tab string) (any, error) {
	path, err := tabSessionPath(directory, tab)
	if err != nil {
		return nil, err
	}
	document, err := readStored(path, "tab-sessions/"+tabSessionName(tab)+".json", tabSessionFormat)
	if err != nil || document == nil {
		return nil, err
	}
	if _, ok := document["regions"].(map[string]any); !ok {
		return nil, fmt.Errorf("%s: tab session regions is not an object", path)
	}
	return document, nil
}

// putTabSession replaces the session file of tab with regions and returns the size of the written file, or removes the
// file and returns nil when regions is nil. Each tab has its own file, so a put rewrites no other tab.
func putTabSession(directory, tab string, regions Record) (any, error) {
	path, err := tabSessionPath(directory, tab)
	if err != nil {
		return nil, err
	}
	if regions == nil {
		if err := os.Remove(path); err != nil && !os.IsNotExist(err) {
			return nil, err
		}
		return nil, nil
	}
	if len(regions) == 0 {
		return nil, fmt.Errorf("invalid tab session of %s: empty", tab)
	}
	names := make([]string, 0, len(regions))
	for name := range regions {
		names = append(names, name)
	}
	sort.Strings(names)
	for _, name := range names {
		region, ok := regions[name].(map[string]any)
		session, isText := region["session"].(string)
		if !ok || len(region) != 1 || !isText || session == "" {
			return nil, fmt.Errorf("invalid tab session region of %s: %s", tab, name)
		}
	}
	if err := writeJSON(path, Record{"format": tabSessionFormat, "regions": regions}); err != nil {
		return nil, err
	}
	info, err := os.Stat(path)
	if err != nil {
		return nil, err
	}
	return int(info.Size()), nil
}

// listTabSessions returns the session ids that have a session file, in name order; an absent directory has none. A file <name>.json
// whose name is not the percent-encoding of the id that it decodes to is refused with its name.
func listTabSessions(directory string) (any, error) {
	files, err := os.ReadDir(filepath.Join(directory, "tab-sessions"))
	if os.IsNotExist(err) {
		return []string{}, nil
	}
	if err != nil {
		return nil, err
	}
	tabs := []string{}
	for _, file := range files {
		// A file without the .json extension is a write in progress of writeJSON, which removes it.
		name, ok := strings.CutSuffix(file.Name(), ".json")
		if !ok || file.IsDir() {
			continue
		}
		// url.PathUnescape decodes %XX and keeps "+", so a name that is not the encoding of its id fails the comparison.
		tab, err := url.PathUnescape(name)
		if err != nil || tab == "" || tabSessionName(tab) != name {
			return nil, fmt.Errorf("tab-sessions/%s does not name a surface id", file.Name())
		}
		tabs = append(tabs, tab)
	}
	sort.Strings(tabs)
	return tabs, nil
}

// positiveInteger reports whether value, decoded from JSON or built by a caller, is a positive integer.
func positiveInteger(value any) bool {
	switch number := value.(type) {
	case float64:
		return number >= 1 && number == float64(int64(number))
	case int:
		return number >= 1
	}
	return false
}

// Directory returns the configuration directory of this storage.
func (w *Workspace) Directory() string {
	return w.directory
}

func (w *Workspace) Apply(req WorkspaceRequest) (any, error) {
	w.mu.Lock()
	defer w.mu.Unlock()
	switch req.Kind {
	case "role":
		return w.roleGet(req.Tab)
	case "rolePut":
		return w.rolePut(req.Tab, req.Role)
	case "roleConfirm":
		return w.roleConfirm(req.Tab, req.Fingerprint)
	case "roleRemove":
		return true, w.roleRemove(req.Tab)
	case "tabState":
		return readTabState(filepath.Join(w.directory, "tab-state.json"))
	case "tabStatePut":
		return putTabState(filepath.Join(w.directory, "tab-state.json"), req.Tab, req.Entry)
	case "notices":
		return readNotices(filepath.Join(w.directory, "notices.json"))
	case "noticesPut":
		return putNotices(filepath.Join(w.directory, "notices.json"), req.Notices)
	case "tabSession":
		return readTabSession(w.directory, req.Tab)
	case "tabSessionPut":
		return putTabSession(w.directory, req.Tab, req.Regions)
	case "tabSessions":
		return listTabSessions(w.directory)
	// The folders of the tab files of the surfaces (docs/spec/projects.md#persistence).
	case "tabFiles":
		return listTabFiles(w.directory)
	case "tabFilesRemove":
		return nil, removeTabFiles(w.directory, req.Tab)
	case "tabFilesMove":
		return nil, moveTabFiles(w.directory, req.Tab, req.To)
	case "roles":
		return readRoles(filepath.Join(w.directory, "roles.json"))
	case "rolesStatus":
		return w.rolesStatus()
	case "roleDefine":
		return w.roleDefine(req.ID, req.Entry)
	case "roleDefinitionRemove":
		return w.roleDefinitionRemove(req.ID)
	case "rolesPut":
		return writeRoles(filepath.Join(w.directory, "roles.json"), req.Roles)
	case "pluginData":
		return putPluginData(filepath.Join(w.directory, "plugin-data.json"), req)
	}
	registry := filepath.Join(w.directory, "projects.json")
	// The file holds the projects under the `projects` member beside the format member (docs/spec/installation.md#stored-data-formats).
	projects, err := readProjects(registry)
	if err == nil {
		err = checkProjects(registry, projects)
	}
	if req.Kind == "snapshot" {
		return snapshot(w.directory, projects, err)
	}
	if err != nil {
		return nil, err
	}
	at := -1
	for i, p := range projects {
		if p["id"] == req.ID {
			at = i
			break
		}
	}
	switch req.Kind {
	case "add":
		for _, p := range projects {
			if p["root"] == req.Project["root"] || p["identity"] == req.Project["identity"] {
				return p, nil
			}
		}
		delete(req.Project, "settings")
		projects = append(projects, req.Project)
		if err := writeProjects(registry, projects); err != nil {
			return nil, err
		}
		return req.Project, nil
	case "patch":
		if at < 0 {
			return false, nil
		}
		for key, value := range req.Patch {
			switch key {
			case "spaces":
				keepStoredRoles(projects, value)
				projects[at][key] = value
			case "title", "color", "activeSpaceId", "named", "geometry", "pinned", "lastOpened", "plugins":
				projects[at][key] = value
			default:
				return nil, fmt.Errorf("invalid project field: %s", key)
			}
		}
	case "remove":
		if at < 0 {
			return nil, nil
		}
		projects = append(projects[:at], projects[at+1:]...)
	case "move":
		if at < 0 {
			return nil, nil
		}
		if req.Delta == nil {
			return nil, errors.New("move delta is missing")
		}
		to := at + *req.Delta
		if to < 0 || to >= len(projects) {
			return nil, nil
		}
		project := projects[at]
		projects = append(projects[:at], projects[at+1:]...)
		projects = append(projects, nil)
		copy(projects[to+1:], projects[to:])
		projects[to] = project
	case "settings":
		path := filepath.Join(w.directory, "settings.json")
		if req.ID != "" {
			if at < 0 {
				return nil, fmt.Errorf("unknown project: %s", req.ID)
			}
			for _, key := range global {
				if _, has := req.Patch[key]; has {
					return nil, fmt.Errorf("%s is global", key)
				}
			}
			path = filepath.Join(projects[at]["root"].(string), ".soksak", "settings.json")
		}
		if value, has := req.Patch["projectsFolder"]; has {
			if err := validateProjectsFolder(value); err != nil {
				return nil, err
			}
		}
		read := commonSettings
		if req.ID != "" {
			read = func(path string) (Record, error) { return readStored(path, "settings.json", settingsFormat) }
		}
		settings, err := read(path)
		if err != nil {
			return nil, err
		}
		if settings == nil {
			settings = Record{}
		}
		set := make([]string, 0, len(req.Patch))
		for key, value := range req.Patch {
			settings[key] = value
			set = append(set, key)
		}
		var removed []string
		for _, key := range req.Remove {
			if _, has := settings[key]; has {
				delete(settings, key)
				removed = append(removed, key)
			}
		}
		settings["format"] = settingsFormat
		if err := writeJSON(path, settings); err != nil {
			return nil, err
		}
		scope := "common"
		if req.ID != "" {
			scope = req.ID
		}
		sort.Strings(set)
		sort.Strings(removed)
		EmitHost(LevelInfo, "host.workspace.settings", map[string]any{"scope": scope, "set": strings.Join(set, ","), "removed": strings.Join(removed, ",")})
		return nil, nil
	default:
		return nil, fmt.Errorf("unknown workspace operation: %s", req.Kind)
	}
	return true, writeProjects(registry, projects)
}

// Workspace performs the storage operations. add checks and stores the project folder, snapshot returns
// the open project ids together, and the other operations publish workspace-changed to all windows.
func (h *Host) Workspace(requestJSON json.RawMessage) (any, error) {
	req, err := argument[WorkspaceRequest]("request", requestJSON)
	if err != nil {
		return nil, err
	}
	return h.runWorkspace(req)
}

func (h *Host) runWorkspace(req WorkspaceRequest) (any, error) {
	if req.Kind == "add" {
		root, ok := req.Project["root"].(string)
		if !ok {
			return nil, fmt.Errorf("invalid project root")
		}
		folder, err := ResolveProjectFolder(root)
		if err != nil {
			return nil, err
		}
		req.Project["root"], req.Project["identity"] = folder.Root, folder.Identity
	}
	result, err := h.workspace.Apply(req)
	if err != nil && req.Kind == "roleDefine" {
		// A define writes roles.json and may change some tabs before a later tab fails, so every window reads the layout again.
		h.notifyWorkspace()
	}
	if err == nil {
		switch req.Kind {
		case "pluginData":
			// Only a stored entry changes the plugin keys, so a replace that stored nothing notifies no window.
			if result == true {
				h.notifyWorkspace()
			}
		case "tabState", "tabStatePut", "notices", "noticesPut", "tabSession", "tabSessionPut", "tabSessions", "tabFiles", "tabFilesRemove", "tabFilesMove", "roles", "rolesPut", "rolesStatus", "role":
			// The tab state store, the notice store, the tab sessions, the tab files, the role definitions and the role read change no
			// project or setting, so no window is notified. The role writes change projects.json, so every window reads its spaces again.
		case "snapshot":
			h.mu.Lock()
			ids := make([]string, 0, len(h.owners))
			for id := range h.owners {
				ids = append(ids, id)
			}
			h.mu.Unlock()
			result.(Record)["open"] = ids
		default:
			h.notifyWorkspace()
		}
	}
	return result, err
}
