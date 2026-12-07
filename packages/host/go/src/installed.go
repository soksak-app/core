package host

// Provides the plugins installed in the configuration folder to the page and finds their sidecars (the section on providing installed plugins of docs/spec/installation.md). A file is read only from
// the folder that the installation recorded in installed.json. The install state is read for every request, so a page loaded after a change sees that change.
// The format check uses the implementation of the command line sok.

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"maps"
	"mime"
	"net/http"
	"os"
	"path"
	"path/filepath"
	"slices"
	"strings"
	"unicode/utf8"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// diagnosticPlugins is true in a diagnostic build. The init of diagnostics.go turns it on, and when it is true, /installed-plugins.json
// holds the diagnostics.json of the installed plugins.
var diagnosticPlugins bool

// InstalledPluginsPath is the path from which the page reads the list of installed plugins.
const InstalledPluginsPath = "/installed-plugins.json"

// installedPlugin is one enabled installed plugin and its file folder.
type installedPlugin struct {
	id, pkg, version, dir string
	manifest              []byte
}

// enabledPlugins returns the enabled installed plugins in the order of their ids. The install folder is recorded as a path relative to the configuration folder, and the conversion report of
// a format 1 file is written to the standard error, which is the application log (docs/spec/installation.md).
func enabledPlugins(configDir string) ([]installedPlugin, *sok.InstalledState, error) {
	state, manifests, err := sok.ReadInstalledManifests(configDir)
	if err != nil {
		return nil, nil, err
	}
	var plugins []installedPlugin
	for id, plugin := range state.Plugins {
		if !plugin.Enabled {
			continue
		}
		name, err := sok.InstalledName(configDir, plugin)
		if err != nil {
			return nil, nil, err
		}
		manifest, ok := manifests[id]
		if !ok {
			return nil, nil, fmt.Errorf("plugin %s has no installed manifest", id)
		}
		plugins = append(plugins, installedPlugin{id: id, pkg: name, version: plugin.Version, dir: filepath.Join(configDir, plugin.Path), manifest: manifest.Compact})
	}
	slices.SortFunc(plugins, func(a, b installedPlugin) int { return strings.Compare(a.id, b.id) })
	return plugins, state, nil
}

// PluginFolder returns the folder of the enabled installed plugin, which the document regions of its surfaces serve
// at soksak://<plugin>/ (docs/spec/native-surfaces.md#document-regions).
func PluginFolder(configDir, plugin string) (string, error) {
	state, err := sok.ReadInstalledRecord(configDir)
	if err != nil {
		return "", err
	}
	entry, ok := state.Plugins[plugin]
	if !ok || !entry.Enabled {
		return "", fmt.Errorf("plugin %s is not installed and enabled", plugin)
	}
	if _, err := sok.ReadInstalledManifest(configDir, plugin, entry); err != nil {
		return "", err
	}
	return filepath.Join(configDir, entry.Path), nil
}

// sidecarFacts are the facts of a sidecar dependency that the installed document carries: the message form
// (docs/spec/sidecars.md#messages). The field is copied from sidecar.json as it is, and the page validates it. A field that
// sidecar.json lacks is omitted.
type sidecarFacts struct {
	Message json.RawMessage `json:"message,omitempty"`
}

// sidecarFactsOf returns, for each plugin id, the facts of its sidecar dependencies by sidecar name. A plugin without sidecar dependencies has no entry.
func sidecarFactsOf(configDir string) (map[string]map[string]sidecarFacts, error) {
	declarations, err := InstalledSidecars(configDir)
	if err != nil {
		return nil, err
	}
	facts := map[string]map[string]sidecarFacts{}
	for _, declaration := range declarations {
		// A sidecar that the installation cannot read has no facts; the host refuses it and a send to it fails with the error.
		if declaration.Error != "" {
			continue
		}
		file := filepath.Join(declaration.Folder, "sidecar.json")
		var fields map[string]json.RawMessage
		if err := json.Unmarshal(declaration.Data, &fields); err != nil {
			return nil, fmt.Errorf("%s: %w", file, err)
		}
		// default: a sidecar.json that is the JSON null has no fields, and it is refused as not an object.
		if fields == nil {
			return nil, fmt.Errorf("%s: expected an object", file)
		}
		for _, dependent := range declaration.Dependents {
			if facts[dependent] == nil {
				facts[dependent] = map[string]sidecarFacts{}
			}
			facts[dependent][declaration.Name] = sidecarFacts{Message: fields["message"]}
		}
	}
	return facts, nil
}

