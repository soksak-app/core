package sok

// The plugin.json checks of the page reader (validateManifest of packages/plugin-api/index.js). ValidateManifest applies the
// reader's checks in the reader's order with the reader's error texts, so pack and install refuse exactly the manifests that
// the page refuses (docs/spec/installation.md#plugin-release). The reader checks the members of each object in sorted key
// order, and so does this file, so the first refused member is the same in both. The checks use the reader's own rules:
// the version regular expressions of the reader and the UTF-16 length that the reader's string length counts.

import (
	"bytes"
	_ "embed"
	"encoding/json"
	"fmt"
	"math"
	"regexp"
	"slices"
	"sort"
	"strconv"
	"strings"
	"unicode"
	"unicode/utf8"
)

var (
	idPattern         = regexp.MustCompile(`^[a-z][a-z0-9-]*$`)
	packagePattern    = regexp.MustCompile(`^(@[a-z0-9-]+/)?[a-z0-9-]+$`)
	regionPattern     = regexp.MustCompile(`^[a-z0-9][a-z0-9-]{0,63}$`)
	tokenPattern      = regexp.MustCompile(`^--[a-z][a-z0-9-]*$`)
	settingPattern    = regexp.MustCompile(`^[a-z][A-Za-z0-9-]*(\.[a-z][A-Za-z0-9-]*)*$`)
	versionPattern    = regexp.MustCompile(`^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$`)
	boundedRangeRe    = regexp.MustCompile(`^>=(\S+) <(\S+)$`)
	lowerRangeRe      = regexp.MustCompile(`^>=(\S+)$`)
	barePattern       = regexp.MustCompile(`^(@[a-z0-9-]+/)?[a-z0-9][a-z0-9._-]*(/[A-Za-z0-9._-]+)*$`)
	exposeNamePattern = regexp.MustCompile(`^[a-z0-9]+([.-][a-z0-9]+)*$`)
	extensionPattern  = regexp.MustCompile(`^[a-z0-9]+$`)
	addressPattern    = regexp.MustCompile(`(?i)^https?://[^/]`)
)

// The limits that the reader names (PLUGIN_DESCRIPTION_MAX, SETTING_LABEL_MAX, SETTING_DESCRIPTION_MAX, ADDRESS_MAX,
// SET_TITLE_MAX, MENU_TITLE_MAX), in characters (docs/spec/text-limits.md#unit). A folder path takes the limit of an address,
// as in the reader.
const (
	pluginDescriptionMax  = 200
	settingLabelMax       = 40
	settingDescriptionMax = 200
	addressMax            = 2048
	setTitleMax           = 40
	makerMax              = 100
	menuTitleMax          = 40
)

// topLevelKeys are the members that plugin.json may hold (validateManifest).
var topLevelKeys = []string{"id", "name", "description", "maker", "mark", "icon", "surface", "sections", "service", "preview", "dependencies",
	"background", "programs", "exposes", "settings", "data", "sidebars", "dialogs", "extends", "contributes", "events", "sessions", "accounts",
	"categories", "requires", "grants", "tabOverlays", "ui"}

// pluginCategoryCases is the case file of the plugin categories (docs/spec/cases/plugin-categories.json), the one authored list of core.
// The copy beside this file is made by make copy-sok-json.
//
//go:embed plugin-categories.json
var pluginCategoryCases []byte

// pluginCategories are the plugin categories of core (docs/spec/plugins.md#plugin-categories), read from the case file. A copy that does
// not parse stops the program at start, because every plugin category check would otherwise judge against an empty list.
var pluginCategories, pluginCategoryFunctions = loadPluginCategories()

func loadPluginCategories() ([]string, []string) {
	var table struct {
		Categories []string `json:"categories"`
		Functions  []string `json:"functions"`
	}
	if err := json.Unmarshal(pluginCategoryCases, &table); err != nil {
		panic("plugin-categories.json: " + err.Error())
	}
	if len(table.Categories) == 0 {
		panic("plugin-categories.json: the case file holds no plugin category")
	}
	return table.Categories, table.Functions
}

// PluginCategories returns the plugin categories of core.
func PluginCategories() []string {
	return slices.Clone(pluginCategories)
}

// jsValueText writes a value the way the reader's template text shows it: null as null, a list joined by commas with
// null entries empty, and an object as [object Object].
func jsValueText(value any) string {
	switch v := value.(type) {
	case nil:
		return "null"
	case string:
		return v
	case bool:
		return strconv.FormatBool(v)
	case json.Number:
		return v.String()
	case []any:
		parts := make([]string, len(v))
		for i, item := range v {
			if item != nil {
				parts[i] = jsValueText(item)
			}
		}
		return strings.Join(parts, ",")
	}
	return "[object Object]"
}

// jsFieldText writes a member of an object the way the reader's template text shows it: undefined when it is absent.
func jsFieldText(m map[string]any, key string) string {
	value, ok := m[key]
	if !ok {
		return "undefined"
	}
	return jsValueText(value)
}

// integerValue reports whether the value is a JSON number with an integer value, and returns it.
func integerValue(value any) (float64, bool) {
	n, ok := value.(json.Number)
	if !ok {
		return 0, false
	}
	f, err := n.Float64()
	if err != nil || f != math.Trunc(f) {
		return 0, false
	}
	return f, true
}

// isText reports whether the value is a non-empty string (isText of the reader).
// isSideOrder reports whether the value holds the four sides, each once (isSideOrder of the reader).
// isRowControl reports whether an entry of rowControls is "toggle", or {select: "sidebar-sets", prefix} with a text prefix
// (docs/spec/settings.md#controls).
func isRowControl(entry any) bool {
	if entry == "toggle" {
		return true
	}
	object, isObject := entry.(map[string]any)
	if !isObject || len(object) != 2 {
		return false
	}
	// silent: a select that is not text is not sidebar-sets, so the entry is refused by the return value.
	source, _ := object["select"].(string)
	_, isText := object["prefix"].(string)
	return source == "sidebar-sets" && isText
}

func isSideOrder(value any) bool {
	list, isList := value.([]any)
	if !isList || len(list) != 4 {
		return false
	}
	for _, side := range []string{"left", "right", "top", "bottom"} {
		count := 0
		for _, item := range list {
			if text, isText := item.(string); isText && text == side {
				count++
			}
		}
		if count != 1 {
			return false
		}
	}
	return true
}

func isText(value any) bool {
	s, ok := value.(string)
	return ok && s != ""
}

// isModulePath reports whether the value is a JavaScript path inside the package (isModulePath of the reader).
func isModulePath(value any) bool {
	path, ok := value.(string)
	return ok && path != "" && !strings.HasPrefix(path, "/") && !slices.Contains(strings.Split(path, "/"), "..") && strings.HasSuffix(path, ".js")
}

// compareVersion compares two versions by their numeric parts, the first differing part deciding. The parts have no
// leading zeros (versionPattern), so a longer part is the larger number and equal lengths compare as text.
func compareVersion(a, b string) int {
	x, y := strings.Split(a, "."), strings.Split(b, ".")
	for i := range x {
		if len(x[i]) != len(y[i]) {
			if len(x[i]) < len(y[i]) {
				return -1
			}
			return 1
		}
		if x[i] != y[i] {
			if x[i] < y[i] {
				return -1
			}
			return 1
		}
	}
	return 0
}

// isRange reports whether the value is a version range of docs/spec/installation.md#versions-and-ranges, with the reader's
// forms: `*`, `x.y.z`, `^x.y.z`, `~x.y.z`, `>=x.y.z`, and `>=x.y.z <a.b.c` whose lower bound is below the upper bound, or a
// union of such forms joined by rangeSeparator.
func isRange(value any) bool {
	s, ok := value.(string)
	if !ok {
		return false
	}
	return !slices.ContainsFunc(strings.Split(s, rangeSeparator), func(part string) bool { return !isRangeForm(part) })
}

// isRangeForm reports whether the text is one form of a range, as isRange reads it.
func isRangeForm(s string) bool {
	if s == "*" {
		return true
	}
	if m := boundedRangeRe.FindStringSubmatch(s); m != nil {
		return versionPattern.MatchString(m[1]) && versionPattern.MatchString(m[2]) && compareVersion(m[1], m[2]) < 0
	}
	if m := lowerRangeRe.FindStringSubmatch(s); m != nil {
		return versionPattern.MatchString(m[1])
	}
	// One operator ^ or ~ comes before the version; a second operator makes no range.
	if strings.HasPrefix(s, "^") || strings.HasPrefix(s, "~") {
		s = s[1:]
	}
	return versionPattern.MatchString(s)
}

// sameJSON reports whether two values are equal as JSON values: objects have the same members whatever their order, and
// numbers have the same value.
func sameJSON(a, b any) bool {
	switch x := a.(type) {
	case nil:
		return b == nil
	case string:
		y, ok := b.(string)
		return ok && x == y
	case bool:
		y, ok := b.(bool)
		return ok && x == y
	case json.Number:
		y, ok := b.(json.Number)
		if !ok {
			return false
		}
		f, errX := x.Float64()
		g, errY := y.Float64()
		return errX == nil && errY == nil && f == g
	case []any:
		y, ok := b.([]any)
		if !ok || len(x) != len(y) {
			return false
		}
		for i := range x {
			if !sameJSON(x[i], y[i]) {
				return false
			}
		}
		return true
	case map[string]any:
		y, ok := b.(map[string]any)
		if !ok || len(x) != len(y) {
			return false
		}
		for key, value := range x {
			other, ok := y[key]
			if !ok || !sameJSON(value, other) {
				return false
			}
		}
		return true
	}
	return false
}

// schemaTypes are the names that a schema type may use (SCHEMA_TYPES of packages/plugin-api).
var schemaTypes = []string{"string", "number", "integer", "boolean", "object", "array", "null"}

// schemaKeywords are the keywords that a schema may hold (checkSchema of packages/plugin-api).
var schemaKeywords = []string{"type", "properties", "required", "items", "enum", "minimum", "maximum", "secret"}

// checkSchema checks a schema the way the reader does: only the keywords of schemaKeywords, a type that is a name of
// schemaTypes or a non-empty list of them, an object of properties, a non-empty list of distinct names of properties as required,
// a schema of items, a non-empty list of enum, numbers as minimum and maximum with minimum not above maximum, and a boolean secret.
// where names the schema in the error.
func checkSchema(where string, value any) error {
	schema, ok := value.(map[string]any)
	if !ok {
		return fmt.Errorf("%s: schema must be an object", where)
	}
	if err := only(where, schema, schemaKeywords...); err != nil {
		return err
	}
	if raw, ok := schema["secret"]; ok {
		if _, isBool := raw.(bool); !isBool {
			return fmt.Errorf("%s: secret must be a boolean", where)
		}
	}
	if raw, ok := schema["type"]; ok && !validSchemaType(raw) {
		return fmt.Errorf("%s: unknown schema type %s", where, quote(raw))
	}
	if raw, ok := schema["properties"]; ok {
		properties, ok := raw.(map[string]any)
		if !ok {
			return fmt.Errorf("%s: properties must be an object", where)
		}
		for _, key := range sortedKeys(properties) {
			if err := checkSchema(where+"."+key, properties[key]); err != nil {
				return err
			}
		}
	}
	if raw, ok := schema["required"]; ok && !validRequired(raw, schema["properties"]) {
		return fmt.Errorf("%s: required must be a non-empty list of distinct names of properties", where)
	}
	if raw, ok := schema["items"]; ok {
		if err := checkSchema(where+"[]", raw); err != nil {
			return err
		}
	}
	if raw, ok := schema["enum"]; ok {
		if list, ok := raw.([]any); !ok || len(list) == 0 {
			return fmt.Errorf("%s: enum must be a non-empty array", where)
		}
	}
	bounds := map[string]float64{}
	for _, bound := range []string{"minimum", "maximum"} {
		raw, ok := schema[bound]
		if !ok {
			continue
		}
		number, isNumber := schemaNumber(raw)
		if !isNumber {
			return fmt.Errorf("%s: %s must be a number", where, bound)
		}
		bounds[bound] = number
	}
	minimum, hasMinimum := bounds["minimum"]
	maximum, hasMaximum := bounds["maximum"]
	if hasMinimum && hasMaximum && minimum > maximum {
		return fmt.Errorf("%s: minimum must not be greater than maximum", where)
	}
	return nil
}

// schemaNumber returns the value of a JSON number, as the reader decodes it, and false for another value or a number that a
// float64 does not hold.
func schemaNumber(value any) (float64, bool) {
	n, ok := value.(json.Number)
	if !ok {
		return 0, false
	}
	f, err := n.Float64()
	return f, err == nil && !math.IsInf(f, 0)
}

// validRequired reports whether required is a non-empty list of distinct names of the members of properties.
func validRequired(raw, properties any) bool {
	names, ok := raw.([]any)
	members, declared := properties.(map[string]any)
	if !ok || len(names) == 0 || !declared {
		return false
	}
	seen := map[string]bool{}
	for _, name := range names {
		key, ok := name.(string)
		if _, member := members[key]; !ok || !member || seen[key] {
			return false
		}
		seen[key] = true
	}
	return true
}

// validSchemaType reports whether a type is a name of schemaTypes, or a non-empty list of such names.
func validSchemaType(raw any) bool {
	names, ok := raw.([]any)
	if !ok {
		names = []any{raw}
	}
	if len(names) == 0 {
		return false
	}
	for _, name := range names {
		if s, ok := name.(string); !ok || !slices.Contains(schemaTypes, s) {
			return false
		}
	}
	return true
}

// schemaTypeMatches reports whether a value has the type name (the matchers of SCHEMA_TYPES).
func schemaTypeMatches(name string, value any) bool {
	switch name {
	case "string":
		_, ok := value.(string)
		return ok
	case "number":
		n, ok := value.(json.Number)
		if !ok {
			return false
		}
		f, err := n.Float64()
		return err == nil && !math.IsInf(f, 0)
	case "integer":
		_, ok := integerValue(value)
		return ok
	case "boolean":
		_, ok := value.(bool)
		return ok
	case "object":
		_, ok := value.(map[string]any)
		return ok
	case "array":
		_, ok := value.([]any)
		return ok
	case "null":
		return value == nil
	}
	return false
}

// MatchesSchema reports whether a value satisfies a schema that checkSchema accepted (matchesSchema of the reader).
// properties checks only the members that the value has, and an object lacks no member that required names.
func MatchesSchema(schema map[string]any, value any) bool {
	if raw, ok := schema["required"]; ok {
		if object, isObject := value.(map[string]any); isObject {
			// default: checkSchema refused a required list of other values before a value is matched.
			names, _ := raw.([]any)
			// default: checkSchema refused a required list whose members are not names, so each member is a string.
			if slices.ContainsFunc(names, func(name any) bool { key, _ := name.(string); _, has := object[key]; return !has }) {
				return false
			}
		}
	}
	if raw, ok := schema["enum"]; ok {
		// default: checkSchema refused an enum that is not a non-empty list before a value is matched.
		list, _ := raw.([]any)
		if !slices.ContainsFunc(list, func(item any) bool { return sameJSON(item, value) }) {
			return false
		}
	}
	if raw, ok := schema["type"]; ok {
		names, isList := raw.([]any)
		if !isList {
			names = []any{raw}
		}
		if !slices.ContainsFunc(names, func(name any) bool {
			// default: checkSchema refused a type name that is not text before a value is matched; no value matches it.
			s, _ := name.(string)
			return schemaTypeMatches(s, value)
		}) {
			return false
		}
	}
	// The range limits a number only; a value of another kind is not limited by it. checkSchema refused a bound that is no number
	// before a value is matched.
	if number, isNumber := schemaNumber(value); isNumber {
		if raw, ok := schema["minimum"]; ok {
			if minimum, bounded := schemaNumber(raw); bounded && number < minimum {
				return false
			}
		}
		if raw, ok := schema["maximum"]; ok {
			if maximum, bounded := schemaNumber(raw); bounded && number > maximum {
				return false
			}
		}
	}
	if raw, ok := schema["properties"]; ok {
		if object, isObject := value.(map[string]any); isObject {
			// default: checkSchema refused properties that are not an object before a value is matched.
			properties, _ := raw.(map[string]any)
			for _, key := range sortedKeys(properties) {
				if sub, has := object[key]; has && !MatchesSchema(properties[key].(map[string]any), sub) {
					return false
				}
			}
		}
	}
	if raw, ok := schema["items"]; ok {
		if list, isList := value.([]any); isList {
			for _, item := range list {
				if !MatchesSchema(raw.(map[string]any), item) {
					return false
				}
			}
		}
	}
	return true
}