// InstalledPluginsDocument is the content of /installed-plugins.json. For each plugin, it holds the installed plugin.json as a manifest so that
// the page registers the plugins before the first screen, and the facts of its sidecar dependencies. When the install state cannot be read, it is a { "error" } document.
func InstalledPluginsDocument(configDir string, diagnostics bool) []byte {
	type entry struct {
		ID          string                  `json:"id"`
		Package     string                  `json:"package"`
		Version     string                  `json:"version"`
		Folder      string                  `json:"folder"`
		Manifest    json.RawMessage         `json:"manifest"`
		Sidecars    map[string]sidecarFacts `json:"sidecars,omitempty"`
		Diagnostics json.RawMessage         `json:"diagnostics,omitempty"`
	}
	failure := func(err error) []byte {
		data, marshalErr := json.Marshal(map[string]string{"error": err.Error()})
		if marshalErr != nil {
			return []byte(`{"error":"the error text cannot be encoded"}`)
		}
		return data
	}
	plugins, _, err := enabledPlugins(configDir)
	if err != nil {
		return failure(err)
	}
	facts, err := sidecarFactsOf(configDir)
	if err != nil {
		return failure(err)
	}
	entries := []entry{}
	for _, plugin := range plugins {
		item := entry{ID: plugin.id, Package: plugin.pkg, Version: plugin.version, Folder: plugin.dir, Manifest: plugin.manifest, Sidecars: facts[plugin.id]}
		if diagnostics {
			file := filepath.Join(plugin.dir, "diagnostics.json")
			data, err := os.ReadFile(file)
			switch {
			case errors.Is(err, os.ErrNotExist):
				// default: a plugin without diagnostics.json has no diagnostic declaration.
			case err != nil:
				return failure(err)
			case !json.Valid(data):
				return failure(fmt.Errorf("%s is not valid JSON", file))
			default:
				var compact bytes.Buffer
				if err := json.Compact(&compact, data); err != nil {
					return failure(err)
				}
				item.Diagnostics = compact.Bytes()
			}
		}
		entries = append(entries, item)
	}
	data, err := json.Marshal(map[string]any{"plugins": entries})
	if err != nil {
		return failure(err)
	}
	return data
}

// InstalledPlugins is the document of the installed plugins of the host, for a workbench without a page.
func (h *Host) InstalledPlugins() []byte {
	return InstalledPluginsDocument(h.configDir, diagnosticPlugins)
}

// InstalledModule returns the path when /modules/<package>/<path> is a file of an enabled installed plugin. When installed is
// false, that module belongs to the application frontend. When the path is wrong, found is false.
func InstalledModule(configDir, urlPath string) (file string, installed, found bool, err error) {
	rest, ok := strings.CutPrefix(urlPath, "/modules/")
	if !ok {
		return "", false, false, nil
	}
	parts := strings.Split(rest, "/")
	count := 1
	if strings.HasPrefix(parts[0], "@") {
		count = 2
	}
	if len(parts) <= count {
		return "", false, false, nil
	}
	name := strings.Join(parts[:count], "/")
	dir, err := installedPackage(configDir, name)
	if err != nil {
		// default: an installation that cannot be read has no installed plugin, so the bundled frontend serves the path and the core
		// modules load; /installed-plugins.json carries the error and the start records it (docs/spec/installation.md#serving-installed-plugins).
		return "", false, false, nil
	}
	if dir == "" {
		return "", false, false, nil
	}
	file, found = insidePackage(dir, parts[count:])
	return file, true, found, nil
}

// installedPackage returns the folder of the enabled installed plugin of the package name, or an empty string when
// no enabled plugin has it. The name of a plugin is in its package.json, so the request reads the names in id order up
// to that plugin, and the manifest of that plugin alone. A package.json that cannot be read names no package;
// /installed-plugins.json carries its error.
func installedPackage(configDir, name string) (string, error) {
	state, err := sok.ReadInstalledRecord(configDir)
	if err != nil {
		return "", err
	}
	for _, id := range slices.Sorted(maps.Keys(state.Plugins)) {
		plugin := state.Plugins[id]
		if !plugin.Enabled {
			continue
		}
		if pkg, err := sok.InstalledName(configDir, plugin); err != nil || pkg != name {
			continue
		}
		if _, err := sok.ReadInstalledManifest(configDir, id, plugin); err != nil {
			return "", err
		}
		return filepath.Join(configDir, plugin.Path), nil
	}
	return "", nil
}

// insidePackage returns the file at a relative path inside a package when every part of the path is a name and the
// file is a regular file.
func insidePackage(dir string, parts []string) (string, bool) {
	if slices.ContainsFunc(parts, func(part string) bool { return part == "" || part == "." || part == ".." }) {
		return "", false
	}
	file := filepath.Join(dir, filepath.FromSlash(path.Join(parts...)))
	info, err := os.Stat(file)
	if err != nil || !info.Mode().IsRegular() {
		return "", false
	}
	return file, true
}

// coreRootFile is the file of the bundled frontend that lists the core targets of the view import map. The staging tool
// writes it from viewCoreTargets of @soksak/plugin-api (CORE_ROOT_FILE), so the host holds no copy of the list.
const coreRootFile = "core-root.json"

// coreRootTargets reads the core targets of the view import map from core-root.json of the bundled frontend. A missing
// file, a file that is not a JSON array of core target paths, or a path outside /modules is an error.
func coreRootTargets(frontend fs.FS) (map[string]bool, error) {
	data, err := fs.ReadFile(frontend, coreRootFile)
	if err != nil {
		return nil, fmt.Errorf("%s: the core targets are missing from the bundled frontend: %w", coreRootFile, err)
	}
	var paths []string
	if err := json.Unmarshal(data, &paths); err != nil || paths == nil {
		return nil, fmt.Errorf("%s: expected a JSON array of core target paths", coreRootFile)
	}
	targets := make(map[string]bool, len(paths))
	for _, target := range paths {
		if !strings.HasPrefix(target, "/modules/") {
			return nil, fmt.Errorf("%s: %q is not a core target path", coreRootFile, target)
		}
		targets[target] = true
	}
	return targets, nil
}

// CoreRootFile is a file that the core root serves to a view: its content and its content type.
type CoreRootFile struct {
	Data        []byte
	ContentType string
}

// CoreRoot returns the file at urlPath of the core root for a view of plugin (docs/spec/plugin-processes.md, rule 4).
// A core target is read from the bundled frontend. Any other path is read from an installed plugin folder only when the
// granted item rule (sok.GrantedFiles) grants it to plugin; the rule reads the installation record at each request.
// found is false for a refused path, and the refusal is written as an error record. err is set when the requester
// is installed but its declarations are malformed, or when a core target or a granted file is missing or unreadable.
func CoreRoot(configDir, plugin, urlPath string, frontend fs.FS) (file CoreRootFile, found bool, err error) {
	targets, err := coreRootTargets(frontend)
	if err != nil {
		return CoreRootFile{}, false, err
	}
	if targets[urlPath] {
		return coreTarget(configDir, plugin, urlPath, frontend)
	}
	plugins, state, err := enabledPlugins(configDir)
	if err != nil {
		return CoreRootFile{}, false, err
	}
	if !slices.ContainsFunc(plugins, func(entry installedPlugin) bool { return entry.id == plugin }) {
		return refuseCoreRoot(urlPath, plugin)
	}
	files := map[string]sok.PluginFiles{}
	for _, entry := range plugins {
		manifestFile := filepath.Join(entry.dir, "plugin.json")
		data, err := os.ReadFile(manifestFile)
		if err != nil {
			return CoreRootFile{}, false, err
		}
		var manifest any
		if err := json.Unmarshal(data, &manifest); err != nil {
			return CoreRootFile{}, false, fmt.Errorf("%s: %w", manifestFile, err)
		}
		files[entry.id] = sok.PluginFiles{Package: entry.pkg, Manifest: manifest}
	}
	granted, err := sok.GrantedFiles(state, files, plugin)
	if err != nil {
		return CoreRootFile{}, false, err
	}
	if !slices.Contains(granted, urlPath) {
		return refuseCoreRoot(urlPath, plugin)
	}
	lookup := InstalledModule
	if strings.HasPrefix(urlPath, SharedPrefix) {
		lookup = InstalledShared
	}
	target, _, exists, err := lookup(configDir, urlPath)
	if err != nil {
		return CoreRootFile{}, false, err
	}
	if !exists {
		return CoreRootFile{}, false, fmt.Errorf("%s is granted to %s, but its file is missing", urlPath, plugin)
	}
	data, err := os.ReadFile(target)
	if err != nil {
		return CoreRootFile{}, false, err
	}
	return CoreRootFile{Data: data, ContentType: coreContentType(urlPath)}, true, nil
}