// MatchesSchemaText reports whether the JSON text value matches the JSON text schema, both read with their numbers as json.Number
// as the reader reads a manifest, so a reader that holds decoded values checks them with the one matcher of the subset.
func MatchesSchemaText(schema, value []byte) (bool, error) {
	var keywords map[string]any
	if err := decodeNumbered(schema, &keywords); err != nil {
		return false, fmt.Errorf("schema: %w", err)
	}
	if keywords == nil {
		return false, fmt.Errorf("schema: %s is not an object", schema)
	}
	var decoded any
	if err := decodeNumbered(value, &decoded); err != nil {
		return false, fmt.Errorf("value: %w", err)
	}
	return MatchesSchema(keywords, decoded), nil
}

// decodeNumbered decodes JSON text into into with its numbers as json.Number.
func decodeNumbered(text []byte, into any) error {
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.UseNumber()
	return decoder.Decode(into)
}

// installedPluginsFile names the installed plugin document in the errors of its checks.
const installedPluginsFile = "installed-plugins.json"

// operationFieldPattern is the form of the field that names the operation of a sidecar message.
var operationFieldPattern = regexp.MustCompile(`^[a-zA-Z][a-zA-Z0-9_]*$`)

// AcceptedInstalled is what a window keeps of the installed plugin document: the accepted plugins and each refusal.
type AcceptedInstalled struct {
	Plugins []any
	Errors  []InstalledRefusal
}

// InstalledRefusal is the error of a refused entry of the installed plugin document. Plugin is the id of the refused plugin, or empty when
// the entry has no text id or the whole document is an error, so the window shows the refusal as a notice of that plugin
// (docs/spec/installation.md#serving-installed-plugins).
type InstalledRefusal struct {
	Plugin string
	Text   string
}

// AcceptInstalledPlugins checks a parsed installed plugin document with the rules of the page reader (acceptInstalledPlugins of
// packages/plugin-api/index.js). A plugin that is refused is left out with its refusal, which names its id when it is text. An { error } document
// accepts no plugin and answers its error. A document of another form, and two accepted plugins with one id or package, are errors.
func AcceptInstalledPlugins(value any) (AcceptedInstalled, error) {
	accepted := AcceptedInstalled{Plugins: []any{}, Errors: []InstalledRefusal{}}
	document, ok := value.(map[string]any)
	if !ok {
		return accepted, fmt.Errorf("%s: expected an object", installedPluginsFile)
	}
	if failure, ok := document["error"]; ok {
		if !isText(failure) {
			return accepted, fmt.Errorf("%s: error must be text", installedPluginsFile)
		}
		accepted.Errors = append(accepted.Errors, InstalledRefusal{Text: "installed plugins: " + failure.(string)})
		return accepted, nil
	}
	if err := only(installedPluginsFile, document, "plugins"); err != nil {
		return accepted, err
	}
	plugins, ok := document["plugins"].([]any)
	if !ok {
		return accepted, fmt.Errorf("%s: plugins must be an array", installedPluginsFile)
	}
	for _, plugin := range plugins {
		err := checkInstalledPlugin(plugin)
		if err == nil {
			accepted.Plugins = append(accepted.Plugins, plugin)
			continue
		}
		refusal := InstalledRefusal{Text: err.Error()}
		if entry, ok := plugin.(map[string]any); ok && isText(entry["id"]) {
			refusal.Plugin = entry["id"].(string)
		}
		accepted.Errors = append(accepted.Errors, refusal)
	}
	ids := map[string]bool{}
	packages := map[string]bool{}
	for _, plugin := range accepted.Plugins {
		entry := plugin.(map[string]any)
		id, name := entry["id"].(string), entry["package"].(string)
		if ids[id] {
			return accepted, fmt.Errorf("%s: plugin %s appears twice", installedPluginsFile, id)
		}
		if packages[name] {
			return accepted, fmt.Errorf("%s: package %s appears twice", installedPluginsFile, name)
		}
		ids[id], packages[name] = true, true
	}
	return accepted, nil
}

// checkInstalledPlugin checks one entry of the installed plugin document: { id, package, version, folder, manifest, sidecars?, diagnostics? }.
// The error names the plugin.
func checkInstalledPlugin(value any) error {
	plugin, ok := value.(map[string]any)
	if !ok {
		return fmt.Errorf("%s: every plugin must be an object", installedPluginsFile)
	}
	id := jsFieldText(plugin, "id")
	if err := only(installedPluginsFile+" plugin "+id, plugin, "id", "package", "version", "folder", "manifest", "sidecars", "diagnostics"); err != nil {
		return err
	}
	if !isText(plugin["id"]) || !idPattern.MatchString(id) {
		return fmt.Errorf("%s: plugin id %s is invalid", installedPluginsFile, id)
	}
	if name, ok := plugin["package"].(string); !ok || !packagePattern.MatchString(name) {
		return fmt.Errorf("%s: plugin %s package must be a package.json name", installedPluginsFile, id)
	}
	if !isText(plugin["version"]) {
		return fmt.Errorf("%s: plugin %s version is required", installedPluginsFile, id)
	}
	if folder, ok := plugin["folder"].(string); !ok || !IsAbsolutePath(folder) {
		return fmt.Errorf("%s: plugin %s folder must be an absolute path", installedPluginsFile, id)
	}
	if _, ok := plugin["manifest"]; !ok {
		return fmt.Errorf("%s: plugin %s manifest is required", installedPluginsFile, id)
	}
	manifest, ok := plugin["manifest"].(map[string]any)
	if !ok || manifest["id"] != plugin["id"] {
		return fmt.Errorf("%s: plugin %s has a plugin.json with id %s", installedPluginsFile, id, jsFieldText(manifest, "id"))
	}
	if err := ValidateManifest(manifest); err != nil {
		// States which installed plugin the rejected manifest belongs to.
		return fmt.Errorf("installed plugin %s %s (%s): %w", id, plugin["version"], plugin["package"], err)
	}
	if sidecars, ok := plugin["sidecars"]; ok {
		// silent: ValidateManifest checked the form, and a plugin without dependencies has no sidecar whose facts are checked.
		dependencies, _ := manifest["dependencies"].(map[string]any)
		if err := checkSidecarFacts(installedPluginsFile+": plugin "+id, sidecars, dependencies); err != nil {
			return err
		}
	}
	if diagnostics, ok := plugin["diagnostics"]; ok {
		if _, ok := diagnostics.(map[string]any); !ok {
			return fmt.Errorf("%s: plugin %s diagnostics must be an object", installedPluginsFile, id)
		}
	}
	return nil
}

// checkSidecarFacts checks the sidecar facts of an installed plugin: each sidecar dependency maps to the message form of its
// sidecar.json. A name that is not a dependency is refused.
func checkSidecarFacts(where string, raw any, dependencies map[string]any) error {
	sidecars, ok := raw.(map[string]any)
	if !ok {
		return fmt.Errorf("%s: sidecars must map sidecars to facts", where)
	}
	for _, name := range sortedKeys(sidecars) {
		if _, ok := dependencies[name]; !ok {
			return fmt.Errorf("%s: sidecars %s is not a dependency", where, name)
		}
		sidecarWhere := where + " sidecar " + name
		facts, ok := sidecars[name].(map[string]any)
		if !ok {
			return fmt.Errorf("%s: facts must be an object", sidecarWhere)
		}
		if err := only(sidecarWhere, facts, "message"); err != nil {
			return err
		}
		if declared, ok := facts["message"]; ok {
			message, ok := declared.(map[string]any)
			if !ok {
				return fmt.Errorf("%s: message must be an object", sidecarWhere)
			}
			if err := only(sidecarWhere+" message", message, "form", "operationField"); err != nil {
				return err
			}
			if message["form"] != "json-object" {
				return fmt.Errorf("%s: message form must be json-object", sidecarWhere)
			}
			if field, ok := message["operationField"].(string); !ok || !operationFieldPattern.MatchString(field) {
				return fmt.Errorf("%s: message operationField must be a field name", sidecarWhere)
			}
		}
	}
	return nil
}

// The core declarations that a plugin's settings items name. The copies beside this file are generated from packages/workbench by
// `make copy-sok-json` (git-ignored), so the install check reads the same icon map and shortcuts as the core. A go build or go test
// of this module without that copy fails at the embed below with `pattern workbench.json: no matching files found`; run
// `make copy-sok-json` first, or run the make target that builds or tests the module.
//
//go:embed workbench.json
var coreWorkbench []byte

//go:embed shortcuts.json
var coreShortcuts []byte

// validateCoreReferences checks that the icon of each Button and each Segmented icon, and the shortcut of each Search, are
// declared by the core files (docs/spec/settings.md#declarations). It runs after ValidateManifest, so the settings have their shape.
func validateCoreReferences(manifest map[string]any) error {
	raw, present := manifest["settings"]
	if !present {
		return nil
	}
	pages, ok := raw.([]any)
	if !ok {
		return fmt.Errorf("plugin.json: settings must be an array")
	}
	var workbench struct {
		Icons map[string]json.RawMessage `json:"icons"`
	}
	if err := json.Unmarshal(coreWorkbench, &workbench); err != nil {
		return fmt.Errorf("workbench.json: %w", err)
	}
	var shortcuts struct {
		Shortcuts []struct {
			Command string `json:"command"`
		} `json:"shortcuts"`
	}
	if err := json.Unmarshal(coreShortcuts, &shortcuts); err != nil {
		return fmt.Errorf("shortcuts.json: %w", err)
	}
	commands := map[string]bool{}
	for _, entry := range shortcuts.Shortcuts {
		commands[entry.Command] = true
	}
	where := "plugin " + jsFieldText(manifest, "id")
	iconError := func(place, icon string) error {
		return settingError(where, place, "icon "+icon+" is not in the icon map of workbench.json")
	}
	for _, rawPage := range pages {
		page, ok := rawPage.(map[string]any)
		if !ok {
			return settingError(where, "", "each page must be an object")
		}
		sections, ok := page["sections"].([]any)
		if !ok {
			return settingError(where, "", "sections must be an array")
		}
		for _, rawSection := range sections {
			section, ok := rawSection.(map[string]any)
			if !ok {
				return settingError(where, "", "each section must be an object")
			}
			items, ok := section["items"].([]any)
			if !ok {
				return settingError(where, "", "items must be an array")
			}
			for index, rawItem := range items {
				item, ok := rawItem.(map[string]any)
				if !ok {
					return settingError(where, "", "each item must be an object")
				}
				place := fmt.Sprintf("page %s, section %s, item %d", jsFieldText(page, "id"), jsFieldText(section, "id"), index)
				switch item["component"] {
				case "Button":
					if icon, has := item["icon"].(string); has {
						if _, declared := workbench.Icons[icon]; !declared {
							return iconError(place, icon)
						}
					}
				case "Segmented":
					icons, has := item["icons"].(map[string]any)
					if !has {
						continue
					}
					// Sorted keys make the first refused icon the same in every run.
					keys := make([]string, 0, len(icons))
					for key := range icons {
						keys = append(keys, key)
					}
					sort.Strings(keys)
					for _, key := range keys {
						// silent: an icon that is not text is undeclared, and iconError refuses it.
						icon, _ := icons[key].(string)
						if _, declared := workbench.Icons[icon]; !declared {
							return iconError(place, icon)
						}
					}
				case "Search":
					if shortcut, has := item["shortcut"].(string); has && !commands[shortcut] {
						return settingError(where, place, "shortcut "+shortcut+" is not the command of an entry of shortcuts.json")
					}
				}
			}
		}
	}
	return nil
}