// coreTarget serves a core target of the view import map to a view of plugin. A page asks for each of its modules while it
// starts, so the request reads the installation record and the manifest of plugin and no manifest of another plugin.
func coreTarget(configDir, plugin, urlPath string, frontend fs.FS) (CoreRootFile, bool, error) {
	state, err := sok.ReadInstalledRecord(configDir)
	if err != nil {
		return CoreRootFile{}, false, err
	}
	entry, installed := state.Plugins[plugin]
	if !installed || !entry.Enabled {
		return refuseCoreRoot(urlPath, plugin)
	}
	if _, err := sok.ReadInstalledManifest(configDir, plugin, entry); err != nil {
		return CoreRootFile{}, false, err
	}
	data, err := fs.ReadFile(frontend, strings.TrimPrefix(urlPath, "/"))
	if err != nil {
		return CoreRootFile{}, false, fmt.Errorf("%s: the core file is missing from the bundled frontend: %w", urlPath, err)
	}
	return CoreRootFile{Data: data, ContentType: coreContentType(urlPath)}, true, nil
}

// CoreRootResolver returns the core root resolver of the configuration folder. The resolver answers each request of a view with
// CoreRoot. An error of CoreRoot is written to the application log, and the request is answered not found. The inputs are data,
// so the resolver is tested without a platform.
func CoreRootResolver(configDir string, frontend fs.FS) platform.CoreRootResolver {
	return func(plugin, urlPath string) ([]byte, string, bool) {
		file, found, err := CoreRoot(configDir, plugin, urlPath, frontend)
		if err != nil {
			LogError("core root", err)
			return nil, "", false
		}
		return file.Data, file.ContentType, found
	}
}

// RegisterCoreRoot registers the core root resolver of the configuration folder with the platform (CoreRootResolver).
func RegisterCoreRoot(system platform.CoreRootHost, configDir string, frontend fs.FS) error {
	return system.SetCoreRoot(CoreRootResolver(configDir, frontend))
}

// refuseCoreRoot writes the refusal of urlPath for plugin as an error record and returns the not found result.
func refuseCoreRoot(urlPath, plugin string) (CoreRootFile, bool, error) {
	LogError("core root", urlPath+" is not granted to "+plugin)
	return CoreRootFile{}, false, nil
}

// coreContentType returns the content type of a core root file by its extension. The table is fixed, so that both hosts
// give a file the same type.
func coreContentType(urlPath string) string {
	switch path.Ext(urlPath) {
	case ".js", ".mjs":
		return "text/javascript"
	case ".json":
		return "application/json"
	case ".css":
		return "text/css"
	case ".html":
		return "text/html"
	case ".svg":
		return "image/svg+xml"
	case ".png":
		return "image/png"
	}
	return "application/octet-stream"
}

// SharedPrefix is the path prefix that serves the shared modules of extension points.
const SharedPrefix = "/shared/"

// InstalledShared returns the file that extends.<point>.modules of the plugin.json of the enabled installed plugin maps
// the specifier of /shared/<plugin id>.<point>/<specifier>.js to. The path ends in .js because the webview of the Tauri
// host takes the MIME type of a module from its path. shared is false for another path. found is false for a path
// without .js, a point that the plugin does not declare, a specifier that the point does not map, a missing file and
// a path outside the package.
func InstalledShared(configDir, urlPath string) (file string, shared, found bool, err error) {
	rest, ok := strings.CutPrefix(urlPath, SharedPrefix)
	if !ok {
		return "", false, false, nil
	}
	key, file, ok := strings.Cut(rest, "/")
	id, point, dotted := strings.Cut(key, ".")
	specifier, module := strings.CutSuffix(file, ".js")
	if !ok || !dotted || !module || specifier == "" {
		return "", true, false, nil
	}
	state, err := sok.ReadInstalledRecord(configDir)
	if err != nil {
		return "", true, false, err
	}
	plugin, installed := state.Plugins[id]
	if !installed || !plugin.Enabled {
		return "", true, false, nil
	}
	dir := filepath.Join(configDir, plugin.Path)
	read, err := sok.ReadInstalledManifest(configDir, id, plugin)
	if err != nil {
		return "", true, false, err
	}
	var manifest struct {
		Extends map[string]struct {
			Modules map[string]string `json:"modules"`
		} `json:"extends"`
	}
	if err := json.Unmarshal(read.Compact, &manifest); err != nil {
		return "", true, false, fmt.Errorf("%s: %w", filepath.Join(dir, "plugin.json"), err)
	}
	target, ok := manifest.Extends[point].Modules[specifier]
	if !ok {
		return "", true, false, nil
	}
	file, found = insidePackage(dir, strings.Split(target, "/"))
	return file, true, found, nil
}

// holdsModule reports whether urlPath is a file under /modules/ of the bundled frontend.
func holdsModule(frontend fs.FS, urlPath string) bool {
	if !strings.HasPrefix(urlPath, "/modules/") {
		return false
	}
	info, err := fs.Stat(frontend, strings.TrimPrefix(urlPath, "/"))
	return err == nil && !info.IsDir()
}

// InstalledAssets is the asset server middleware that serves the installed plugins. The next handler serves other paths.
func InstalledAssets(configDir string, frontend fs.FS) Middleware {
	return func(next http.Handler) http.Handler {
		return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			if r.URL.Path == InstalledPluginsPath {
				w.Header().Set("Content-Type", "application/json")
				w.Header().Set("Cache-Control", "no-store")
				if _, err := w.Write(InstalledPluginsDocument(configDir, diagnosticPlugins)); err != nil {
					LogError(InstalledPluginsPath, err)
				}
				return
			}
			// A file of the frontend reads nothing of the installation, so no plugin replaces it.
			if holdsModule(frontend, r.URL.Path) {
				next.ServeHTTP(w, r)
				return
			}
			lookup := InstalledModule
			if strings.HasPrefix(r.URL.Path, SharedPrefix) {
				lookup = InstalledShared
			}
			file, installed, found, err := lookup(configDir, r.URL.Path)
			if err != nil {
				LogError(r.URL.Path, err)
				http.Error(w, err.Error(), http.StatusInternalServerError)
				return
			}
			if !installed {
				next.ServeHTTP(w, r)
				return
			}
			if !found {
				http.NotFound(w, r)
				return
			}
			data, err := os.ReadFile(file)
			if err != nil {
				LogError(r.URL.Path, err)
				http.Error(w, err.Error(), http.StatusInternalServerError)
				return
			}
			kind := mime.TypeByExtension(filepath.Ext(file))
			if filepath.Ext(file) == ".js" || filepath.Ext(file) == ".mjs" {
				kind = "text/javascript"
			}
			if kind != "" {
				w.Header().Set("Content-Type", kind)
			}
			w.Header().Set("Cache-Control", "no-store")
			if _, err := w.Write(data); err != nil {
				LogError(r.URL.Path, err)
			}
		})
	}
}