// ValidateManifest checks a parsed plugin.json with the rules of the page reader and returns the first refused member
// as the reader's error text (validateManifest of packages/plugin-api/index.js).
func ValidateManifest(value any) error {
	manifest, ok := value.(map[string]any)
	if !ok {
		return fmt.Errorf("plugin.json: expected an object")
	}
	if _, ok := manifest["state"]; ok {
		return fmt.Errorf("plugin %s: state is removed; a plugin declares its project data with data (docs/spec/plugins.md#project-data)", jsFieldText(manifest, "id"))
	}
	// The plugin host members are removed: a section is a view of the plugin (docs/spec/plugins.md#sections).
	for _, member := range []string{"host", "hostOperations"} {
		if _, ok := manifest[member]; ok {
			return fmt.Errorf("plugin %s: %s is removed; a section is a view of the plugin", jsFieldText(manifest, "id"), member)
		}
	}
	// The settings view is removed: a plugin declares its settings, which the settings tab draws (docs/spec/settings.md#controls).
	if _, ok := manifest["settingsView"]; ok {
		return fmt.Errorf("plugin %s: settingsView is removed; a plugin declares its settings", jsFieldText(manifest, "id"))
	}
	// The tab actions are removed: a plugin draws its view of a tab as a tab overlay over that tab (docs/spec/plugins.md#tab-overlays).
	if _, ok := manifest["tabActions"]; ok {
		return fmt.Errorf("plugin %s: tabActions is removed; a plugin declares tabOverlays", jsFieldText(manifest, "id"))
	}
	if err := only("plugin.json", manifest, topLevelKeys...); err != nil {
		return err
	}
	if events, ok := manifest["events"]; ok {
		if !isText(events) || strings.HasPrefix(events.(string), "/") || slices.Contains(strings.Split(events.(string), "/"), "..") {
			return fmt.Errorf("plugin.json: events must be a path inside the package")
		}
	}
	id, ok := manifest["id"].(string)
	if !ok || !idPattern.MatchString(id) {
		return fmt.Errorf("plugin.json: invalid id %s", jsFieldText(manifest, "id"))
	}
	if id == "core" {
		return fmt.Errorf("plugin.json: plugin id core is reserved for the core root")
	}
	where := "plugin " + id
	// The spec surfaces of the plugin (docs/spec/plugin-ui.md#declaration), read before the compositions that name them.
	var uiSurfaces map[string]any
	if raw, ok := manifest["ui"]; ok {
		if err := checkUi(where, raw); err != nil {
			return err
		}
		uiSurfaces = raw.(map[string]any)["surfaces"].(map[string]any)
	}
	if !isText(manifest["name"]) {
		return fmt.Errorf("%s: name is required", where)
	}
	if description, ok := manifest["description"].(string); !ok || description == "" || utf8.RuneCountInString(description) > pluginDescriptionMax {
		return fmt.Errorf("%s: description must be 1 to %d characters", where, pluginDescriptionMax)
	}
	// maker is required: the registry index copies it (docs/spec/plugins.md#pluginjson).
	value, hasMaker := manifest["maker"]
	if !hasMaker {
		return fmt.Errorf("%s: maker is required", where)
	}
	if text, ok := value.(string); !ok || utf8.RuneCountInString(text) < 1 || utf8.RuneCountInString(text) > makerMax {
		return fmt.Errorf("%s: maker must be 1 to %d characters", where, makerMax)
	}
	_, hasSurface := manifest["surface"]
	_, hasContributes := manifest["contributes"]
	// A tab, a section, the service and a tab overlay are the views of a plugin (docs/spec/plugins.md#services).
	hasView := hasManifestView(manifest)
	if err := checkData(where, manifest); err != nil {
		return err
	}
	dependencies := map[string]any{}
	if raw, ok := manifest["dependencies"]; ok {
		if !hasView && !hasContributes {
			return fmt.Errorf("%s: dependencies require a surface, sections, a service, tab overlays or contributes", where)
		}
		deps, err := checkDependencies(where, raw)
		if err != nil {
			return err
		}
		dependencies = deps
	}
	sidecars := sortedKeys(dependencies)
	if _, has := manifest["categories"]; has && !hasSurface {
		return fmt.Errorf("%s: categories require a surface", where)
	}
	if _, has := manifest["requires"]; has && !hasView {
		return fmt.Errorf("%s: requires require a surface, sections, a service or tab overlays", where)
	}
	categories, _, err := ManifestCategories(manifest)
	if err != nil {
		return err
	}
	// A web plugin opens an address as a tab or a modal with the params {url} (docs/spec/plugins.md#plugin-categories).
	if slices.Contains(categories, "web") && !hasStringURL(manifest["surface"]) {
		return fmt.Errorf("%s: category web requires surface.params with a string url", where)
	}
	if raw, ok := manifest["grants"]; ok {
		if err := checkGrants(where, raw, dependencies, manifest["settings"]); err != nil {
			return err
		}
	}
	if raw, ok := manifest["dialogs"]; ok {
		if _, hasSections := manifest["sections"]; !hasSurface && !hasSections {
			return fmt.Errorf("%s: dialogs requires a surface or sections", where)
		}
		if err := checkDialogs(where, raw, sidecars); err != nil {
			return err
		}
	}
	if raw, ok := manifest["extends"]; ok {
		if !hasView {
			return fmt.Errorf("%s: extends requires a surface, sections, a service or tab overlays", where)
		}
		if err := checkExtends(where, raw); err != nil {
			return err
		}
	}
	if raw, ok := manifest["contributes"]; ok {
		if err := checkContributes(where, id, raw); err != nil {
			return err
		}
	}
	if raw, ok := manifest["background"]; ok {
		if !hasSurface {
			return fmt.Errorf("%s: background requires a surface", where)
		}
		if err := checkBackground(where, raw, sidecars, manifest["settings"]); err != nil {
			return err
		}
	}
	if raw, ok := manifest["sessions"]; ok {
		if raw != true {
			return fmt.Errorf("%s: sessions must be true", where)
		}
		if _, hasService := manifest["service"]; !hasSurface && !hasService {
			return fmt.Errorf("%s: sessions requires a surface or a service", where)
		}
		if len(sidecars) != 1 {
			return fmt.Errorf("%s: sessions requires one sidecar in dependencies", where)
		}
	}
	if raw, ok := manifest["programs"]; ok {
		if !hasView {
			return fmt.Errorf("%s: programs requires a surface, sections, a service or tab overlays", where)
		}
		if err := checkPrograms(where, raw); err != nil {
			return err
		}
	}
	if _, ok := manifest["accounts"]; ok {
		if err := checkAccounts(where, manifest); err != nil {
			return err
		}
	}
	if raw, ok := manifest["surface"]; ok {
		if err := checkSurface(where, manifest, raw, sidecars, uiSurfaces); err != nil {
			return err
		}
	}
	if raw, ok := manifest["sections"]; ok {
		if err := checkSections(where, id, sidecars, raw, uiSurfaces); err != nil {
			return err
		}
	}
	if raw, ok := manifest["service"]; ok {
		if err := checkService(where, raw); err != nil {
			return err
		}
	}
	if err := checkUiNames(where, manifest); err != nil {
		return err
	}
	if raw, ok := manifest["preview"]; ok {
		if !hasSurface {
			return fmt.Errorf("%s: preview requires a surface", where)
		}
		if err := checkPreview(where, raw); err != nil {
			return err
		}
	}
	if raw, ok := manifest["tabOverlays"]; ok {
		if err := checkTabOverlays(where, raw, sidecars, uiSurfaces); err != nil {
			return err
		}
	}
	if raw, ok := manifest["exposes"]; ok {
		if !hasView {
			return fmt.Errorf("%s: exposes require a surface, sections, a service or tab overlays", where)
		}
		// The member dom is removed: an exposed element is declared in exposes.element (docs/spec/exposure.md#declarations).
		if exposes, isObject := raw.(map[string]any); isObject {
			if _, has := exposes["dom"]; has {
				return fmt.Errorf("%s: exposes.dom is removed; an exposed element is declared in exposes.element", where)
			}
		}
		if err := checkExposes(id, raw); err != nil {
			return err
		}
	}
	if raw, ok := manifest["settings"]; ok {
		if err := checkSettings(where, raw, declaredCommands(manifest)); err != nil {
			return err
		}
	}
	if !hasView && !hasContributes {
		return fmt.Errorf("%s: a plugin requires a surface, sections, a service, tab overlays or contributes", where)
	}
	if raw, ok := manifest["sidebars"]; ok {
		if err := checkSidebarDefaults(where, manifest, raw); err != nil {
			return err
		}
	}
	return nil
}

// hasManifestView tells whether plugin.json declares a view of the plugin: a surface, sections, a service or tab overlays
// (docs/spec/plugins.md#services).
func hasManifestView(manifest map[string]any) bool {
	_, hasSurface := manifest["surface"]
	_, hasSections := manifest["sections"]
	_, hasService := manifest["service"]
	_, hasTabOverlays := manifest["tabOverlays"]
	return hasSurface || hasSections || hasService || hasTabOverlays
}

// checkData checks the data declarations (validateManifest): a surface, sections, a service or tab overlays is required, and each key
// holds a schema and a default that matches it, with a positive integer format.
func checkData(where string, manifest map[string]any) error {
	raw, ok := manifest["data"]
	if !ok {
		return nil
	}
	if !hasManifestView(manifest) {
		return fmt.Errorf("%s: data requires a surface, sections, a service or tab overlays", where)
	}
	data, ok := raw.(map[string]any)
	if !ok {
		return fmt.Errorf("%s: data must be an object", where)
	}
	for _, key := range sortedKeys(data) {
		if !idPattern.MatchString(key) {
			return fmt.Errorf("%s: invalid data key %s", where, key)
		}
		entry, ok := data[key].(map[string]any)
		if !ok {
			return fmt.Errorf("%s: data %s requires schema and default", where, key)
		}
		schema, isSchema := entry["schema"].(map[string]any)
		_, hasDefault := entry["default"]
		if !isSchema || !hasDefault {
			return fmt.Errorf("%s: data %s requires schema and default", where, key)
		}
		if err := only(where+" data "+key, entry, "schema", "default", "format", "scope"); err != nil {
			return err
		}
		// A key of the plugin scope belongs to the plugin instead of a project (docs/spec/plugins.md#plugin-data).
		if scope, has := entry["scope"]; has && scope != "project" && scope != "plugin" {
			return fmt.Errorf("%s: data %s scope must be project or plugin", where, key)
		}
		if err := checkSchema(where+" data "+key+" schema", entry["schema"]); err != nil {
			return err
		}
		if !MatchesSchema(schema, entry["default"]) {
			return fmt.Errorf("%s: data %s default does not match its schema", where, key)
		}
		if format, has := entry["format"]; has {
			if f, isInteger := integerValue(format); !isInteger || f < 1 {
				return fmt.Errorf("%s: data %s format must be a positive integer", where, key)
			}
		}
	}
	return nil
}

// ManifestCategories checks the categories and requires members of plugin.json and returns the categories that the plugin
// serves and the categories that it requires. A member that is absent is an empty list. The errors name the plugin, as the
// reader's texts do (docs/spec/plugins.md#plugin-categories).
func ManifestCategories(manifest map[string]any) (categories, requires []string, err error) {
	where := "plugin " + jsFieldText(manifest, "id")
	if raw, ok := manifest["categories"]; ok {
		if categories, err = checkCategoryList(where, "categories", raw, nil); err != nil {
			return nil, nil, err
		}
	}
	if raw, ok := manifest["requires"]; ok {
		if requires, err = checkCategoryList(where, "requires", raw, categories); err != nil {
			return nil, nil, err
		}
	}
	return categories, requires, nil
}

// checkCategoryList checks one member that lists plugin categories. member is categories or requires, and served is the
// list of categories that the plugin serves, which a requires member must not name.
func checkCategoryList(where, member string, raw any, served []string) ([]string, error) {
	list, ok := raw.([]any)
	if !ok {
		return nil, fmt.Errorf("%s: %s must be a list of plugin categories", where, member)
	}
	names := []string{}
	for _, item := range list {
		name := jsValueText(item)
		if !isPluginCategory(item) {
			return nil, fmt.Errorf("%s: %s category %s is not a plugin category of core", where, member, name)
		}
		if slices.Contains(names, name) {
			return nil, fmt.Errorf("%s: %s category %s repeats", where, member, name)
		}
		if member == "requires" && !slices.Contains(pluginCategoryFunctions, name) {
			return nil, fmt.Errorf("%s: %s category %s is catalog-only: no plugin provides it", where, member, name)
		}
		if slices.Contains(served, name) {
			return nil, fmt.Errorf("%s: %s category %s is in categories", where, member, name)
		}
		names = append(names, name)
	}
	return names, nil
}

// isPluginCategory reports whether the value is a text that names a plugin category of core.
func isPluginCategory(value any) bool {
	name, ok := value.(string)
	return ok && slices.Contains(pluginCategories, name)
}

// The most overlays that tabOverlays lists, the most characters of the label of one, and the most characters of a program name of
// its apps (docs/spec/plugins.md#tab-overlays).
const (
	tabOverlaysMax     = 8
	tabOverlayLabelMax = 16
	tabOverlayAppMax   = 64
)

// checkTabOverlays checks tabOverlays (checkTabOverlays of the reader): 1 to 8 overlays {id, label, on: {category, apps?}, state?,
// composition}, each id of the form of an id and listed once, a label of 1 to 16 characters, a category that a plugin provides, apps as
// different program names of 1 to 64 characters, a state {format, maxBytes} of positive integers (docs/spec/plugins.md#overlay-state),
// and a view composition of the form of surface.composition (docs/spec/plugins.md#tab-overlays).
func checkTabOverlays(where string, raw any, sidecars []string, uiSurfaces map[string]any) error {
	overlays, ok := raw.([]any)
	if !ok || len(overlays) == 0 || len(overlays) > tabOverlaysMax {
		return fmt.Errorf("%s: tabOverlays must be a list of 1 to %d overlays", where, tabOverlaysMax)
	}
	seen := map[string]bool{}
	for _, rawOverlay := range overlays {
		overlay, ok := rawOverlay.(map[string]any)
		if !ok {
			return fmt.Errorf("%s: a tab overlay must be an object", where)
		}
		if err := only(where+" tab overlay", overlay, "id", "label", "on", "state", "composition"); err != nil {
			return err
		}
		id, isText := overlay["id"].(string)
		if !isText || !idPattern.MatchString(id) {
			return fmt.Errorf("%s: tab overlay id %s must have the form [a-z][a-z0-9-]*", where, jsFieldText(overlay, "id"))
		}
		at := where + ": tab overlay " + id
		if seen[id] {
			return fmt.Errorf("%s is repeated", at)
		}
		seen[id] = true
		label, isText := overlay["label"].(string)
		if count := utf8.RuneCountInString(label); !isText || count < 1 || count > tabOverlayLabelMax {
			return fmt.Errorf("%s label must be 1 to %d characters", at, tabOverlayLabelMax)
		}
		on, ok := overlay["on"].(map[string]any)
		if !ok {
			return fmt.Errorf("%s on must be an object", at)
		}
		if err := only(where+" tab overlay "+id+" on", on, "category", "apps"); err != nil {
			return err
		}
		category, isText := on["category"].(string)
		if !isText || !slices.Contains(pluginCategories, category) || !slices.Contains(pluginCategoryFunctions, category) {
			return fmt.Errorf("%s category %s must be a plugin category that a plugin provides", at, jsFieldText(on, "category"))
		}
		if rawApps, has := on["apps"]; has {
			apps, ok := rawApps.([]any)
			valid := ok && len(apps) > 0
			for _, app := range apps {
				name, isText := app.(string)
				count := utf8.RuneCountInString(name)
				valid = valid && isText && count >= 1 && count <= tabOverlayAppMax
			}
			if !valid {
				return fmt.Errorf("%s apps must be a list of program names of 1 to %d characters", at, tabOverlayAppMax)
			}
			listed := map[string]bool{}
			for _, app := range apps {
				name := app.(string)
				if listed[name] {
					return fmt.Errorf("%s app %s is repeated", at, name)
				}
				listed[name] = true
			}
		}
		// default: state is optional; an overlay without it keeps no overlay state (docs/spec/plugins.md#overlay-state).
		if state, has := overlay["state"]; has {
			if err := checkStateDeclaration(where, "tab overlay "+id, "state", state); err != nil {
				return err
			}
		}
		composition, has := overlay["composition"]
		if !has {
			return fmt.Errorf("%s requires a composition", at)
		}
		if err := checkComposition(where+" tab overlay "+id, composition, sidecars, uiSurfaces); err != nil {
			return err
		}
	}
	return nil
}

// checkGrants checks the folder grants of plugin.json: each names a dependency sidecar and a global folder setting of the plugin,
// once per pair (docs/spec/sidecars.md#folder-grant). It runs after checkSettings, so the settings have their shape.
func checkGrants(where string, raw any, dependencies map[string]any, settings any) error {
	grants, ok := raw.([]any)
	if !ok {
		return fmt.Errorf("%s: grants must be an array", where)
	}
	items := settingItemsByKey(settings)
	seen := map[string]bool{}
	for _, rawGrant := range grants {
		grant, ok := rawGrant.(map[string]any)
		if !ok {
			return fmt.Errorf("%s: grant must be an object", where)
		}
		if err := only(where+" grant", grant, "sidecar", "setting"); err != nil {
			return err
		}
		sidecar, isText := grant["sidecar"].(string)
		if _, declared := dependencies[sidecar]; !isText || !declared {
			return fmt.Errorf("%s: grant sidecar %s is not a dependency", where, jsFieldText(grant, "sidecar"))
		}
		setting, isText := grant["setting"].(string)
		item := items[setting]
		if !isText || item == nil || item["component"] != "Folder" || item["scope"] != "global" {
			return fmt.Errorf("%s: grant setting %s is not a global folder setting", where, jsFieldText(grant, "setting"))
		}
		pair := sidecar + "\n" + setting
		if seen[pair] {
			return fmt.Errorf("%s: grant %s %s is repeated", where, sidecar, setting)
		}
		seen[pair] = true
	}
	return nil
}

// settingItemsByKey maps each keyed item of a settings declaration to its first item with that key. A value that is not a page,
// section or item holds no item, since checkSettings has checked the form.
func settingItemsByKey(settings any) map[string]map[string]any {
	items := map[string]map[string]any{}
	pages, ok := settings.([]any)
	if !ok {
		return items
	}
	for _, rawPage := range pages {
		page, ok := rawPage.(map[string]any)
		if !ok {
			continue
		}
		sections, ok := page["sections"].([]any)
		if !ok {
			continue
		}
		for _, rawSection := range sections {
			section, ok := rawSection.(map[string]any)
			if !ok {
				continue
			}
			list, ok := section["items"].([]any)
			if !ok {
				continue
			}
			for _, rawItem := range list {
				item, ok := rawItem.(map[string]any)
				if !ok {
					continue
				}
				key, isText := item["key"].(string)
				if _, seen := items[key]; isText && !seen {
					items[key] = item
				}
			}
		}
	}
	return items
}

// checkDependencies checks the dependencies of plugin.json and returns them as a map.
func checkDependencies(where string, raw any) (map[string]any, error) {
	deps, ok := raw.(map[string]any)
	if !ok {
		return nil, fmt.Errorf("%s: dependencies must map sidecars and plugins to version ranges", where)
	}
	for _, name := range sortedKeys(deps) {
		if !packagePattern.MatchString(name) {
			return nil, fmt.Errorf("%s: dependencies: %s is not a sidecar or plugin name", where, name)
		}
		if !isRange(deps[name]) {
			return nil, fmt.Errorf("%s: dependencies %s: invalid range %s", where, name, jsValueText(deps[name]))
		}
	}
	return deps, nil
}

// checkExtends checks the extension point declarations of a provider (checkExtends of the reader).
func checkExtends(where string, raw any) error {
	points, ok := raw.(map[string]any)
	if !ok {
		return fmt.Errorf("%s: extends must be an object", where)
	}
	for _, name := range sortedKeys(points) {
		if !idPattern.MatchString(name) {
			return fmt.Errorf("%s: invalid extension point %s", where, name)
		}
		at := where + " extension point " + name
		point, ok := points[name].(map[string]any)
		if !ok {
			return fmt.Errorf("%s: must be an object", at)
		}
		if err := only(at, point, "version", "schema", "modules"); err != nil {
			return err
		}
		if version, ok := point["version"].(string); !ok || !versionPattern.MatchString(version) {
			return fmt.Errorf("%s version must be x.y.z", at)
		}
		if err := checkSchema(at+" schema", point["schema"]); err != nil {
			return err
		}
		if raw, ok := point["modules"]; ok {
			modules, ok := raw.(map[string]any)
			if !ok {
				return fmt.Errorf("%s: modules must be an object", at)
			}
			for _, specifier := range sortedKeys(modules) {
				if !barePattern.MatchString(specifier) {
					return fmt.Errorf("%s module %s is not a bare specifier", at, specifier)
				}
				if !isModulePath(modules[specifier]) {
					return fmt.Errorf("%s module %s must be a JavaScript path inside the package", at, specifier)
				}
			}
		}
	}
	return nil
}

// checkContributes checks the contributions of a contributor (checkContributes of the reader).
func checkContributes(where, id string, raw any) error {
	contributes, ok := raw.(map[string]any)
	if !ok {
		return fmt.Errorf("%s: contributes must be an object", where)
	}
	for _, name := range sortedKeys(contributes) {
		dot := strings.Index(name, ".")
		if dot < 0 || !idPattern.MatchString(name[:dot]) || !idPattern.MatchString(name[dot+1:]) {
			return fmt.Errorf("%s: contributes %s must be <plugin id>.<point>", where, name)
		}
		if name[:dot] == id {
			return fmt.Errorf("%s: contributes to its own extension point %s", where, name)
		}
		items, ok := contributes[name].([]any)
		if !ok || len(items) == 0 {
			return fmt.Errorf("%s: contributes %s must be a non-empty array", where, name)
		}
		for index, item := range items {
			at := fmt.Sprintf("%s: contributes %s item %d", where, name, index+1)
			entry, ok := item.(map[string]any)
			if !ok {
				return fmt.Errorf("%s must be an object", at)
			}
			if !isRange(entry["range"]) {
				return fmt.Errorf("%s range %s is invalid", at, jsFieldText(entry, "range"))
			}
			if !isModulePath(entry["module"]) {
				return fmt.Errorf("%s module must be a JavaScript path inside the package", at)
			}
		}
	}
	return nil
}

var programNamePattern = regexp.MustCompile(`^[a-z][a-z0-9-]*$`)

// ProgramNameValid reports whether name is a program name of the form [a-z][a-z0-9-]*, the name of a declared program.
func ProgramNameValid(name string) bool {
	return programNamePattern.MatchString(name)
}

// Limits of the programs declaration (docs/spec/plugins.md#pluginjson). Byte limits count UTF-8 bytes, as the reader does.
const (
	ProgramTextMaxBytes    = 255
	ProgramSlotsMax        = 16
	ProgramPatternMaxBytes = 512
)

// ProgramPluginPrefix starts the program of a file of the plugin itself, resolved in its installed version folder.
const ProgramPluginPrefix = "plugin:"