// NewInstalledSidecars creates the sidecar channel of a host start with the installed sidecars of configDir. When the
// installation cannot be read, it records the error at the place installed plugins and declares no sidecar, so the host
// starts; /installed-plugins.json carries the same error to the page (docs/spec/sidecars.md#declaration-and-startup). It records
// host.sidecar.path with the folder that the environment of every sidecar puts first on PATH.
func NewInstalledSidecars(configDir string) (*Sidecars, error) {
	declarations, err := InstalledSidecars(configDir)
	if err != nil {
		LogError("installed plugins", err)
		declarations = nil
	}
	sidecars, err := NewSidecars(declarations, configDir)
	if err != nil {
		return nil, err
	}
	// The start records the folder that the environment of every sidecar puts first on PATH (docs/spec/sidecars.md#processes-of-a-surface).
	EmitHost(LevelInfo, "host.sidecar.path", map[string]any{"folder": sidecars.sokFolder, "sok": filepath.Join(sidecars.sokFolder, "sok")})
	// The hook of a session in a tab runs <configDir>/sok, so it runs the sok of this application wherever its bundle lies
	// (docs/spec/sidecars.md#processes-of-a-surface). A link that cannot be written is recorded, and the application starts.
	if configDir != "" {
		system, err := platform.Current()
		if err == nil {
			err = system.ReplaceSymlink(filepath.Join(configDir, "sok"), filepath.Join(sidecars.sokFolder, "sok"))
		}
		if err != nil {
			LogError("sok link", err)
		}
	}
	return sidecars, nil
}

// PluginGrant is one folder grant of a plugin.json: the dependency sidecar that reads the folder, and the global folder setting of
// the plugin that names it (docs/spec/sidecars.md#folder-grant).
type PluginGrant struct {
	Sidecar string
	Setting string
}

// PluginGrants are the folder grants of one enabled plugin. A plugin whose grants are refused has Error, and its grant requests
// fail with it.
type PluginGrants struct {
	Plugin string
	Grants []PluginGrant
	Error  string
}

// InstalledGrants returns the folder grants of the enabled installed plugins that declare grants, in the order of their ids. A grant
// whose sidecar does not declare grant true in its sidecar.json refuses the grants of its plugin when the manifest is read.
func InstalledGrants(configDir string) ([]PluginGrants, error) {
	plugins, state, err := enabledPlugins(configDir)
	if err != nil {
		return nil, err
	}
	var grants []PluginGrants
	for _, plugin := range plugins {
		file := filepath.Join(plugin.dir, "plugin.json")
		data, err := os.ReadFile(file)
		if err != nil {
			return nil, err
		}
		list, err := parsePluginGrants(plugin.id, data)
		if err != nil {
			if errors.Is(err, errManifestJSON) {
				return nil, fmt.Errorf("%s: %w", file, err)
			}
			grants = append(grants, PluginGrants{Plugin: plugin.id, Error: err.Error()})
			continue
		}
		if refusal := grantSidecarRefusal(configDir, state, plugin.id, list); refusal != "" {
			grants = append(grants, PluginGrants{Plugin: plugin.id, Error: refusal})
			continue
		}
		if len(list) > 0 {
			grants = append(grants, PluginGrants{Plugin: plugin.id, Grants: list})
		}
	}
	return grants, nil
}

// grantSidecarRefusal returns the refusal of the first grant whose installed sidecar does not declare grant true in its
// sidecar.json, or "" when every sidecar of the grants serves folder grant requests (docs/spec/sidecars.md#refusals).
func grantSidecarRefusal(configDir string, state *sok.InstalledState, plugin string, grants []PluginGrant) string {
	for _, grant := range grants {
		installed, ok := state.Sidecars[grant.Sidecar]
		if !ok {
			return fmt.Sprintf("plugin %s: grant sidecar %s has no installed version", plugin, grant.Sidecar)
		}
		data, err := os.ReadFile(filepath.Join(configDir, installed.Path, "sidecar.json"))
		var declaration struct {
			Grant json.RawMessage `json:"grant"`
		}
		if err != nil || json.Unmarshal(data, &declaration) != nil {
			return fmt.Sprintf("plugin %s: grant sidecar %s declaration is not readable", plugin, grant.Sidecar)
		}
		if string(declaration.Grant) != "true" {
			return fmt.Sprintf("sidecar %s: does not serve folder grant requests", grant.Sidecar)
		}
	}
	return ""
}

// errManifestJSON marks a plugin.json that does not parse; the other errors of the grants refuse the grants of one plugin.
var errManifestJSON = errors.New("plugin.json does not parse")