// ProgramPluginPathValid reports whether path, the text after ProgramPluginPrefix, is a relative path of `/` separated segments
// that are none empty, `.` or `..`, and has no backslash (docs/spec/native-surfaces.md#program-runs). The hosts check the same rule.
func ProgramPluginPathValid(path string) bool {
	if path == "" || strings.Contains(path, `\`) {
		return false
	}
	for _, segment := range strings.Split(path, "/") {
		if segment == "" || segment == "." || segment == ".." {
			return false
		}
	}
	return true
}

// ProgramPatternSource is the expression that a program pattern compiles to: it must match the whole argument
// (docs/spec/native-surfaces.md#program-runs). The host matcher compiles this same source.
func ProgramPatternSource(pattern string) string {
	return "^(?:" + pattern + ")$"
}

// checkPrograms checks the programs declaration: the programs that a page runs through a view call.

// accountLabelMax is the most characters of the label of an account kind (docs/spec/plugins.md#accounts).
const accountLabelMax = 40

// checkAccounts checks the accounts declaration (docs/spec/plugins.md#accounts): the kinds of the accounts and the programs that
// the workbench runs for them.
var accountBasePattern = regexp.MustCompile(`^https?://[^/]+(/[^[:space:]]*)?$`)

func hasWhitespace(text string) bool {
	for _, r := range text {
		if unicode.IsSpace(r) {
			return true
		}
	}
	return false
}

func checkProviderModels(at, interfaceKind string, raw any) error {
	models, ok := raw.([]any)
	if !ok {
		return fmt.Errorf("%s models must be a list of {alias, model}", at)
	}
	seen := map[string]bool{}
	for i, rawModel := range models {
		row, ok := rawModel.(map[string]any)
		if !ok || len(row) != 2 || !hasKeys(row, "alias", "model") {
			return fmt.Errorf("%s models must be a list of {alias, model}", at)
		}
		alias, isAlias := row["alias"].(string)
		model, isModel := row["model"].(string)
		reason := ""
		switch {
		case !isAlias || alias == "":
			reason = "별칭을 입력한다."
		case seen[alias]:
			reason = "이미 있는 별칭이다."
		case interfaceKind == "claude" && !slices.Contains([]string{"opus", "sonnet", "haiku", "fast"}, alias):
			reason = "opus, sonnet, haiku, fast 중 하나다."
		case hasWhitespace(alias):
			reason = "별칭에 공백을 쓸 수 없다."
		case !isModel || model == "" || hasWhitespace(model):
			reason = "모델을 입력한다."
		}
		if reason != "" {
			return fmt.Errorf("%s models row %d: %s", at, i+1, reason)
		}
		seen[alias] = true
	}
	return nil
}

func hasKeys(object map[string]any, keys ...string) bool {
	if len(object) != len(keys) {
		return false
	}
	for _, key := range keys {
		if _, ok := object[key]; !ok {
			return false
		}
	}
	return true
}

func checkAccountProviders(at string, raw any, kinds map[string]bool) error {
	providers, ok := raw.([]any)
	if !ok {
		return fmt.Errorf("%s providers must be a list of {id, label, interface, base, models?}", at)
	}
	seen := map[string]bool{}
	for _, rawProvider := range providers {
		provider, ok := rawProvider.(map[string]any)
		if !ok || (len(provider) != 4 && len(provider) != 5) ||
			!hasKeysOptional(provider, []string{"id", "label", "interface", "base"}, "models") {
			return fmt.Errorf("%s providers must be a list of {id, label, interface, base, models?}", at)
		}
		id := jsFieldText(provider, "id")
		if value, ok := provider["id"].(string); !ok || !idPattern.MatchString(value) {
			return fmt.Errorf("%s provider %s is not of the form [a-z][a-z0-9-]*", at, id)
		}
		if seen[id] || kinds[id] {
			return fmt.Errorf("%s provider %s repeats or names a kind", at, id)
		}
		seen[id] = true
		label, isLabel := provider["label"].(string)
		if !isLabel || utf8.RuneCountInString(label) < 1 || utf8.RuneCountInString(label) > accountLabelMax {
			return fmt.Errorf("%s provider %s label must be the label of a kind", at, id)
		}
		interfaceKind, isInterface := provider["interface"].(string)
		if !isInterface || !kinds[interfaceKind] {
			return fmt.Errorf("%s provider %s interface %s is not a declared kind", at, id, jsFieldText(provider, "interface"))
		}
		base, isBase := provider["base"].(string)
		if !isBase || !accountBasePattern.MatchString(base) || hasWhitespace(base) || strings.HasSuffix(base, "/") {
			return fmt.Errorf("%s provider %s base must be an http or https address without a trailing slash", at, id)
		}
		if models, has := provider["models"]; has {
			if err := checkProviderModels(at+" provider "+id, interfaceKind, models); err != nil {
				return err
			}
		}
	}
	return nil
}

func hasKeysOptional(object map[string]any, required []string, optional string) bool {
	for _, key := range required {
		if _, ok := object[key]; !ok {
			return false
		}
	}
	for key := range object {
		if !slices.Contains(required, key) && key != optional {
			return false
		}
	}
	return true
}

// checkAccounts checks the accounts declaration (docs/spec/plugins.md#accounts): the kinds of the accounts and the programs that
// the workbench runs for them.
func checkAccounts(where string, manifest map[string]any) error {
	at := where + ": accounts"
	accounts, ok := manifest["accounts"].(map[string]any)
	_, hasKinds := accounts["kinds"]
	_, hasPrograms := accounts["programs"]
	if !ok || !hasKinds || !hasPrograms || len(accounts) < 2 || len(accounts) > 3 ||
		(len(accounts) == 3 && !hasKeysOptional(accounts, []string{"kinds", "programs"}, "providers")) {
		return fmt.Errorf("%s must be {kinds, programs}", at)
	}
	kinds, ok := accounts["kinds"].([]any)
	if !ok || len(kinds) == 0 {
		return fmt.Errorf("%s kinds must be a non-empty list of {value, label}", at)
	}
	for _, raw := range kinds {
		kind, ok := raw.(map[string]any)
		_, hasValue := kind["value"]
		_, hasLabel := kind["label"]
		if !ok || len(kind) != 2 || !hasValue || !hasLabel {
			return fmt.Errorf("%s kinds must be a non-empty list of {value, label}", at)
		}
	}
	seen := map[string]bool{}
	for _, raw := range kinds {
		kind := raw.(map[string]any)
		value, ok := kind["value"].(string)
		if !ok || !idPattern.MatchString(value) {
			return fmt.Errorf("%s kind %s is not of the form [a-z][a-z0-9-]*", at, jsFieldText(kind, "value"))
		}
		if seen[value] {
			return fmt.Errorf("%s kind %s repeats", at, value)
		}
		seen[value] = true
		label, ok := kind["label"].(string)
		if count := len([]rune(label)); !ok || count < 1 || count > accountLabelMax {
			return fmt.Errorf("%s kind %s label must be 1 to %d characters", at, value, accountLabelMax)
		}
	}
	if providers, has := accounts["providers"]; has {
		if err := checkAccountProviders(at, providers, seen); err != nil {
			return err
		}
	}
	roles := []string{"status", "login", "logout"}
	programs, ok := accounts["programs"].(map[string]any)
	if ok && len(programs) == len(roles) {
		for _, role := range roles {
			if _, text := programs[role].(string); !text {
				ok = false
			}
		}
	}
	if !ok || len(programs) != len(roles) {
		return fmt.Errorf("%s programs must be {status, login, logout}", at)
	}
	declared, ok := manifest["programs"].(map[string]any)
	if !ok {
		return fmt.Errorf("%s: accounts need a programs declaration", where)
	}
	for _, role := range roles {
		name := programs[role].(string)
		entry, ok := declared[name].(map[string]any)
		if !ok {
			return fmt.Errorf("%s program %s is not declared", at, name)
		}
		// The workbench passes the kind and the home folder of the account as the two arguments
		// (docs/spec/native-surfaces.md#account-runs).
		args, ok := entry["args"].([]any)
		if ok && len(args) == 2 {
			for _, slot := range args {
				if _, object := slot.(map[string]any); !object {
					ok = false
				}
			}
		}
		if !ok || len(args) != 2 {
			return fmt.Errorf("%s program %s must take two pattern arguments", at, name)
		}
	}
	// checkData refuses a data member that is present and not an object before this check, so the check here refuses it
	// the same way; an absent data member has no accounts key and takes the refusal below.
	var dataObject map[string]any
	if raw, present := manifest["data"]; present {
		object, ok := raw.(map[string]any)
		if !ok {
			return fmt.Errorf("%s: data must be an object", where)
		}
		dataObject = object
	}
	key, ok := dataObject["accounts"].(map[string]any)
	defaults, list := key["default"].([]any)
	if !ok || key["scope"] != "plugin" || !list || len(defaults) != 0 {
		return fmt.Errorf("%s requires the data key accounts with the scope plugin and the default []", at)
	}
	return nil
}

func checkPrograms(where string, raw any) error {
	programs, ok := raw.(map[string]any)
	if !ok {
		return fmt.Errorf("%s: programs must be an object", where)
	}
	names := make([]string, 0, len(programs))
	for name := range programs {
		names = append(names, name)
	}
	slices.Sort(names)
	for _, name := range names {
		if !programNamePattern.MatchString(name) {
			return fmt.Errorf("%s: programs.%s name must match [a-z][a-z0-9-]*", where, name)
		}
		at := where + ": programs." + name
		entry, ok := programs[name].(map[string]any)
		if !ok {
			return fmt.Errorf("%s must be an object", at)
		}
		members := make([]string, 0, len(entry))
		for member := range entry {
			members = append(members, member)
		}
		slices.Sort(members)
		for _, member := range members {
			if member != "program" && member != "args" {
				return fmt.Errorf("%s member %s is unknown", at, member)
			}
		}
		// silent: an absent or non-string program reads as empty, and the check below refuses an empty program.
		program, _ := entry["program"].(string)
		if program == "" || len(program) > ProgramTextMaxBytes || hasControlCharacter(program) {
			return fmt.Errorf("%s program must be a non-empty text of at most %d bytes without a control character", at, ProgramTextMaxBytes)
		}
		if strings.HasPrefix(program, ProgramPluginPrefix) && !ProgramPluginPathValid(strings.TrimPrefix(program, ProgramPluginPrefix)) {
			return fmt.Errorf("%s program plugin path must be a relative path of / separated segments that are not empty, . or .., without a backslash", at)
		}
		raw, present := entry["args"]
		if !present {
			continue
		}
		slots, ok := raw.([]any)
		if !ok || len(slots) > ProgramSlotsMax {
			return fmt.Errorf("%s args must be an array of at most %d slots", at, ProgramSlotsMax)
		}
		for index, slot := range slots {
			number := index + 1
			if _, ok := slot.(string); ok {
				continue
			}
			object, ok := slot.(map[string]any)
			if !ok || len(object) != 1 {
				return fmt.Errorf("%s args slot %d must be a text or an object with the member pattern only", at, number)
			}
			pattern, present := object["pattern"]
			if !present {
				return fmt.Errorf("%s args slot %d must be a text or an object with the member pattern only", at, number)
			}
			text, ok := pattern.(string)
			if !ok || len(text) > ProgramPatternMaxBytes {
				return fmt.Errorf("%s args slot %d pattern must be a text of at most %d bytes", at, number, ProgramPatternMaxBytes)
			}
			if _, err := regexp.Compile(ProgramPatternSource(text)); err != nil {
				return fmt.Errorf("%s pattern does not compile: %v", at, err)
			}
		}
	}
	return nil
}

// declaredSettingKeys returns the declared keys of the settings declaration of a plugin: the key of each item of each section of
// each page (docs/spec/settings.md#declarations). An item with a source declares no key. A declaration that is not an array of
// pages of sections of items is refused, because a background cannot name its keys.
func declaredSettingKeys(where string, settings any) (map[string]bool, error) {
	keys := map[string]bool{}
	if settings == nil {
		return keys, nil // default: a plugin without a settings declaration declares no key.
	}
	malformed := fmt.Errorf("%s background: settings must be an array of pages", where)
	pages, ok := settings.([]any)
	if !ok {
		return nil, malformed
	}
	for _, rawPage := range pages {
		page, ok := rawPage.(map[string]any)
		if !ok {
			return nil, malformed
		}
		sections, ok := page["sections"].([]any)
		if !ok {
			return nil, malformed
		}
		for _, rawSection := range sections {
			section, ok := rawSection.(map[string]any)
			if !ok {
				return nil, malformed
			}
			items, ok := section["items"].([]any)
			if !ok {
				return nil, malformed
			}
			for _, rawItem := range items {
				item, ok := rawItem.(map[string]any)
				if !ok {
					return nil, malformed
				}
				if key, isText := item["key"].(string); isText {
					keys[key] = true
				}
			}
		}
	}
	return keys, nil
}

// checkBackground checks the background declaration (checkBackground of the reader). sidecars are the dependency names.
func checkBackground(where string, raw any, sidecars []string, settings any) error {
	background, ok := raw.(map[string]any)
	if !ok {
		return fmt.Errorf("%s: background must be an object", where)
	}
	if err := only(where+" background", background, "sidecar", "operation", "settings", "directory", "params"); err != nil {
		return err
	}
	if raw, ok := background["settings"]; ok {
		fields, ok := raw.(map[string]any)
		if !ok {
			return fmt.Errorf("%s background: settings must map request fields to setting names", where)
		}
		var declared map[string]bool
		for _, field := range sortedKeys(fields) {
			if field == "operation" {
				return fmt.Errorf("%s background: a setting cannot replace operation", where)
			}
			if declared == nil {
				keys, err := declaredSettingKeys(where, settings)
				if err != nil {
					return err
				}
				declared = keys
			}
			setting, isText := fields[field].(string)
			if !isText || !declared[setting] {
				return fmt.Errorf("%s background: setting %s is not declared by the plugin", where, jsValueText(fields[field]))
			}
		}
	}
	// directory names the request field that receives the start directory of the tab, and params maps request fields to tab
	// parameters (docs/spec/plugins.md#background-sessions). Neither names a field of settings.
	// default: settings that are not an object were refused above, so an absent settings has no field.
	settingFields, _ := background["settings"].(map[string]any)
	if raw, ok := background["directory"]; ok {
		directory, isText := raw.(string)
		if !isText || directory == "" {
			return fmt.Errorf("%s background: directory must be a request field name", where)
		}
		if directory == "operation" {
			return fmt.Errorf("%s background: directory cannot replace operation", where)
		}
		if _, has := settingFields[directory]; has {
			return fmt.Errorf("%s background: field %s of settings is named again by directory", where, directory)
		}
	}
	if raw, ok := background["params"]; ok {
		params, isObject := raw.(map[string]any)
		if !isObject {
			return fmt.Errorf("%s background: params must map request fields to tab parameter names", where)
		}
		for _, field := range sortedKeys(params) {
			if field == "operation" {
				return fmt.Errorf("%s background: a tab parameter cannot replace operation", where)
			}
			if param, isText := params[field].(string); !isText || param == "" {
				return fmt.Errorf("%s background: the tab parameter of field %s must be a non-empty name", where, field)
			}
			if _, has := settingFields[field]; has {
				return fmt.Errorf("%s background: field %s of settings is named again by params", where, field)
			}
		}
	}
	sidecar, ok := background["sidecar"].(string)
	if !ok || !slices.Contains(sidecars, sidecar) {
		return fmt.Errorf("%s background: sidecar must be declared by the plugin", where)
	}
	if operation, ok := background["operation"].(string); !ok || operation == "" {
		return fmt.Errorf("%s background: operation must be a non-empty string", where)
	}
	return nil
}

// declaredCommands returns the names of the commands of exposes (`exposes.commands` when it is a list, else none).
func declaredCommands(manifest map[string]any) []string {
	// default: exposes that is not an object declares no command; the menu, save and drop checks then refuse the name.
	exposes, _ := manifest["exposes"].(map[string]any)
	// default: commands that are not a list declare no command; the menu, save and drop checks then refuse the name.
	commands, _ := exposes["commands"].([]any)
	var names []string
	for _, item := range commands {
		if command, ok := item.(map[string]any); ok {
			if name, ok := command["name"].(string); ok {
				names = append(names, name)
			}
		}
	}
	return names
}

// programStates are the program states of a tab, from the first to the last (docs/spec/program-state.md#value).
var programStates = []string{"idle", "working", "blocked"}

// statusSchema returns the schema of the status name of exposes and whether exposes declares that status. A schema that
// is not an object gives nil, which the program check then refuses.
func statusSchema(manifest map[string]any, name string) (map[string]any, bool) {
	exposes, _ := manifest["exposes"].(map[string]any) // default: exposes that is absent or not an object declares no status.
	statuses, _ := exposes["status"].([]any)           // default: a status list that is absent or not a list declares no status.
	for _, item := range statuses {
		if entry, ok := item.(map[string]any); ok && entry["name"] == name {
			schema, _ := entry["schema"].(map[string]any) // default: a schema that is not an object is nil, which checkProgram refuses.
			return schema, true
		}
	}
	return nil, false
}

// checkProgram checks surface.program: the name of a status of exposes whose schema is of type object and null, requires
// state, gives state the three program states, and declares pid as an integer or null (docs/spec/program-state.md#declaration).
func checkProgram(where string, raw any, manifest map[string]any) error {
	name, isText := raw.(string)
	if !isText || name == "" {
		return fmt.Errorf("%s: surface program must be a status name", where)
	}
	schema, declared := statusSchema(manifest, name)
	if !declared {
		return fmt.Errorf("%s: surface program %s must name a status declared in exposes", where, name)
	}
	// default: each member that is absent or of another type is empty, so the shape check below refuses the schema.
	types, _ := schema["type"].([]any)
	required, _ := schema["required"].([]any)              // default: absent or of another type is empty, which the shape check refuses.
	properties, _ := schema["properties"].(map[string]any) // default: absent or of another type is empty, which the shape check refuses.
	state, _ := properties["state"].(map[string]any)       // default: absent or of another type is empty, which the shape check refuses.
	states, _ := state["enum"].([]any)                     // default: absent or of another type is empty, which the shape check refuses.
	pid, _ := properties["pid"].(map[string]any)           // default: absent or of another type is empty, which the shape check refuses.
	pidTypes, _ := pid["type"].([]any)                     // default: absent or of another type is empty, which the shape check refuses.
	app, _ := properties["app"].(map[string]any)           // default: absent or of another type is empty, which the shape check refuses.
	appTypes, _ := app["type"].([]any)                     // default: absent or of another type is empty, which the shape check refuses.
	valid := len(types) == 2 && slices.Contains(types, any("object")) && slices.Contains(types, any("null")) &&
		slices.Contains(required, any("state")) && len(states) == len(programStates) &&
		len(pidTypes) == 2 && slices.Contains(pidTypes, any("integer")) && slices.Contains(pidTypes, any("null")) &&
		len(appTypes) == 2 && slices.Contains(appTypes, any("string")) && slices.Contains(appTypes, any("null"))
	for _, want := range programStates {
		valid = valid && slices.Contains(states, any(want))
	}
	if !valid {
		return fmt.Errorf("%s: surface program %s must have a schema of type object and null whose state is one of %s, whose pid is an integer or null and whose app is a string or null",
			where, name, strings.Join(programStates, ", "))
	}
	return nil
}

// checkPresentations checks surface.presentations: a list of different presentations among tab, modal and layer that holds
// tab, because a surface is a tab surface first (docs/spec/plugins.md#presentations).
func checkPresentations(where string, raw any) error {
	list, ok := raw.([]any)
	if !ok {
		return fmt.Errorf("%s: surface.presentations must be a list of presentations", where)
	}
	seen := []string{}
	for _, item := range list {
		name, isText := item.(string)
		if !isText || !slices.Contains([]string{"tab", "modal", "layer"}, name) {
			return fmt.Errorf("%s: surface.presentations %s is not tab, modal or layer", where, jsValueText(item))
		}
		if slices.Contains(seen, name) {
			return fmt.Errorf("%s: surface.presentations %s is repeated", where, name)
		}
		seen = append(seen, name)
	}
	if !slices.Contains(seen, "tab") {
		return fmt.Errorf("%s: surface.presentations must hold tab", where)
	}
	return nil
}

// hasStringURL reports whether the surface declares surface.params with a string property url.
func hasStringURL(raw any) bool {
	// default: a member of another type is absent, and a lookup in a nil map gives nil, so the answer is false.
	surface, _ := raw.(map[string]any)
	params, _ := surface["params"].(map[string]any)        // default: as above, a member of another type is absent.
	properties, _ := params["properties"].(map[string]any) // default: as above, a member of another type is absent.
	url, _ := properties["url"].(map[string]any)           // default: as above, a member of another type is absent.
	return url["type"] == "string"
}

// checkSurface checks the surface declaration (validateManifest of the reader).
func checkSurface(where string, manifest map[string]any, raw any, sidecars []string, uiSurfaces map[string]any) error {
	surface, ok := raw.(map[string]any)
	if !ok {
		return fmt.Errorf("%s: surface must be an object", where)
	}
	if err := only(where+" surface", surface, "module", "composition", "drop", "program", "params", "opens", "save", "menu", "unload", "presentations"); err != nil {
		return err
	}
	if raw, ok := surface["presentations"]; ok {
		if err := checkPresentations(where, raw); err != nil {
			return err
		}
	}
	commands := declaredCommands(manifest)
	if raw, ok := surface["menu"]; ok {
		if err := checkMenu(where, raw, commands); err != nil {
			return err
		}
	}
	if raw, ok := surface["save"]; ok {
		if name, isText := raw.(string); !isText || !slices.Contains(commands, name) {
			return fmt.Errorf("%s: surface save must name a command declared in exposes", where)
		}
	}
	if raw, ok := surface["params"]; ok {
		schema, isSchema := raw.(map[string]any)
		if !isSchema || schema["type"] != "object" {
			return fmt.Errorf("%s: surface params must be a schema of type object", where)
		}
		if err := checkSchema(where+" surface params", raw); err != nil {
			return err
		}
	}
	if raw, ok := surface["opens"]; ok {
		if err := checkOpens(where, raw, surface["params"]); err != nil {
			return err
		}
	}
	if raw, ok := surface["drop"]; ok {
		if name, isText := raw.(string); !isText || !slices.Contains(commands, name) {
			return fmt.Errorf("%s: surface drop must name a command declared in exposes", where)
		}
	}
	if raw, ok := surface["program"]; ok {
		if err := checkProgram(where, raw, manifest); err != nil {
			return err
		}
	}
	if _, ok := surface["module"]; ok {
		return fmt.Errorf("%s: surface module is removed; a surface is a view (docs/spec/plugins.md#view-surfaces)", where)
	}
	composition, ok := surface["composition"]
	if !ok {
		return fmt.Errorf("%s: surface requires a composition", where)
	}
	if err := checkComposition(where+" surface", composition, sidecars, uiSurfaces); err != nil {
		return err
	}
	if raw, ok := surface["unload"]; ok {
		if _, hasBackground := manifest["background"]; hasBackground {
			return fmt.Errorf("%s: surface unload is forbidden beside background", where)
		}
		if err := checkUnload(where, "surface", raw); err != nil {
			return err
		}
	}
	if !isText(manifest["mark"]) {
		return fmt.Errorf("%s: mark is required with a surface", where)
	}
	if !isText(manifest["icon"]) {
		return fmt.Errorf("%s: icon is required with a surface", where)
	}
	return nil
}

// checkUnload checks an unload declaration of a surface or a section (docs/spec/plugins.md#memory-saver).
func checkUnload(where, label string, raw any) error {
	return checkStateDeclaration(where, label, "unload", raw)
}

// checkStateDeclaration checks a stored state declaration {format, maxBytes} with positive integers: the unload of a surface or a
// section (docs/spec/plugins.md#memory-saver) and the state of a tab overlay (docs/spec/plugins.md#overlay-state). label names the
// owner and member the declaring member in the messages.
func checkStateDeclaration(where, label, member string, raw any) error {
	declaration, ok := raw.(map[string]any)
	format, isFormat := integerValue(declaration["format"])
	maxBytes, isMax := integerValue(declaration["maxBytes"])
	if !ok || !isFormat || format < 1 || !isMax || maxBytes < 1 {
		return fmt.Errorf("%s: %s %s must be {format, maxBytes} with positive integers", where, label, member)
	}
	return only(where+" "+label+" "+member, declaration, "format", "maxBytes")
}

// checkMenu checks the context menu of a surface (validateManifest of the reader).
func checkMenu(where string, raw any, commands []string) error {
	menu, ok := raw.([]any)
	if !ok || len(menu) == 0 || len(menu) > 16 {
		return fmt.Errorf("%s: surface menu must be an array of 1 to 16 items", where)
	}
	seen := map[string]bool{}
	for _, item := range menu {
		entry, ok := item.(map[string]any)
		if !ok {
			return fmt.Errorf("%s: a surface menu item must be an object", where)
		}
		if err := only(where+" surface menu item", entry, "command", "title"); err != nil {
			return err
		}
		command, isText := entry["command"].(string)
		if !isText || command == "" || !slices.Contains(commands, command) {
			return fmt.Errorf("%s: surface menu command %s must name a command declared in exposes", where, jsFieldText(entry, "command"))
		}
		if seen[command] {
			return fmt.Errorf("%s: surface menu command %s is repeated", where, command)
		}
		seen[command] = true
		if title, ok := entry["title"].(string); !ok || utf8.RuneCountInString(title) < 1 || utf8.RuneCountInString(title) > menuTitleMax {
			return fmt.Errorf("%s: surface menu title of %s must be 1 to %d characters", where, command, menuTitleMax)
		}
	}
	return nil
}

// checkOpens checks the files that a surface opens (validateManifest of the reader). params is the surface params.
func checkOpens(where string, raw any, params any) error {
	opens, ok := raw.(map[string]any)
	if !ok {
		return fmt.Errorf("%s: surface opens must be an object", where)
	}
	if err := only(where+" surface opens", opens, "extensions"); err != nil {
		return err
	}
	pathType := ""
	if schema, ok := params.(map[string]any); ok {
		if properties, ok := schema["properties"].(map[string]any); ok {
			if path, ok := properties["path"].(map[string]any); ok {
				if typeName, isString := path["type"].(string); isString {
					pathType = typeName
				}
			}
		}
	}
	if pathType != "string" {
		return fmt.Errorf("%s: surface opens requires surface params with a string property path", where)
	}
	extensions, ok := opens["extensions"].([]any)
	if !ok || len(extensions) == 0 {
		return fmt.Errorf("%s: surface opens extensions must be a non-empty array", where)
	}
	seen := map[string]bool{}
	for _, item := range extensions {
		extension, isText := item.(string)
		if !isText || !extensionPattern.MatchString(extension) {
			return fmt.Errorf("%s: surface opens extension %s must be lowercase letters and digits", where, jsValueText(item))
		}
		if seen[extension] {
			return fmt.Errorf("%s: surface opens extension %s is repeated", where, extension)
		}
		seen[extension] = true
	}
	return nil
}

// checkSections checks the sections of plugin.json (validateManifest of the reader). A section is a view with a composition and a
// height.
func checkSections(where, id string, sidecars []string, raw any, uiSurfaces map[string]any) error {
	sections, ok := raw.([]any)
	if !ok {
		return fmt.Errorf("%s: sections must be an array", where)
	}
	seen := map[string]bool{}
	for _, item := range sections {
		section, ok := item.(map[string]any)
		if !ok {
			return fmt.Errorf("%s: section must be an object", where)
		}
		// The status, module, fill and actions members are removed (docs/spec/plugins.md#sections).
		for _, field := range []string{"fill", "module", "status", "actions"} {
			if _, has := section[field]; has {
				return fmt.Errorf("%s: section %s %s is removed; a section takes composition and height", where, jsFieldText(section, "id"), field)
			}
		}
		if err := only(where+" section", section, "id", "name", "composition", "height", "unload", "caption"); err != nil {
			return err
		}
		sectionID, ok := section["id"].(string)
		if !ok || !strings.HasPrefix(sectionID, id+".") || !idPattern.MatchString(sectionID[len(id)+1:]) {
			return fmt.Errorf("%s: section id %s must be %s.<name>", where, jsFieldText(section, "id"), id)
		}
		if seen[sectionID] {
			return fmt.Errorf("%s: duplicate section %s", where, sectionID)
		}
		seen[sectionID] = true
		if !isText(section["name"]) {
			return fmt.Errorf("%s: section %s requires a name", where, sectionID)
		}
		composition, has := section["composition"]
		if !has {
			return fmt.Errorf("%s: section %s requires composition", where, sectionID)
		}
		if err := checkComposition(where+" section "+sectionID, composition, sidecars, uiSurfaces); err != nil {
			return err
		}
		height, has := section["height"]
		if !has {
			return fmt.Errorf("%s: section %s requires height", where, sectionID)
		}
		keyword, isKeyword := height.(string)
		count, isCount := integerValue(height)
		if !(isKeyword && keyword == "fill") && (!isCount || count < 1) {
			return fmt.Errorf("%s: section %s height must be \"fill\" or a positive integer", where, sectionID)
		}
		// default: caption is optional; a section without it has no caption row in a list set.
		if raw, has := section["caption"]; has {
			if _, ok := raw.(bool); !ok {
				return fmt.Errorf("%s: section %s caption must be a boolean", where, sectionID)
			}
		}
		// default: unload is optional; a section without it is never unloaded.
		if raw, has := section["unload"]; has {
			if err := checkUnload(where, "section "+sectionID, raw); err != nil {
				return err
			}
		}
	}
	return nil
}

// checkPreview checks the preview colors (validateManifest of the reader).
func checkPreview(where string, raw any) error {
	preview, ok := raw.(map[string]any)
	if !ok {
		return fmt.Errorf("%s: preview must be an object", where)
	}
	if err := only(where+" preview", preview, "ink"); err != nil {
		return err
	}
	if ink, ok := preview["ink"].(string); !ok || !tokenPattern.MatchString(ink) {
		return fmt.Errorf("%s: preview.ink must be a theme token name", where)
	}
	return nil
}

// settingCommonFields are the fields that every item may hold (docs/spec/settings.md#declarations).
// settingRuleShapes are the fields of each rule of a section, and the fields of it that name an item (docs/spec/settings.md#declarations).
var settingRuleShapes = map[string]struct {
	fields []string
	names  []string
}{
	"minBelowMax": {fields: []string{"rule", "min", "max"}, names: []string{"min", "max"}},
	"inRange":     {fields: []string{"rule", "key", "min", "max", "fix"}, names: []string{"key", "min", "max"}},
}

// checkSettingRules checks the rules of a section: each names minBelowMax or inRange, has the fields of that rule, and names its items
// by text, with fix a boolean.
func checkSettingRules(where, place string, raw any) error {
	rules, ok := raw.([]any)
	if !ok {
		return settingError(where, place, "rules must be an array")
	}
	for i, rawRule := range rules {
		rulePlace := fmt.Sprintf("%s, rule %d", place, i)
		rule, ok := rawRule.(map[string]any)
		if !ok {
			return settingError(where, rulePlace, "a rule must be an object")
		}
		// silent: a rule that is not text names no known rule, so the rule check refuses it.
		name, _ := rule["rule"].(string)
		shape, known := settingRuleShapes[name]
		if !known {
			return settingError(where, rulePlace, "rule must be minBelowMax or inRange")
		}
		if err := settingUnknown(where, rulePlace, rule, shape.fields...); err != nil {
			return err
		}
		for _, field := range shape.names {
			if _, ok := rule[field].(string); !ok {
				return settingError(where, rulePlace, field+" must be the name of an item")
			}
		}
		if fix, has := rule["fix"]; has {
			if _, ok := fix.(bool); !ok {
				return settingError(where, rulePlace, "fix must be a boolean")
			}
		}
	}
	return nil
}

var settingCommonFields = []string{"component", "label", "description", "dependsOn", "validate", "scope"}

// settingComponentFields are the fields that each component takes beyond the common fields (docs/spec/settings.md#controls).
var settingComponentFields = map[string][]string{
	"Toggle":        {"key", "source", "command", "default"},
	"Folder":        {"key", "command", "default"},
	"Segmented":     {"key", "values", "default", "category", "icons", "warnIf", "warn"},
	"Select":        {"key", "values", "category", "default", "warnIf", "warn"},
	"Text":          {"key", "kind", "consumer", "maxLength", "default", "placeholder"},
	"Number":        {"key", "min", "max", "step", "unit", "default"},
	"Slider":        {"key", "min", "max", "step", "unit", "default"},
	"Search":        {"command", "placeholder", "shortcut"},
	"Badge":         {"source", "tone"},
	"Chip":          {"values", "source", "command", "remove"},
	"Order":         {"key", "default", "rowControls", "note"},
	"Theme":         {"key", "default"},
	"Button":        {"command", "variant", "size", "icon", "iconOnly", "disabled"},
	"Status":        {"source", "commands"},
	"PluginHead":    {"source", "commands"},
	"PluginRow":     {"source", "commands"},
	"InstalledList": {"source", "commands"},
	"BrowseHead":    {"source", "commands"},
	"BrowseRow":     {"source", "commands"},
	"LookPreview":   {"source"},
	"SetList":       {"source", "commands"},
	"AccountList":   {"source", "commands"},
	"SetupStatus":   {"source", "commands"},
}

// settingDataComponents are the components that show a status, so each names its source.
// settingCoreStatusComponents are the components whose source is a status of core; a plugin page does not hold them.
var settingCoreStatusComponents = map[string]bool{"LookPreview": true, "SetList": true, "SetupStatus": true, "PluginHead": true, "InstalledList": true, "BrowseHead": true, "BrowseRow": true, "PluginRow": true}

var settingDataComponents = []string{"Status", "Badge", "PluginHead", "PluginRow", "InstalledList", "BrowseHead", "BrowseRow", "LookPreview", "SetList", "AccountList", "SetupStatus"}

// settingCommandsComponents are the data components that name their rows by commands (docs/spec/settings.md#controls).
var settingCommandsComponents = []string{"Status", "PluginHead", "PluginRow", "InstalledList", "BrowseHead", "BrowseRow", "SetList", "AccountList", "SetupStatus"}

// settingKeyedComponents are the components that store a value under a key, so they need a key or a source and a default.
var settingKeyedComponents = []string{"Toggle", "Segmented", "Select", "Text", "Number", "Slider", "Order", "Theme", "Folder"}

// settingValueForm returns the kind ("text" or "number"), the text form and whether a value is a non-empty text or an integer.
func settingValueForm(value any) (kind, form string, known bool) {
	if text, isText := value.(string); isText {
		return "text", text, text != ""
	}
	if n, isNumber := value.(json.Number); isNumber {
		if f, err := n.Float64(); err == nil && !math.IsInf(f, 0) && !math.IsNaN(f) {
			return "number", strconv.FormatFloat(f, 'f', -1, 64), true
		}
	}
	return "", "", false
}

// IsSettingFolder reports whether a value is an absolute path (IsAbsolutePath) or a path that starts with ~/, of at most 2048
// characters (docs/spec/settings.md#controls), the value of a Folder setting and its declared default.
func IsSettingFolder(value any) bool {
	text, isText := value.(string)
	return isText && utf8.RuneCountInString(text) >= 1 && utf8.RuneCountInString(text) <= addressMax && (IsAbsolutePath(text) || strings.HasPrefix(text, "~/"))
}

// settingError is the error of a settings declaration: the plugin, then the page, section or item that holds the error.
func settingError(where, place, message string) error {
	if place == "" {
		return fmt.Errorf("%s: plugin.json settings: %s", where, message)
	}
	return fmt.Errorf("%s: plugin.json settings: %s: %s", where, place, message)
}

// checkSettings checks the settings declaration of plugin.json: an array of pages, each of sections, each of items
// (docs/spec/settings.md#declarations). The flat form of a map of setting names is refused by name.
func checkSettings(where string, raw any, declared []string) error {
	if _, flat := raw.(map[string]any); flat {
		return settingError(where, "", "the flat form is removed; declare settings as an array of pages (docs/spec/settings.md#declarations)")
	}
	pages, ok := raw.([]any)
	if !ok {
		return settingError(where, "", "settings must be an array of pages")
	}
	for _, rawPage := range pages {
		if err := checkSettingPage(where, rawPage, declared); err != nil {
			return err
		}
	}
	return nil
}

// settingText reports whether the value is a string of from low to high characters (docs/spec/text-limits.md#unit).
func settingText(value any, low, high int) bool {
	s, ok := value.(string)
	return ok && utf8.RuneCountInString(s) >= low && utf8.RuneCountInString(s) <= high
}

// settingUnknown reports the first field of the object that the allowed fields do not name.
func settingUnknown(where, place string, object map[string]any, allowed ...string) error {
	for _, key := range sortedKeys(object) {
		if !slices.Contains(allowed, key) {
			return settingError(where, place, "unknown field "+key)
		}
	}
	return nil
}

// IsSettingAddress reports whether the value is an empty string or an http or https address of at most 2048 characters
// (docs/spec/settings.md#controls), the value of an address setting and its declared default.
func IsSettingAddress(value any) bool {
	if value == nil || value == "" {
		return true
	}
	s, ok := value.(string)
	return ok && utf8.RuneCountInString(s) <= addressMax && addressPattern.MatchString(s)
}

// checkSettingPage checks one page of the settings declaration.
func checkSettingPage(where string, raw any, declared []string) error {
	page, ok := raw.(map[string]any)
	if !ok {
		return settingError(where, "", "a page must be an object")
	}
	// silent: a page id that is not text fails the id pattern check below and is refused with its page.
	id, _ := page["id"].(string)
	place := "page " + id
	if !idPattern.MatchString(id) {
		return settingError(where, place, "id must be a lowercase name")
	}
	if err := settingUnknown(where, place, page, "id", "label", "description", "scope", "sections"); err != nil {
		return err
	}
	if !settingText(page["label"], 1, settingLabelMax) {
		return settingError(where, place, fmt.Sprintf("label must be 1 to %d characters", settingLabelMax))
	}
	if !settingText(page["description"], 1, settingDescriptionMax) {
		return settingError(where, place, fmt.Sprintf("description must be 1 to %d characters", settingDescriptionMax))
	}
	if scope, has := page["scope"]; has && scope != "global" {
		return settingError(where, place, `scope must be "global"`)
	}
	sections, ok := page["sections"].([]any)
	if !ok || len(sections) == 0 {
		return settingError(where, place, "sections must be a non-empty array")
	}
	for _, rawSection := range sections {
		if err := checkSettingSection(where, place, rawSection, declared); err != nil {
			return err
		}
	}
	return checkDependsOn(where, place, sections)
}

// checkDependsOn checks the dependsOn of each item of a checked page: the key of a Toggle of the same page, whose off state disables
// the item (docs/spec/settings.md#declarations).
func checkDependsOn(where, page string, sections []any) error {
	toggles := map[string]bool{}
	for _, rawSection := range sections {
		for _, rawItem := range rawSection.(map[string]any)["items"].([]any) {
			item := rawItem.(map[string]any)
			if key, ok := item["key"].(string); ok && item["component"] == "Toggle" {
				toggles[key] = true
			}
		}
	}
	for _, rawSection := range sections {
		section := rawSection.(map[string]any)
		for i, rawItem := range section["items"].([]any) {
			raw, has := rawItem.(map[string]any)["dependsOn"]
			if !has {
				continue
			}
			if key, ok := raw.(string); !ok || !toggles[key] {
				return settingError(where, fmt.Sprintf("%s, section %s, item %d", page, section["id"], i), "dependsOn must name the key of a Toggle of the page")
			}
		}
	}
	return nil
}

// checkSettingSection checks one section of a page.
func checkSettingSection(where, page string, raw any, declared []string) error {
	section, ok := raw.(map[string]any)
	if !ok {
		return settingError(where, page, "a section must be an object")
	}
	// silent: a section id that is not text fails the id pattern check below and is refused with its section.
	id, _ := section["id"].(string)
	place := page + ", section " + id
	if !idPattern.MatchString(id) {
		return settingError(where, place, "id must be a lowercase name")
	}
	if err := settingUnknown(where, place, section, "id", "label", "description", "items", "rules"); err != nil {
		return err
	}
	// The label of a section is optional; a section without one draws no group title (docs/spec/settings.md#sidebar-sets).
	if label, has := section["label"]; has && !settingText(label, 1, settingLabelMax) {
		return settingError(where, place, fmt.Sprintf("label must be 1 to %d characters", settingLabelMax))
	}
	if described, has := section["description"]; has && !settingText(described, 1, settingDescriptionMax) {
		return settingError(where, place, fmt.Sprintf("description must be 1 to %d characters", settingDescriptionMax))
	}
	items, ok := section["items"].([]any)
	if !ok {
		return settingError(where, place, "items must be an array")
	}
	if rawRules, has := section["rules"]; has {
		if err := checkSettingRules(where, place, rawRules); err != nil {
			return err
		}
	}
	for i, rawItem := range items {
		if err := checkSettingItem(where, place, i, rawItem, declared); err != nil {
			return err
		}
	}
	return nil
}

// checkSettingItem checks one item of a section: its component, its key or source, the fields the component takes and the
// value rules of the component (docs/spec/settings.md#controls).
func checkSettingItem(where, section string, index int, raw any, declared []string) error {
	place := fmt.Sprintf("%s, item %d", section, index)
	item, ok := raw.(map[string]any)
	if !ok {
		return settingError(where, place, "item must be an object")
	}
	// silent: a component that is not text is unknown, so the component check refuses it.
	component, _ := item["component"].(string)
	takes, known := settingComponentFields[component]
	if _, categorySelect := item["category"]; component == "Select" && categorySelect {
		takes = []string{"key", "category"} // default: a category select lists the plugins of its category and takes no default.
	}
	if !known {
		return settingError(where, place, fmt.Sprintf("component %s is not in the component set", jsFieldText(item, "component")))
	}
	// A plugin item reads only the statuses that its plugin declares, so a component whose source is a core status is refused
	// (docs/spec/settings.md#declarations).
	if settingCoreStatusComponents[component] {
		return settingError(where, place, fmt.Sprintf("component %s reads a core status and is not allowed on a plugin page", component))
	}
	if err := settingUnknown(where, place, item, append(append([]string{}, settingCommonFields...), takes...)...); err != nil {
		return err
	}
	if !settingText(item["label"], 1, settingLabelMax) {
		return settingError(where, place, fmt.Sprintf("label must be 1 to %d characters", settingLabelMax))
	}
	if described, has := item["description"]; has && !settingText(described, 1, settingDescriptionMax) {
		return settingError(where, place, fmt.Sprintf("description must be 1 to %d characters", settingDescriptionMax))
	}
	key, hasKey := item["key"]
	source, hasSource := item["source"]
	if hasKey && hasSource {
		return settingError(where, place, "an item sets key or source, not both")
	}
	if hasKey {
		if name, isText := key.(string); !isText || !settingPattern.MatchString(name) {
			return settingError(where, place, "invalid setting name "+jsValueText(key))
		}
	}
	if hasSource {
		if name, isText := source.(string); !isText || name == "" {
			return settingError(where, place, "source must be a name")
		}
	}
	if slices.Contains(settingDataComponents, component) && !hasSource {
		return settingError(where, place, fmt.Sprintf("component %s needs a source", component))
	}
	if component == "Chip" && !hasSource && item["values"] == nil {
		return settingError(where, place, "component Chip needs values or a source")
	}
	if slices.Contains(settingKeyedComponents, component) && !hasKey && !hasSource {
		return settingError(where, place, fmt.Sprintf("component %s needs a key or a source", component))
	}
	_, categorySelect := item["category"]
	// silent: a kind that is not text is refused by the kind check of the text item.
	secret, _ := item["kind"].(string)
	if slices.Contains(settingKeyedComponents, component) && hasKey && !(component == "Select" && categorySelect) && !(component == "Text" && secret == "secret") {
		if _, has := item["default"]; !has {
			return settingError(where, place, "default is required")
		}
	}
	if scope, has := item["scope"]; has {
		if scope != "global" {
			return settingError(where, place, `scope must be "global"`)
		}
		if !hasKey {
			return settingError(where, place, "scope needs a key")
		}
	}
	if d, has := item["default"].(map[string]any); has {
		if _, isTheme := d["theme"]; isTheme {
			return settingError(where, place, "theme default is core-only: a plugin declares no theme token")
		}
	}
	if slices.Contains(settingCommandsComponents, component) {
		commands, isList := item["commands"].([]any)
		if !isList || len(commands) == 0 {
			return settingError(where, place, fmt.Sprintf("component %s needs commands", component))
		}
		for _, name := range commands {
			if text, isText := name.(string); !isText || text == "" {
				return settingError(where, place, "commands must be a list of command names")
			}
		}
		if component == "AccountList" && len(commands) != 5 {
			return settingError(where, place, "component AccountList needs the five commands add, remove, login, login-cancel and logout")
		}
		if component == "SetupStatus" && len(commands) != 3 {
			return settingError(where, place, "component SetupStatus needs the three commands check, install and change")
		}
		if component == "BrowseHead" && len(commands) != 1 {
			return settingError(where, place, "component BrowseHead needs the one command browse")
		}
		if component == "BrowseRow" && len(commands) != 3 {
			return settingError(where, place, "component BrowseRow needs the three commands install, open and more")
		}
		if component == "PluginHead" && len(commands) != 6 {
			return settingError(where, place, "component PluginHead needs the six commands search, filter, update-all, release, app-update and replace")
		}
		if component == "InstalledList" && len(commands) != 6 {
			return settingError(where, place, "component InstalledList needs the six commands install, update, enable, disable, open and browse")
		}
		// Each position names a command the plugin exposes; the position carries the role (docs/spec/settings.md#controls).
		if component == "AccountList" || component == "SetupStatus" {
			for position, name := range commands {
				// silent: a command name that is not text is not a declared command, so it is refused.
				text, _ := name.(string)
				if !slices.Contains(declared, text) {
					return settingError(where, place, fmt.Sprintf("component %s command %d %s is not a declared command", component, position+1, text))
				}
			}
		}
	}
	if err := checkSettingComponent(where, place, component, item); err != nil {
		return err
	}
	if raw, has := item["validate"]; has {
		validate, ok := raw.(map[string]any)
		if !ok || !settingText(validate["pattern"], 1, math.MaxInt) || !settingText(validate["message"], 1, math.MaxInt) {
			return settingError(where, place, "validate must be an object with a pattern and a message")
		}
	}
	return nil
}

// checkSettingComponent checks the value rules and the limits of the component of an item.
func checkSettingComponent(where, place, component string, item map[string]any) error {
	at := func(message string) error { return settingError(where, place, message) }
	switch component {
	case "Toggle":
		if _, has := item["source"]; has && item["command"] == nil {
			return at("component Toggle with a source needs a command")
		}
		if d, has := item["default"]; has {
			if _, isBool := d.(bool); !isBool {
				return at("default must be a boolean")
			}
		}
	case "Segmented", "Select":
		if _, has := item["category"]; has {
			if component != "Select" {
				return at("category needs component Select")
			}
			if !isPluginCategory(item["category"]) {
				return at(fmt.Sprintf("category %s is not a plugin category of core", jsFieldText(item, "category")))
			}
			if !slices.Contains(pluginCategoryFunctions, jsFieldText(item, "category")) {
				return at(fmt.Sprintf("category %s is catalog-only: no plugin provides it", jsFieldText(item, "category")))
			}
			return nil
		}
		values, ok := item["values"].([]any)
		if !ok {
			return at(fmt.Sprintf("component %s needs values", component))
		}
		if component == "Segmented" && (len(values) < 2 || len(values) > 3) {
			return at("component Segmented takes 2 or 3 values")
		}
		if component == "Select" && len(values) < 2 {
			return at("component Select takes 2 or more values")
		}
		// The values are all text or all finite numbers. seen holds each value by its kind and value, and forms holds its text form,
		// which an icon key names (docs/spec/settings.md#declarations).
		seen := map[string]bool{}
		forms := map[string]bool{}
		kinds := map[string]bool{}
		for _, rawValue := range values {
			value, ok := rawValue.(map[string]any)
			kind, form, known := settingValueForm(value["value"])
			if !ok || !known || seen[kind+":"+form] || !settingText(value["label"], 1, settingLabelMax) {
				return at("values must be distinct non-empty strings or distinct finite numbers")
			}
			seen[kind+":"+form] = true
			forms[form] = true
			kinds[kind] = true
		}
		if len(kinds) > 1 {
			return at("values must be distinct non-empty strings or distinct finite numbers")
		}
		if icons, has := item["icons"]; has {
			mapped, isMap := icons.(map[string]any)
			if !isMap {
				return at("icons must map values to icon names")
			}
			for value, icon := range mapped {
				name, isName := icon.(string)
				if !forms[value] || !isName || name == "" {
					return at("icons must map values to icon names")
				}
			}
		}
		if kind, form, known := settingValueForm(item["default"]); !known || !seen[kind+":"+form] {
			return at("default must be one of values")
		}
		// A warning line shows when the value equals warnIf; the two props go together (docs/spec/settings.md#declarations).
		warnIf, hasWarnIf := item["warnIf"]
		warn, hasWarn := item["warn"]
		if hasWarnIf || hasWarn {
			if !hasWarnIf || !hasWarn {
				return at("warnIf and warn go together")
			}
			if kind, form, known := settingValueForm(warnIf); !known || !seen[kind+":"+form] {
				return at("warnIf must be one of values")
			}
			if !settingText(warn, 1, settingDescriptionMax) {
				return at(fmt.Sprintf("warn must be 1 to %d characters", settingDescriptionMax))
			}
		}
	case "Folder":
		if item["command"] == nil {
			return at("component Folder needs a command")
		}
		if command, isText := item["command"].(string); !isText || command == "" {
			return at("command must be a command name")
		}
		if !IsSettingFolder(item["default"]) {
			return at("default must be an absolute path or a path that starts with ~/")
		}
	case "Text":
		if placeholder, has := item["placeholder"]; has {
			if text, isText := placeholder.(string); !isText || text == "" {
				return at("placeholder must be a text")
			}
		}
		kind, isText := item["kind"].(string)
		if !isText || (kind != "text" && kind != "address" && kind != "secret") {
			return at("kind must be text, address or secret")
		}
		if _, has := item["consumer"]; has && kind != "secret" {
			return at("unknown field consumer")
		}
		if kind == "secret" {
			consumer, isConsumer := item["consumer"].(string)
			if _, has := item["consumer"]; !has {
				return at("secret " + jsValueText(item["key"]) + " consumer is required")
			}
			if !isConsumer || !idPattern.MatchString(consumer) {
				return at("secret " + jsValueText(item["key"]) + " consumer must be a plugin id")
			}
			if _, has := item["default"]; has {
				return at("secret " + jsValueText(item["key"]) + " takes no default")
			}
			if _, has := item["maxLength"]; has {
				return at("unknown field maxLength")
			}
			if _, has := item["scope"]; has {
				return at("secret " + jsValueText(item["key"]) + " takes no scope")
			}
			return nil
		}
		if kind == "address" {
			if _, has := item["maxLength"]; has {
				return at("unknown field maxLength")
			}
			if !IsSettingAddress(item["default"]) {
				return at("address default must be empty or an http or https address")
			}
			return nil
		}
		value, okDefault := item["default"].(string)
		max, has := item["maxLength"]
		n, isInt := integerValue(max)
		if !has || !isInt || n < 1 || !okDefault || float64(utf8.RuneCountInString(value)) > n {
			return at("string default and maxLength are invalid")
		}
	case "Number", "Slider":
		low, okMin := integerValue(item["min"])
		high, okMax := integerValue(item["max"])
		if !okMin || !okMax {
			return at("integer default and bounds are invalid")
		}
		if component == "Slider" {
			_, okStep := integerValue(item["step"])
			unit, okUnit := item["unit"].(string)
			if !okStep || !okUnit || unit == "" {
				return at("component Slider needs an integer step and a unit")
			}
			if low >= high {
				return at("integer default and bounds are invalid")
			}
		} else if low > high {
			return at("integer default and bounds are invalid")
		}
		if d, has := item["default"]; has {
			n, isInt := integerValue(d)
			if !isInt || n < low || n > high {
				return at("integer default and bounds are invalid")
			}
		}
	case "Search":
		if item["command"] == nil {
			return at("component Search needs a command")
		}
		if placeholder, has := item["placeholder"]; has {
			if text, isText := placeholder.(string); !isText || text == "" {
				return at("placeholder must be a text")
			}
		}
		if shortcut, has := item["shortcut"]; has {
			if name, isText := shortcut.(string); !isText || name == "" {
				return at("shortcut must be a name")
			}
		}
	case "Chip":
		if _, has := item["values"]; !has {
			if _, has := item["source"]; !has {
				return at("component Chip needs values or a source")
			}
		}
		if values, has := item["values"]; has {
			if list, isList := values.([]any); !isList || len(list) == 0 {
				return at("values must be a non-empty list")
			}
		}
		if item["command"] == nil {
			return at("component Chip needs a command")
		}
		if remove, has := item["remove"]; has {
			if _, isBool := remove.(bool); !isBool {
				return at("remove must be a boolean")
			}
		}
	case "Order":
		// An Order default holds the four sides, each once (docs/spec/settings.md#controls).
		if !isSideOrder(item["default"]) {
			return at("default must hold the four sides, each once")
		}
		if row, has := item["rowControls"]; has {
			list, isList := row.([]any)
			if !isList {
				return at("rowControls must be a list of toggle and select entries")
			}
			for _, entry := range list {
				if !isRowControl(entry) {
					return at("rowControls entry must be toggle or a select of sidebar-sets with a prefix")
				}
			}
		}
		if note, has := item["note"]; has && note != "focus" {
			return at("note must be focus")
		}
	case "Theme":
		if !isText(item["default"]) {
			return at("default must be a theme name")
		}
	case "Button":
		if d, has := item["disabled"]; has {
			if _, isBool := d.(bool); !isBool {
				return at("disabled must be a boolean")
			}
		}
		// silent: a disabled value that is not a boolean is refused above.
		if disabled, _ := item["disabled"].(bool); !disabled && item["command"] == nil {
			return at("component Button needs a command")
		}
		if variant, has := item["variant"]; has {
			// silent: a variant that is not text is none of the listed values, so it is refused.
			if v, _ := variant.(string); v != "primary" && v != "secondary" && v != "ghost" && v != "danger" {
				return at("variant must be primary, secondary, ghost or danger")
			}
		}
		if size, has := item["size"]; has {
			// silent: a size that is not text is none of the listed values, so it is refused.
			if z, _ := size.(string); z != "md" && z != "sm" {
				return at("size must be md or sm")
			}
		}
		if icon, has := item["icon"]; has {
			if name, isText := icon.(string); !isText || name == "" {
				return at("icon must be a name")
			}
		}
		if raw, has := item["iconOnly"]; has {
			iconOnly, isBool := raw.(bool)
			if !isBool {
				return at("iconOnly must be a boolean")
			}
			if _, hasIcon := item["icon"]; iconOnly && !hasIcon {
				return at("an icon-only button needs an icon")
			}
		}
	case "Badge":
		if tone, has := item["tone"]; has {
			// silent: a tone that is not text is none of the listed values, so it is refused.
			if t, _ := tone.(string); t != "ok" && t != "warn" && t != "err" && t != "acc" && t != "neutral" {
				return at("tone must be ok, warn, err, acc or neutral")
			}
		}
	}
	return nil
}

// checkSidebarDefaults checks the sidebar sets and the card and window defaults of plugin.json (validatePluginSidebarDefaults
// and validateSidebars of the reader).
func checkSidebarDefaults(where string, manifest map[string]any, raw any) error {
	sidebars, ok := raw.(map[string]any)
	if !ok {
		return fmt.Errorf("%s: sidebars must be an object", where)
	}
	if err := only(where+" sidebars", sidebars, "sets", "card", "window"); err != nil {
		return err
	}
	sets, ok := sidebars["sets"].([]any)
	if !ok {
		return fmt.Errorf("%s: sidebars requires sets and links", where)
	}
	setIDs := map[string]bool{}
	for _, item := range sets {
		set, ok := item.(map[string]any)
		if !ok || !isText(set["id"]) || !isStringValue(set["title"]) || !isList(set["sections"]) {
			return fmt.Errorf("%s: every set requires id, title, and sections", where)
		}
		setID := set["id"].(string)
		if err := only(where+" set "+setID, set, "id", "title", "sections", "layout"); err != nil {
			return err
		}
		if title := set["title"].(string); utf8.RuneCountInString(title) < 1 || utf8.RuneCountInString(title) > setTitleMax {
			return fmt.Errorf("%s: set %s title must be 1 to %d characters", where, setID, setTitleMax)
		}
		listed := map[string]bool{}
		for _, section := range set["sections"].([]any) {
			sectionID, isText := section.(string)
			if !isText || sectionID == "" {
				return fmt.Errorf("%s: set %s sections must be section ids", where, setID)
			}
			if listed[sectionID] {
				return fmt.Errorf("%s: set %s lists section %s twice", where, setID, sectionID)
			}
			listed[sectionID] = true
		}
		// default: a layout that is not text is not list or tabs, so the check refuses it.
		if layout, _ := set["layout"].(string); layout != "list" && layout != "tabs" {
			return fmt.Errorf("%s: set %s layout must be list or tabs", where, setID)
		}
		if setID == "off" || setID == "inherit" {
			return fmt.Errorf("%s: set id %s is reserved", where, setID)
		}
		if setIDs[setID] {
			return fmt.Errorf("%s: duplicate set %s", where, setID)
		}
		setIDs[setID] = true
	}
	for _, item := range sets {
		setID := item.(map[string]any)["id"].(string)
		if !idPattern.MatchString(setID) {
			return fmt.Errorf("%s: invalid local set id %s", where, setID)
		}
	}
	for _, side := range []struct {
		kind  string
		sides []string
	}{{"card", []string{"top", "bottom", "left", "right"}}, {"window", []string{"left", "right", "top", "bottom"}}} {
		mapping, present := sidebars[side.kind]
		if !present {
			continue
		}
		if side.kind == "card" {
			if _, hasSurface := manifest["surface"]; !hasSurface {
				return fmt.Errorf("%s: card defaults require a surface", where)
			}
		}
		defaults, ok := mapping.(map[string]any)
		if !ok {
			return fmt.Errorf("%s: sidebar %s defaults must be an object", where, side.kind)
		}
		if err := only(where+" sidebar "+side.kind, defaults, side.sides...); err != nil {
			return err
		}
		for _, name := range sortedKeys(defaults) {
			if target, ok := defaults[name].(string); !ok || !setIDs[target] {
				return fmt.Errorf("%s: %s %s names unknown set %s", where, side.kind, name, jsValueText(defaults[name]))
			}
		}
	}
	return nil
}

func isStringValue(value any) bool {
	_, ok := value.(string)
	return ok
}

func isList(value any) bool {
	_, ok := value.([]any)
	return ok
}

// checkExposes checks the exposes declaration of the plugin owner (validateExposes of the reader): the kinds status,
// commands and element, and for each entry a name `<owner>.<name>`, a description, the schemas of its fields, an object
// params schema of a command and a boolean many of an element entry; a command has no timeout. A name is declared once per kind.
func checkExposes(owner string, raw any) error {
	where := owner + " exposes"
	exposes, ok := raw.(map[string]any)
	if !ok {
		return fmt.Errorf("%s: expected an object", where)
	}
	if err := only(where, exposes, "status", "commands", "element"); err != nil {
		return err
	}
	fields := map[string][]string{"status": {"schema"}, "commands": {"params", "result"}, "element": nil}
	seen := map[string]bool{}
	for _, kind := range sortedKeys(exposes) {
		entries, ok := exposes[kind].([]any)
		if !ok {
			return fmt.Errorf("%s: %s must be an array", where, kind)
		}
		for _, item := range entries {
			entry, ok := item.(map[string]any)
			if !ok {
				return fmt.Errorf("%s: %s entry must be an object", where, kind)
			}
			name, isName := entry["name"].(string)
			if !isName || !strings.HasPrefix(name, owner+".") || !exposeNamePattern.MatchString(name) {
				return fmt.Errorf("%s: name %s must be %s.<name> with lowercase letters, digits, dots, and hyphens", where, jsFieldText(entry, "name"), owner)
			}
			if seen[kind+" "+name] {
				return fmt.Errorf("%s: duplicate %s %s", where, kind, name)
			}
			seen[kind+" "+name] = true
			at := where + " " + name
			// A command ends by its reply or by the end of its peer (docs/spec/exposure.md, command timeout), so the former
			// member is refused by its own name.
			if _, has := entry["timeout"]; has && kind == "commands" {
				return fmt.Errorf("%s: timeout is not a member of a command declaration", at)
			}
			allowed := append([]string{"name", "description"}, fields[kind]...)
			if kind == "element" {
				allowed = append(allowed, "many")
			}
			if kind == "status" {
				allowed = append(allowed, "summary", "activity")
			}
			if err := only(at, entry, allowed...); err != nil {
				return err
			}
			if _, ok := text(entry["description"]); !ok {
				return fmt.Errorf("%s: description is required", at)
			}
			for _, field := range fields[kind] {
				value, has := entry[field]
				if !has {
					return fmt.Errorf("%s: %s is required", at, field)
				}
				if err := checkSchema(at+" "+field, value); err != nil {
					return err
				}
			}
			if kind == "commands" {
				params, isObject := entry["params"].(map[string]any)
				if !isObject || params["type"] != "object" {
					return fmt.Errorf("%s: params must be an object schema", at)
				}
			}
			if raw, has := entry["many"]; has {
				if _, isBool := raw.(bool); !isBool {
					return fmt.Errorf("%s: many must be a boolean", at)
				}
			}
			// A status with summary true is a tab summary (docs/spec/exposure.md#entry-fields).
			if raw, has := entry["summary"]; has {
				if _, isBool := raw.(bool); !isBool {
					return fmt.Errorf("%s: summary must be a boolean", at)
				}
			}
			// A status with activity true reports the activity of its surface as its value (docs/spec/activity.md#declaration).
			if raw, has := entry["activity"]; has && raw != true {
				return fmt.Errorf("%s: activity must be true", at)
			}
		}
	}
	return nil
}

// The UI_VOCABULARY and UI_CAPS of the plugin UI protocol (docs/spec/plugin-ui.json).
const (
	uiVocabularyMajor = 1
	uiVocabularyMinor = 0
	uiStateBytes      = 4194304
)

var (
	uiSurfaceName    = regexp.MustCompile(`^[a-z][a-z0-9-]{0,63}$`)
	uiVocabularyForm = regexp.MustCompile(`^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$`)
)

// isSpecFile reports whether the value is a spec file of ui: a path inside the release that ends in .json, with no empty,
// `.`, `..` or `.binary` segment (isSpecFile of the reader).
func isSpecFile(value any) bool {
	path, ok := value.(string)
	if !ok || path == "" || !strings.HasSuffix(path, ".json") {
		return false
	}
	for _, segment := range strings.Split(path, "/") {
		if segment == "" || segment == "." || segment == ".." || segment == ".binary" {
			return false
		}
	}
	return true
}

// checkUi checks the ui of plugin.json (checkUi of the reader): {vocabulary, surfaces, components?}
// (docs/spec/plugin-ui.md#declaration). The surface names are read in sorted order, as the other readers read them.
func checkUi(where string, raw any) error {
	ui, ok := raw.(map[string]any)
	_, hasVocabulary := ui["vocabulary"]
	_, hasSurfaces := ui["surfaces"]
	valid := ok && hasVocabulary && hasSurfaces
	for key := range ui {
		valid = valid && (key == "vocabulary" || key == "surfaces" || key == "components")
	}
	if !valid {
		return fmt.Errorf("%s: ui must be {vocabulary, surfaces, components?}", where)
	}
	vocabulary, isString := ui["vocabulary"].(string)
	var version []string
	if isString {
		version = uiVocabularyForm.FindStringSubmatch(vocabulary)
	}
	if version == nil {
		return fmt.Errorf("%s: ui vocabulary must be <major>.<minor>", where)
	}
	// The parts have no leading zeros, so compareVersion compares them as numbers of any length.
	if compareVersion(version[1], strconv.Itoa(uiVocabularyMajor)) != 0 || compareVersion(version[2], strconv.Itoa(uiVocabularyMinor)) > 0 {
		return fmt.Errorf("%s: ui vocabulary %s is not supported by core %d.%d", where, vocabulary, uiVocabularyMajor, uiVocabularyMinor)
	}
	if components, has := ui["components"]; has && !isSpecFile(components) {
		return fmt.Errorf("%s: ui components must be a path inside the plugin release that ends in .json", where)
	}
	surfaces, ok := ui["surfaces"].(map[string]any)
	if !ok || len(surfaces) == 0 {
		return fmt.Errorf("%s: ui surfaces must be a non-empty object", where)
	}
	for _, name := range sortedKeys(surfaces) {
		if !uiSurfaceName.MatchString(name) {
			return fmt.Errorf("%s: ui surface name %s must match ^[a-z][a-z0-9-]{0,63}$", where, name)
		}
		surface, ok := surfaces[name].(map[string]any)
		_, hasSpec := surface["spec"]
		valid := ok && hasSpec
		for key := range surface {
			valid = valid && (key == "spec" || key == "state")
		}
		if !valid {
			return fmt.Errorf("%s: ui surface %s must be {spec, state?}", where, name)
		}
		if !isSpecFile(surface["spec"]) {
			return fmt.Errorf("%s: ui surface %s spec must be a path inside the plugin release that ends in .json", where, name)
		}
		rawState, has := surface["state"]
		if !has {
			continue
		}
		state, ok := rawState.(map[string]any)
		valid = ok
		for key := range state {
			valid = valid && key == "maxBytes"
		}
		if !valid {
			return fmt.Errorf("%s: ui surface %s state must be {maxBytes?}", where, name)
		}
		if rawMax, has := state["maxBytes"]; has {
			if maxBytes, isInteger := integerValue(rawMax); !isInteger || maxBytes < 1 || maxBytes > uiStateBytes {
				return fmt.Errorf("%s: ui surface %s state maxBytes must be a positive integer up to %d", where, name, uiStateBytes)
			}
		}
	}
	return nil
}

// specCompositions are the compositions of the plugin that name a spec surface: the surface, the sections and the tab overlays
// (specCompositions of the reader).
func specCompositions(manifest map[string]any) []map[string]any {
	var compositions []map[string]any
	add := func(owner any) {
		if object, ok := owner.(map[string]any); ok {
			if composition, ok := object["composition"].(map[string]any); ok && composition["kind"] == "spec" {
				compositions = append(compositions, composition)
			}
		}
	}
	add(manifest["surface"])
	for _, member := range []string{"sections", "tabOverlays"} {
		if list, ok := manifest[member].([]any); ok {
			for _, item := range list {
				add(item)
			}
		}
	}
	return compositions
}

// checkUiNames runs the cross checks of ui (checkUiNames of the reader): a spec composition requires ui and a service, and every
// spec surface is named by a composition.
func checkUiNames(where string, manifest map[string]any) error {
	specs := specCompositions(manifest)
	rawUi, hasUi := manifest["ui"]
	if len(specs) > 0 && !hasUi {
		return fmt.Errorf("%s: a spec composition requires ui", where)
	}
	if _, hasService := manifest["service"]; len(specs) > 0 && !hasService {
		return fmt.Errorf("%s: a spec composition requires a service", where)
	}
	if !hasUi {
		return nil
	}
	named := map[string]bool{}
	for _, composition := range specs {
		if name, ok := composition["ui"].(string); ok {
			named[name] = true
		}
	}
	for _, name := range sortedKeys(rawUi.(map[string]any)["surfaces"].(map[string]any)) {
		if !named[name] {
			return fmt.Errorf("%s: ui surface %s is named by no composition", where, name)
		}
	}
	return nil
}

// checkService checks the service of plugin.json (checkService of the reader): {page}, whose page is a path inside the
// plugin release that ends in .html (docs/spec/plugins.md#services).
func checkService(where string, raw any) error {
	service, ok := raw.(map[string]any)
	if _, hasPage := service["page"]; !ok || !hasPage || len(service) != 1 {
		return fmt.Errorf("%s: service must be {page}", where)
	}
	if !isViewPage(service["page"]) {
		return fmt.Errorf("%s: service page must be a path inside the plugin release that ends in .html", where)
	}
	return nil
}

// checkDialogs checks the dialogs of plugin.json: each name has the form of a region name and maps to {page, regions?}, whose
// page is a page of the plugin as the page of a view composition and whose regions are the regions of a view composition
// (docs/spec/plugins.md#dialogs). The names are read in sorted order, as the other readers read them.
func checkDialogs(where string, raw any, sidecars []string) error {
	dialogs, ok := raw.(map[string]any)
	if !ok {
		return fmt.Errorf("%s: dialogs must be an object", where)
	}
	for _, name := range sortedKeys(dialogs) {
		if !regionPattern.MatchString(name) {
			return fmt.Errorf("%s: dialogs.%s is not a dialog name", where, name)
		}
		dialog, ok := dialogs[name].(map[string]any)
		_, hasPage := dialog["page"]
		valid := ok && hasPage
		for key := range dialog {
			valid = valid && (key == "page" || key == "regions")
		}
		if !valid {
			return fmt.Errorf("%s: dialogs.%s must be {page, regions?}", where, name)
		}
		if !isViewPage(dialog["page"]) {
			return fmt.Errorf("%s: dialogs.%s page must be a path inside the plugin release that ends in .html", where, name)
		}
		raw, has := dialog["regions"]
		if !has {
			continue
		}
		regions, ok := raw.([]any)
		if !ok || len(regions) == 0 {
			return fmt.Errorf("%s: dialogs.%s composition: regions must be a non-empty array", where, name)
		}
		if err := checkRegions(fmt.Sprintf("%s: dialogs.%s", where, name), regions, []any{}, sidecars); err != nil {
			return err
		}
	}
	return nil
}

// isViewPage reports whether the value is the page of a view: a path inside the release that ends in .html, with no empty,
// `.`, `..` or `.binary` segment (isViewPage of the reader).
func isViewPage(value any) bool {
	page, ok := value.(string)
	if !ok || page == "" || !strings.HasSuffix(page, ".html") {
		return false
	}
	for _, segment := range strings.Split(page, "/") {
		if segment == "" || segment == "." || segment == ".." || segment == ".binary" {
			return false
		}
	}
	return true
}

// checkComposition checks the composition of a surface (checkComposition of the reader). sidecars are the dependency names;
// uiSurfaces are the surfaces of ui, nil without ui.
func checkComposition(where string, raw any, sidecars []string, uiSurfaces map[string]any) error {
	composition, ok := raw.(map[string]any)
	if !ok {
		return fmt.Errorf("%s: composition must be an object", where)
	}
	switch composition["kind"] {
	case "spec":
		if _, has := composition["ui"]; !has || len(composition) != 2 {
			return fmt.Errorf("%s composition: spec composition must be {kind, ui}", where)
		}
		// Without ui the cross check of ValidateManifest refuses the plugin with "a spec composition requires ui".
		if uiSurfaces != nil {
			name, isString := composition["ui"].(string)
			if _, named := uiSurfaces[name]; !isString || !named {
				return fmt.Errorf("%s composition: ui %s is not a surface of ui.surfaces", where, jsFieldText(composition, "ui"))
			}
		}
		return nil
	case "dom":
		return fmt.Errorf("%s composition: kind dom is removed; the composition takes kind view", where)
	case "view":
		return checkView(where, composition, sidecars)
	case "hybrid":
		return fmt.Errorf("%s composition: kind hybrid is removed; the composition takes kind view", where)
	}
	return fmt.Errorf("%s composition: composition kind must be view or spec", where)
}

// checkView checks the view composition: its page, its regions and its overlays.
func checkView(where string, composition map[string]any, sidecars []string) error {
	if err := only(where+" composition", composition, "kind", "page", "regions", "overlays"); err != nil {
		return err
	}
	page, has := composition["page"]
	if !has {
		return fmt.Errorf("%s composition: view composition requires page", where)
	}
	if !isViewPage(page) {
		return fmt.Errorf("%s composition: page must be a path inside the plugin release that ends in .html", where)
	}
	regions, overlays := []any{}, []any{}
	if raw, has := composition["regions"]; has {
		list, ok := raw.([]any)
		if !ok || len(list) == 0 {
			return fmt.Errorf("%s composition: regions must be a non-empty array", where)
		}
		regions = list
	}
	if raw, has := composition["overlays"]; has {
		list, ok := raw.([]any)
		if !ok {
			return fmt.Errorf("%s composition: overlays must be an array", where)
		}
		overlays = list
	}
	return checkRegions(where, regions, overlays, sidecars)
}

// checkRegions checks the regions and the overlays of a view; the names of both are unique (checkRegions of the reader).
func checkRegions(where string, regions, overlays []any, sidecars []string) error {
	names := map[string]bool{}
	for _, item := range regions {
		region, ok := item.(map[string]any)
		if !ok {
			return fmt.Errorf("%s composition region: expected an object", where)
		}
		name, isName := region["name"].(string)
		if !isName || !regionPattern.MatchString(name) {
			return fmt.Errorf("%s composition: invalid region name %s", where, jsFieldText(region, "name"))
		}
		if names[name] {
			return fmt.Errorf("%s composition: duplicate name %s", where, name)
		}
		names[name] = true
		regionWhere := where + " composition region " + name
		switch region["kind"] {
		case "document":
			if err := only(regionWhere, region, "name", "kind", "input"); err != nil {
				return err
			}
			if region["input"] != "native" {
				return fmt.Errorf("%s: document input must be native", regionWhere)
			}
		case "image":
			if err := only(regionWhere, region, "name", "kind", "sidecar", "present", "input"); err != nil {
				return err
			}
			if region["input"] != "dom" {
				return fmt.Errorf("%s: image input must be dom", regionWhere)
			}
			sidecar, isSidecar := region["sidecar"].(string)
			if !isSidecar || !slices.Contains(sidecars, sidecar) {
				return fmt.Errorf("%s: sidecar must be declared by the plugin", regionWhere)
			}
			// The presentation mode has no default (docs/spec/native-surfaces.md#image-regions).
			if present := region["present"]; present != "copy" && present != "lease" {
				return fmt.Errorf("%s: image present must be copy or lease", regionWhere)
			}
		default:
			return fmt.Errorf("%s: kind must be document or image", regionWhere)
		}
	}
	for _, item := range overlays {
		overlay, isText := item.(string)
		if !isText || !regionPattern.MatchString(overlay) {
			return fmt.Errorf("%s composition: invalid overlay name %s", where, jsValueText(item))
		}
		if names[overlay] {
			return fmt.Errorf("%s composition: duplicate name %s", where, overlay)
		}
		names[overlay] = true
	}
	return nil
}