// parsePluginGrants checks the grants of the plugin.json of plugin the way the plugin API checks them (checkGrants in
// packages/plugin-api/index.js): each grant holds the sidecar and setting only, names a dependency, names a global folder setting of
// the plugin, and appears once per pair.
func parsePluginGrants(plugin string, data []byte) ([]PluginGrant, error) {
	var manifest struct {
		Dependencies map[string]json.RawMessage `json:"dependencies"`
		Settings     []struct {
			Sections []struct {
				Items []struct {
					Key       string `json:"key"`
					Component string `json:"component"`
					Scope     string `json:"scope"`
				} `json:"items"`
			} `json:"sections"`
		} `json:"settings"`
		Grants json.RawMessage `json:"grants"`
	}
	if err := json.Unmarshal(data, &manifest); err != nil {
		return nil, fmt.Errorf("%w: %v", errManifestJSON, err)
	}
	if manifest.Grants == nil {
		return nil, nil
	}
	// null is not an array of grants: it is refused, as the plugin API refuses it.
	var items []json.RawMessage
	if string(manifest.Grants) == "null" {
		return nil, fmt.Errorf("plugin %s: grants must be an array", plugin)
	}
	if err := json.Unmarshal(manifest.Grants, &items); err != nil {
		return nil, fmt.Errorf("plugin %s: grants must be an array", plugin)
	}
	// The first item of each key, as the plugin API reads the settings.
	global := map[string]bool{}
	for _, page := range manifest.Settings {
		for _, section := range page.Sections {
			for _, item := range section.Items {
				if item.Key == "" {
					continue
				}
				if _, seen := global[item.Key]; !seen {
					global[item.Key] = item.Component == "Folder" && item.Scope == "global"
				}
			}
		}
	}
	var grants []PluginGrant
	seen := map[string]bool{}
	for _, raw := range items {
		var fields map[string]json.RawMessage
		if err := json.Unmarshal(raw, &fields); err != nil || fields == nil {
			return nil, fmt.Errorf("plugin %s: grant must be an object", plugin)
		}
		var keys []string
		for key := range fields {
			keys = append(keys, key)
		}
		slices.Sort(keys)
		for _, key := range keys {
			if key != "sidecar" && key != "setting" {
				return nil, fmt.Errorf("plugin %s grant: unknown field %s", plugin, key)
			}
		}
		var grant PluginGrant
		if raw, ok := fields["sidecar"]; ok {
			if err := json.Unmarshal(raw, &grant.Sidecar); err != nil {
				return nil, fmt.Errorf("plugin %s: grant sidecar is not a name", plugin)
			}
		}
		if raw, ok := fields["setting"]; ok {
			if err := json.Unmarshal(raw, &grant.Setting); err != nil {
				return nil, fmt.Errorf("plugin %s: grant setting is not a name", plugin)
			}
		}
		if _, ok := manifest.Dependencies[grant.Sidecar]; !ok {
			return nil, fmt.Errorf("plugin %s: grant sidecar %s is not a dependency", plugin, grant.Sidecar)
		}
		if !global[grant.Setting] {
			return nil, fmt.Errorf("plugin %s: grant setting %s is not a global folder setting", plugin, grant.Setting)
		}
		pair := grant.Sidecar + "\n" + grant.Setting
		if seen[pair] {
			return nil, fmt.Errorf("plugin %s: grant %s %s is repeated", plugin, grant.Sidecar, grant.Setting)
		}
		seen[pair] = true
		grants = append(grants, grant)
	}
	return grants, nil
}

// InstalledSidecars returns the sidecars that the plugin.json dependencies of the enabled installed plugins specify, together with the folder that the installation recorded.
// A dependency that names the package of an installed plugin is not a sidecar.
func InstalledSidecars(configDir string) ([]SidecarDeclaration, error) {
	plugins, state, err := enabledPlugins(configDir)
	if err != nil {
		return nil, err
	}
	var declarations []SidecarDeclaration
	declaredAt := map[string]int{}
	// The package of an installed plugin is a plugin dependency, so it is not declared as a sidecar.
	seen := map[string]bool{}
	for _, plugin := range state.Plugins {
		name, err := sok.InstalledName(configDir, plugin)
		if err != nil {
			return nil, err
		}
		seen[name] = true
	}
	for _, plugin := range plugins {
		file := filepath.Join(plugin.dir, "plugin.json")
		data, err := os.ReadFile(file)
		if err != nil {
			return nil, err
		}
		var manifest struct {
			Dependencies map[string]string `json:"dependencies"`
		}
		if err := json.Unmarshal(data, &manifest); err != nil {
			return nil, fmt.Errorf("%s: %w", file, err)
		}
		// Reads in the order of names so that both hosts declare the sidecars in the same order.
		for _, name := range slices.Sorted(maps.Keys(manifest.Dependencies)) {
			if seen[name] {
				continue
			}
			// A sidecar that several plugins list is declared once, and each of them is one of its dependents.
			if index, ok := declaredAt[name]; ok {
				declarations[index].Dependents = append(declarations[index].Dependents, plugin.id)
				continue
			}
			declaredAt[name] = len(declarations)
			// A sidecar that the installation cannot read is declared with its error, so the host refuses that sidecar alone
			// (docs/spec/sidecars.md#declaration-and-startup).
			sidecar, ok := state.Sidecars[name]
			if !ok {
				declarations = append(declarations, SidecarDeclaration{Name: name, Error: fmt.Sprintf("%s: sidecar %s has no installed version", file, name), Dependents: []string{plugin.id}})
				continue
			}
			folder := filepath.Join(configDir, sidecar.Path)
			declarationFile := filepath.Join(folder, "sidecar.json")
			declaration, err := os.ReadFile(declarationFile)
			if err != nil {
				// The error of the operating system without the operation and the path that the error names first.
				if pathError := (*fs.PathError)(nil); errors.As(err, &pathError) {
					err = pathError.Err
				}
				declarations = append(declarations, SidecarDeclaration{Name: name, Error: fmt.Sprintf("%s: %v", declarationFile, err), Dependents: []string{plugin.id}})
				continue
			}
			declarations = append(declarations, SidecarDeclaration{Name: name, Folder: folder, Data: declaration, Version: sidecar.Version, Dependents: []string{plugin.id}})
		}
	}
	return declarations, nil
}

// ApplyPluginEventClasses gives the writer the catalogs of the enabled installed plugins, which declare the classes of their
// events, and records each catalog that it cannot use as an error of the place plugin catalog (docs/spec/logging.md#plugin-catalogs).
// The host applies it when it starts and after each change of the installed plugins; the writer keeps the catalog of a plugin that
// a change removed, because a page that loaded the plugin runs its code until it reloads, and it records the catalogs it holds.
func ApplyPluginEventClasses(log *EventLog, configDir string) {
	catalogs, errs := sok.PluginCatalogs(configDir)
	log.AddPluginCatalogs(catalogs)
	for _, err := range errs {
		LogError("plugin catalog", err)
	}
}

// viewImportsFile is the view import map of the bundled frontend. The staging tool writes it from VIEW_IMPORTS of
// @soksak/plugin-api (VIEW_IMPORTS_FILE), so the host holds no copy of the map.
const viewImportsFile = "view-imports.json"

// ViewImportMapText returns the text of the view import map of the application: view-imports.json of the bundled frontend. A
// missing file and a file that is not UTF-8 are errors; the error of the second names the first byte that is not UTF-8.
func ViewImportMapText(frontend fs.FS) (string, error) {
	data, err := fs.ReadFile(frontend, viewImportsFile)
	if err != nil {
		return "", fmt.Errorf("%s: the view import map is missing from the bundled frontend: %w", viewImportsFile, err)
	}
	for at := 0; at < len(data); {
		r, size := utf8.DecodeRune(data[at:])
		if r == utf8.RuneError && size <= 1 {
			return "", fmt.Errorf("%s: the view import map is not UTF-8 at byte %d", viewImportsFile, at)
		}
		at += size
	}
	return string(data), nil
}

// RegisterViewImportMap sets the view import map of the application from ViewImportMapText. The native view handler inserts the
// map into each view page (docs/spec/plugin-processes.md, rule 4). A missing file is an error.
func RegisterViewImportMap(system platform.CoreRootHost, frontend fs.FS) error {
	text, err := ViewImportMapText(frontend)
	if err != nil {
		return err
	}
	return system.SetViewImportMap(text)
}
