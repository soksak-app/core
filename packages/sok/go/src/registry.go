package sok

// Checks a registry folder and writes index.json (docs/spec/cli.md). index.json is replaced in one step only when every
// check passes.

import (
	"archive/tar"
	"bytes"
	"compress/gzip"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"maps"
	"net/http"
	"net/url"
	"os"
	"path"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"

	semver "github.com/Masterminds/semver/v3"
)

// readEntries reads the *.json files of one registry folder in name order, checks each entry and checks that the file
// name matches the entry.
func readEntries(dir, kind string, validate func(any) error, fileName func(map[string]any) (string, error)) ([]any, error) {
	names, err := filepath.Glob(filepath.Join(dir, kind, "*.json"))
	if err != nil {
		return nil, err
	}
	slices.Sort(names)
	entries := []any{}
	for _, path := range names {
		value, err := readJSONFile(filepath.Dir(path), filepath.Base(path))
		if err != nil {
			return nil, err
		}
		if err := validate(value); err != nil {
			return nil, fmt.Errorf("%s/%s: %w", kind, filepath.Base(path), err)
		}
		want, err := fileName(value.(map[string]any))
		if err != nil {
			return nil, err
		}
		if filepath.Base(path) != want+".json" {
			return nil, fmt.Errorf("%s/%s holds %s; its file name must be %s.json", kind, filepath.Base(path), want, want)
		}
		entries = append(entries, value)
	}
	return entries, nil
}

// packageRoot is the folder of every entry of a plugin or sidecar release, the layout that `npm pack` writes
// (docs/spec/installation.md#plugin-release).
const packageRoot = "package/"

// binarySegment is the path segment that the binary store of a page reserves. The host answers that path before it
// looks up a file, so a plugin release cannot hold a file under it (docs/spec/native-surfaces.md).
const binarySegment = ".binary"

// manifestModules are the modules that plugin.json loads and their names: the surface module, the page of a view
// composition, the page of each dialog, in the sorted order of the dialog names, the page of the service, the page of each
// tab overlay, and the spec files of ui.
func manifestModules(manifest map[string]any) [][2]string {
	var modules [][2]string
	add := func(what string, value any) {
		if module, ok := value.(string); ok {
			modules = append(modules, [2]string{what, module})
		}
	}
	if surface, ok := manifest["surface"].(map[string]any); ok {
		add("surface module", surface["module"])
		if composition, ok := surface["composition"].(map[string]any); ok && composition["kind"] == "view" {
			add("view page", composition["page"])
		}
	}
	if dialogs, ok := manifest["dialogs"].(map[string]any); ok {
		for _, name := range sortedKeys(dialogs) {
			if dialog, ok := dialogs[name].(map[string]any); ok {
				add("dialog page", dialog["page"])
			}
		}
	}
	if service, ok := manifest["service"].(map[string]any); ok {
		add("service page", service["page"])
	}
	if overlays, ok := manifest["tabOverlays"].([]any); ok {
		for _, raw := range overlays {
			if overlay, ok := raw.(map[string]any); ok {
				if composition, ok := overlay["composition"].(map[string]any); ok {
					add("tab overlay page", composition["page"])
				}
			}
		}
	}
	// The spec files of ui, in the sorted order of the surface names, then the components (docs/spec/plugin-ui.md#declaration).
	if ui, ok := manifest["ui"].(map[string]any); ok {
		if surfaces, ok := ui["surfaces"].(map[string]any); ok {
			for _, name := range sortedKeys(surfaces) {
				if surface, ok := surfaces[name].(map[string]any); ok {
					add("ui spec", surface["spec"])
				}
			}
		}
		add("ui components", ui["components"])
	}
	return modules
}

// releasePaths are the paths of the files of a release under packageRoot, without that folder. extract refuses an entry
// outside it.
func releasePaths(data []byte) (map[string]bool, error) {
	zipped, err := gzip.NewReader(bytes.NewReader(data))
	if err != nil {
		return nil, err
	}
	reader := tar.NewReader(zipped)
	paths := map[string]bool{}
	for {
		header, err := reader.Next()
		if err == io.EOF {
			return paths, nil
		}
		if err != nil {
			return nil, err
		}
		if name, ok := strings.CutPrefix(header.Name, packageRoot); ok {
			paths[name] = true
		}
	}
}

// checkReleaseModules checks the files of a plugin release against its plugin.json: no file is under a binarySegment
// folder, and every module that plugin.json loads is a file of the release.
func checkReleaseModules(data []byte, manifest map[string]any) error {
	paths, err := releasePaths(data)
	if err != nil {
		return err
	}
	names := slices.Sorted(maps.Keys(paths))
	for _, name := range names {
		if slices.Contains(strings.Split(name, "/"), binarySegment) {
			return fmt.Errorf("plugin release holds %s: the %s path is reserved for the binary store", name, binarySegment)
		}
	}
	for _, module := range manifestModules(manifest) {
		if !paths[module[1]] {
			return fmt.Errorf("plugin.json: %s %s is not in the release", module[0], module[1])
		}
	}
	return nil
}

// CheckDeclaredExecutable refuses a declared executable path of sidecar.json whose last segment ends with .exe in any letter
// case: the path names the program without the extension of Windows, which the file of the path on Windows adds
// (docs/spec/sidecars.md#executable-file). field is the member of sidecar.json that holds the path.
func CheckDeclaredExecutable(field, path string) error {
	if strings.HasSuffix(strings.ToLower(path), ".exe") {
		return fmt.Errorf("%s %s names the extension .exe, which Windows adds", field, path)
	}
	return nil
}

// releaseExecutable is the file of a declared executable path in a release of platform: the path with .exe in a release of
// Windows, and the path itself otherwise (docs/spec/sidecars.md#executable-file).
func releaseExecutable(path, platform string) string {
	if strings.HasPrefix(platform, "windows-") {
		return path + ".exe"
	}
	return path
}

// checkSidecarRelease checks the files of a sidecar release of platform against its sidecar.json: no declared executable path
// names the extension .exe, and the files of the executable and the replay executable that it names are files of the release
// (docs/spec/installation.md#sidecar-release).
func checkSidecarRelease(data []byte, platform string) error {
	files, err := releaseFiles(data, "sidecar.json")
	if err != nil {
		return err
	}
	var declaration struct {
		Executable any `json:"executable"`
		Replay     *struct {
			Executable any `json:"executable"`
		} `json:"replay"`
		Helpers []struct {
			Executable any `json:"executable"`
		} `json:"helpers"`
	}
	if err := json.Unmarshal(files["sidecar.json"], &declaration); err != nil {
		return fmt.Errorf("sidecar.json is not valid JSON: %w", err)
	}
	paths, err := releasePaths(data)
	if err != nil {
		return err
	}
	declared := [][2]any{{"executable", declaration.Executable}}
	if declaration.Replay != nil {
		declared = append(declared, [2]any{"replay.executable", declaration.Replay.Executable})
	}
	for index, helper := range declaration.Helpers {
		if path, ok := helper.Executable.(string); ok {
			if err := CheckDeclaredExecutable(fmt.Sprintf("helpers[%d].executable", index), path); err != nil {
				return fmt.Errorf("sidecar.json: %w", err)
			}
		}
	}
	for _, item := range declared {
		path, ok := item[1].(string)
		if !ok {
			return fmt.Errorf("sidecar.json: %s must be a path", item[0])
		}
		if err := CheckDeclaredExecutable(item[0].(string), path); err != nil {
			return fmt.Errorf("sidecar.json: %w", err)
		}
		if file := releaseExecutable(path, platform); !paths[file] {
			return fmt.Errorf("sidecar.json: %s %s is not in the release", item[0], file)
		}
	}
	return nil
}

// releaseFiles reads the content of the files of a release that are listed in names, each from `package/<name>`.
func releaseFiles(data []byte, names ...string) (map[string][]byte, error) {
	zipped, err := gzip.NewReader(bytes.NewReader(data))
	if err != nil {
		return nil, err
	}
	reader := tar.NewReader(zipped)
	found := map[string][]byte{}
	for {
		header, err := reader.Next()
		if err == io.EOF {
			break
		}
		if err != nil {
			return nil, err
		}
		name, ok := strings.CutPrefix(header.Name, packageRoot)
		if ok && slices.Contains(names, name) {
			if found[name], err = io.ReadAll(reader); err != nil {
				return nil, err
			}
		}
	}
	for _, name := range names {
		if found[name] == nil {
			return nil, fmt.Errorf("the release holds no %s", name)
		}
	}
	return found, nil
}

// readRelease reads the body at the release address and compares its sha256.
func readRelease(where string, release Release) ([]byte, error) {
	data, err := DefaultFetcher.Read(release.URL, DefaultFetcher.Release)
	if err != nil {
		return nil, fmt.Errorf("%s: %w", where, err)
	}
	// For file: the error names the path, and for https: it names the URL.
	shown := release.URL
	if path, err := FilePath(release.URL); err == nil {
		shown = path
	}
	sum := sha256.Sum256(data)
	if got := hex.EncodeToString(sum[:]); got != release.SHA256 {
		return nil, fmt.Errorf("%s: %s has sha256 %s, the entry says %s", where, shown, got, release.SHA256)
	}
	return data, nil
}

// checkPluginRelease checks that a plugin release holds the plugin.json id and the package.json of its entry, that the
// sidecar dependencies of plugin.json equal the sidecars of the entry, and that a listed version satisfies the range of
// each plugin dependency.
func checkPluginRelease(index *Index, plugin *RegistryPlugin, version *PluginVersion) error {
	where := "plugin " + plugin.ID + " " + version.Version + " package"
	data, err := readRelease(where, version.Release)
	if err != nil {
		return err
	}
	files, err := releaseFiles(data, "package.json", "plugin.json")
	if err != nil {
		return fmt.Errorf("%s: %w", where, err)
	}
	manifest, err := DecodeJSON(files["plugin.json"])
	if err != nil {
		return fmt.Errorf("%s: plugin.json is not valid JSON: %w", where, err)
	}
	if m, ok := manifest.(map[string]any); !ok || m["id"] != plugin.ID {
		return fmt.Errorf("%s: plugin.json id is not %s", where, plugin.ID)
	}
	value, err := DecodeJSON(files["package.json"])
	if err != nil {
		return fmt.Errorf("%s: package.json is not valid JSON: %w", where, err)
	}
	if err := ValidatePackageJSON(value); err != nil {
		return fmt.Errorf("%s: %w", where, err)
	}
	pkg := value.(map[string]any)
	engines := pkg["engines"].(map[string]any)
	for _, field := range [][3]string{
		{"name", pkg["name"].(string), plugin.Package},
		{"version", pkg["version"].(string), version.Version},
		{"engines.soksak", engines["soksak"].(string), version.Engines.Soksak},
	} {
		if field[1] != field[2] {
			return fmt.Errorf("%s: package.json %s is %s, the entry says %s", where, field[0], field[1], field[2])
		}
	}
	dependencies, err := ManifestDependencies(manifest.(map[string]any))
	if err != nil {
		return fmt.Errorf("%s: %w", where, err)
	}
	plugins, sidecars, err := ClassifyDependencies(index, plugin.ID, version.Version, dependencies)
	if err != nil {
		return err
	}
	if !maps.Equal(sidecars, version.Sidecars) {
		return fmt.Errorf("%s: plugin.json dependencies %s differ from the entry %s", where, quote(sidecars), quote(version.Sidecars))
	}
	version.Plugins = plugins
	newest, err := newestVersion(plugin)
	if err != nil {
		return err
	}
	if version.Version == newest.Version {
		if err := indexedManifestFields(plugin, manifest.(map[string]any), where); err != nil {
			return err
		}
	}
	return checkPluginDependencies(index, plugin, version)
}

// newestVersion returns the version of the plugin entry with the highest version number. A version that is not x.y.z is refused,
// not skipped, so the newest version is the one that the plugin lists (the Rust registry refuses it the same way).
func newestVersion(plugin *RegistryPlugin) (*PluginVersion, error) {
	var newest *PluginVersion
	var best *semver.Version
	for i := range plugin.Versions {
		parsed, err := ParseVersion(plugin.Versions[i].Version)
		if err != nil {
			return nil, fmt.Errorf("plugin %s version %s is not semver x.y.z: %w", plugin.ID, plugin.Versions[i].Version, err)
		}
		if best == nil || parsed.GreaterThan(best) {
			best = parsed
			newest = &plugin.Versions[i]
		}
	}
	if newest == nil {
		return nil, fmt.Errorf("plugin %s has no version", plugin.ID)
	}
	return newest, nil
}

// indexedManifestFields sets maker and categories of the plugin entry from the plugin.json of its newest version. maker is
// required and 1 to 100 characters; categories is optional and holds the plugin categories of core, and it is empty when
// plugin.json has none (docs/spec/registry.md#build).
func indexedManifestFields(plugin *RegistryPlugin, manifest map[string]any, where string) error {
	maker, ok := text(manifest["maker"])
	if !ok && manifest["maker"] == nil {
		return fmt.Errorf("%s: plugin.json maker is required", where)
	}
	if !ok || utf8.RuneCountInString(maker) < 1 || utf8.RuneCountInString(maker) > 100 {
		return fmt.Errorf("%s: plugin.json maker must be 1 to 100 characters", where)
	}
	categories := []string{}
	if raw, has := manifest["categories"]; has {
		names, err := checkCategoryList(where+" plugin.json", "categories", raw, nil)
		if err != nil {
			return err
		}
		categories = names
	}
	plugin.Maker = maker
	plugin.Categories = categories
	return nil
}

// checkPluginDependencies judges the plugin dependencies that a plugin version records in the index: each names a listed
// plugin, and a listed version of that plugin satisfies its range. A read version and a carried version are judged alike,
// so a carried version whose dependency has no listed version fails the build.
func checkPluginDependencies(index *Index, plugin *RegistryPlugin, version *PluginVersion) error {
	for _, name := range sortedNames(version.Plugins) {
		i := slices.IndexFunc(index.Plugins, func(entry RegistryPlugin) bool { return entry.Package == name })
		if i < 0 {
			return fmt.Errorf("%s %s: dependency %s is neither a plugin nor a sidecar of the registry", plugin.ID, version.Version, name)
		}
		rng := version.Plugins[name]
		if !slices.ContainsFunc(index.Plugins[i].Versions, func(candidate PluginVersion) bool { return Satisfies(candidate.Version, rng) }) {
			return fmt.Errorf("%s %s: plugin dependency %s %s is satisfied by no listed version", plugin.ID, version.Version, name, rng)
		}
	}
	return nil
}

// readPreviousIndex reads the index that a previous publication wrote from location and checks it as a registry index.
// A failure names location, and the caller writes nothing.
func readPreviousIndex(location string) (*Index, error) {
	data, err := DefaultFetcher.ReadIndex(location)
	if err != nil {
		return nil, fmt.Errorf("previous index: %w", err)
	}
	value, err := DecodeJSON(data)
	if err != nil {
		return nil, fmt.Errorf("previous index %s is not valid JSON: %w", location, err)
	}
	index, err := ValidateRegistryIndex(value)
	if err != nil {
		return nil, fmt.Errorf("previous index %s: %w", location, err)
	}
	return index, nil
}

// previousPlugin returns the plugin entry of the previous index with the identifier, or nil.
func previousPlugin(previous *Index, id string) *RegistryPlugin {
	if previous == nil {
		return nil
	}
	i := slices.IndexFunc(previous.Plugins, func(entry RegistryPlugin) bool { return entry.ID == id })
	if i < 0 {
		return nil
	}
	return &previous.Plugins[i]
}

// listedPlugin returns the version of the previous index that has the same plugin identity and version record as version,
// or nil when the previous index does not list it. Such a release keeps the hash that the previous build checked, and
// its recorded plugin dependencies are carried with it.
func listedPlugin(previous *Index, plugin *RegistryPlugin, version *PluginVersion) *PluginVersion {
	if previous == nil {
		return nil
	}
	i := slices.IndexFunc(previous.Plugins, func(entry RegistryPlugin) bool { return entry.ID == plugin.ID })
	if i < 0 {
		return nil
	}
	old := &previous.Plugins[i]
	if old.Package != plugin.Package || old.Name != plugin.Name || old.Repository != plugin.Repository {
		return nil
	}
	j := slices.IndexFunc(old.Versions, func(candidate PluginVersion) bool { return candidate.Version == version.Version })
	if j < 0 {
		return nil
	}
	listed := &old.Versions[j]
	if listed.Release != version.Release || listed.Engines != version.Engines || !maps.Equal(listed.Sidecars, version.Sidecars) {
		return nil
	}
	return listed
}

// carriedSidecar reports whether the previous index lists the release of one platform of the sidecar version with the
// same identity, version and protocol.
func carriedSidecar(previous *Index, sidecar *RegistrySidecar, version *SidecarVersion, platform string, release Release) bool {
	if previous == nil {
		return false
	}
	i := slices.IndexFunc(previous.Sidecars, func(entry RegistrySidecar) bool { return entry.Name == sidecar.Name })
	if i < 0 || previous.Sidecars[i].Repository != sidecar.Repository {
		return false
	}
	j := slices.IndexFunc(previous.Sidecars[i].Versions, func(candidate SidecarVersion) bool { return candidate.Version == version.Version })
	if j < 0 {
		return false
	}
	listed := previous.Sidecars[i].Versions[j]
	listedRelease, ok := listed.Releases[platform]
	return ok && listed.Protocol == version.Protocol && listedRelease == release
}

// carriedCore reports whether the previous index lists the release of one key of the core version.
func carriedCore(previous *Index, version *CoreRelease, key string, release Release) bool {
	if previous == nil || previous.Core == nil {
		return false
	}
	j := slices.IndexFunc(previous.Core.Versions, func(candidate CoreRelease) bool { return candidate.Version == version.Version })
	if j < 0 {
		return false
	}
	listed, ok := previous.Core.Versions[j].Releases[key]
	return ok && listed == release
}

// BuildRegistry checks the registry folder, writes index.json and returns its path and the counts of its entries and of
// the releases that it read and carried. A nil previous index is a first build that reads every release
// (docs/spec/registry.md#build).
func BuildRegistry(dir string, previous *Index) (map[string]any, error) {
	plugins, err := readEntries(dir, "plugins", ValidateRegistryPlugin, func(m map[string]any) (string, error) { return m["id"].(string), nil })
	if err != nil {
		return nil, err
	}
	sidecars, err := readEntries(dir, "sidecars", ValidateRegistrySidecar, func(m map[string]any) (string, error) { return SidecarFileName(m["name"].(string)) })
	if err != nil {
		return nil, err
	}
	packs, err := readEntries(dir, "packs", ValidateRegistryPack, func(m map[string]any) (string, error) { return m["name"].(string), nil })
	if err != nil {
		return nil, err
	}
	revoked, err := readJSONFile(dir, "revoked.json")
	if err != nil {
		return nil, err
	}
	// Each version records its plugin dependencies in the index, which an entry does not hold. The record is set below,
	// after the index is read: a carried version takes the record of the previous index, and a read version takes the
	// dependencies of its plugin.json. The placeholder only satisfies the index validation.
	for _, entry := range plugins {
		for _, raw := range entry.(map[string]any)["versions"].([]any) {
			raw.(map[string]any)["plugins"] = map[string]any{}
		}
		// maker, categories and updated are set below from the plugin.json of the newest version or the previous index, and
		// installs is read from the GitHub API after the versions are checked; the placeholders only satisfy the index
		// validation.
		entry.(map[string]any)["maker"] = "placeholder"
		entry.(map[string]any)["categories"] = []any{}
		entry.(map[string]any)["updated"] = "1970-01-01"
		entry.(map[string]any)["installs"] = json.Number("0")
	}
	root := map[string]any{"format": json.Number(strconv.Itoa(RegistryIndexFormat)), "plugins": plugins, "sidecars": sidecars, "packs": packs, "revoked": revoked}
	// A registry without core.json lists no core release.
	if _, err := os.Stat(filepath.Join(dir, "core.json")); err == nil {
		if root["core"], err = readJSONFile(dir, "core.json"); err != nil {
			return nil, err
		}
	} else if !errors.Is(err, fs.ErrNotExist) {
		return nil, err
	}
	index, err := ValidateRegistryIndex(root)
	if err != nil {
		return nil, err
	}
	// The order of file names differs from the order of @scope names, so the list is sorted again by id and name.
	slices.SortFunc(index.Plugins, func(a, b RegistryPlugin) int { return strings.Compare(a.ID, b.ID) })
	slices.SortFunc(index.Sidecars, func(a, b RegistrySidecar) int { return strings.Compare(a.Name, b.Name) })
	slices.SortFunc(index.Packs, func(a, b RegistryPack) int { return strings.Compare(a.Name, b.Name) })
	read, carried := 0, 0
	today := time.Now().UTC().Format("2006-01-02")
	for i := range index.Plugins {
		plugin := &index.Plugins[i]
		// A newest version that the previous index lists keeps the fields of that index; one that is read takes maker and
		// categories from its plugin.json (checkPluginRelease) and is dated by this build.
		newest, err := newestVersion(plugin)
		if err != nil {
			return nil, err
		}
		if old := previousPlugin(previous, plugin.ID); old != nil && listedPlugin(previous, plugin, newest) != nil {
			plugin.Maker, plugin.Categories, plugin.Updated = old.Maker, old.Categories, old.Updated
		} else {
			plugin.Updated = today
		}
		for j := range plugin.Versions {
			version := &plugin.Versions[j]
			if listed := listedPlugin(previous, plugin, version); listed != nil {
				carried++
				version.Plugins = listed.Plugins
				if err := checkPluginDependencies(index, plugin, version); err != nil {
					return nil, err
				}
				continue
			}
			read++
			if err := checkPluginRelease(index, plugin, version); err != nil {
				return nil, err
			}
		}
	}
	for i := range index.Plugins {
		plugin := &index.Plugins[i]
		installs, err := readInstalls(plugin)
		if err != nil {
			return nil, fmt.Errorf("plugin %s: installs: %w", plugin.ID, err)
		}
		plugin.Installs = installs
	}
	for i := range index.Sidecars {
		sidecar := &index.Sidecars[i]
		for j := range sidecar.Versions {
			version := &sidecar.Versions[j]
			for _, platform := range slices.Sorted(maps.Keys(version.Releases)) {
				release := version.Releases[platform]
				if carriedSidecar(previous, sidecar, version, platform, release) {
					carried++
					continue
				}
				read++
				if _, err := readRelease("sidecar "+sidecar.Name+" "+version.Version+" "+platform, release); err != nil {
					return nil, err
				}
			}
		}
	}
	cores := 0
	if index.Core != nil {
		slices.SortFunc(index.Core.Versions, func(a, b CoreRelease) int { return strings.Compare(a.Version, b.Version) })
		for i := range index.Core.Versions {
			version := &index.Core.Versions[i]
			cores++
			for _, key := range slices.Sorted(maps.Keys(version.Releases)) {
				release := version.Releases[key]
				if carriedCore(previous, version, key, release) {
					carried++
					continue
				}
				read++
				if _, err := readRelease("core "+version.Version+" "+key, release); err != nil {
					return nil, err
				}
			}
		}
	}
	var out bytes.Buffer
	if err := printJSON(&out, index); err != nil {
		return nil, err
	}
	path, err := filepath.Abs(filepath.Join(dir, "index.json"))
	if err != nil {
		return nil, err
	}
	if err := replaceFile(path, out.Bytes()); err != nil {
		return nil, err
	}
	return map[string]any{"index": path, "plugins": len(index.Plugins), "sidecars": len(index.Sidecars), "packs": len(index.Packs), "core": cores, "read": read, "carried": carried}, nil
}

// githubAPIDefault is the base address of the GitHub API that a registry build reads download counts from. The environment
// variable SOK_GITHUB_API replaces it: the tests read a local server, and the file of the spec states that its counts are
// test data.
const githubAPIDefault = "https://api.github.com"

// maxReleasePages bounds the pages of the releases of one repository that a registry build reads.
const maxReleasePages = 100

// readInstalls returns the installs of a plugin: the sum of the download counts that GitHub reports for the file that each
// listed version names by its release url, in the releases of the repository of the plugin (docs/spec/registry.md#build).
func readInstalls(plugin *RegistryPlugin) (int64, error) {
	owner, repo, err := githubRepository(plugin.Repository)
	if err != nil {
		return 0, err
	}
	base, ok := os.LookupEnv("SOK_GITHUB_API")
	if !ok {
		base = githubAPIDefault
	}
	listing, err := releaseDownloads(base, owner, repo, os.Getenv("GITHUB_TOKEN"))
	if err != nil {
		return 0, err
	}
	var total int64
	for _, version := range plugin.Versions {
		name := path.Base(version.Release.URL)
		count, ok := listing.counts[name]
		if !ok {
			// The cause names the read and what it listed, so a reader sees which address answered and with how much.
			return 0, fmt.Errorf("no release of %s holds %s: %s listed %d releases with %d files", plugin.Repository, name,
				listing.address, listing.releases, len(listing.counts))
		}
		total += count
	}
	return total, nil
}

// githubRepository returns the owner and the repository of an address of the form https://github.com/<owner>/<repo>.
func githubRepository(address string) (string, string, error) {
	parsed, err := url.Parse(address)
	if err != nil || parsed.Scheme != "https" || parsed.Host != "github.com" {
		return "", "", fmt.Errorf("repository %s is not https://github.com/<owner>/<repo>", address)
	}
	owner, repo, ok := strings.Cut(strings.TrimPrefix(parsed.Path, "/"), "/")
	if !ok || owner == "" || repo == "" || strings.Contains(repo, "/") {
		return "", "", fmt.Errorf("repository %s is not https://github.com/<owner>/<repo>", address)
	}
	return owner, repo, nil
}

// releaseListing is what the releases list of a repository held: the address read without its page query, the number of
// releases, and the download count of each file.
type releaseListing struct {
	address  string
	releases int
	counts   map[string]int64
}

// releaseDownloads returns the download count of each file that the releases of a repository hold. It reads the releases
// list of the GitHub API page by page until a page is empty, and fails on any response that is not a list of releases; each
// failure names the address that it read.
func releaseDownloads(base, owner, repo, token string) (releaseListing, error) {
	client := &http.Client{Timeout: 60 * time.Second}
	listing := releaseListing{address: fmt.Sprintf("%s/repos/%s/%s/releases", strings.TrimSuffix(base, "/"), owner, repo), counts: map[string]int64{}}
	for page := 1; page <= maxReleasePages; page++ {
		address := fmt.Sprintf("%s?per_page=100&page=%d", listing.address, page)
		request, err := http.NewRequest(http.MethodGet, address, nil)
		if err != nil {
			return releaseListing{}, err
		}
		request.Header.Set("Accept", "application/vnd.github+json")
		request.Header.Set("User-Agent", "sok")
		if token != "" {
			request.Header.Set("Authorization", "Bearer "+token)
		}
		response, err := client.Do(request)
		if err != nil {
			return releaseListing{}, fmt.Errorf("%s: the request failed: %w", address, err)
		}
		body, err := io.ReadAll(response.Body)
		response.Body.Close()
		if err != nil {
			return releaseListing{}, fmt.Errorf("%s: the response could not be read: %w", address, err)
		}
		if response.StatusCode != http.StatusOK {
			return releaseListing{}, fmt.Errorf("%s answered %d", address, response.StatusCode)
		}
		var releases []struct {
			Assets []struct {
				Name          string `json:"name"`
				DownloadCount int64  `json:"download_count"`
			} `json:"assets"`
		}
		if err := json.Unmarshal(body, &releases); err != nil {
			return releaseListing{}, fmt.Errorf("%s: the releases response is not a JSON list of releases: %w", address, err)
		}
		if len(releases) == 0 {
			return listing, nil
		}
		listing.releases += len(releases)
		for _, release := range releases {
			for _, asset := range release.Assets {
				listing.counts[asset.Name] += asset.DownloadCount
			}
		}
	}
	return releaseListing{}, fmt.Errorf("the releases of %s run past %d pages", listing.address, maxReleasePages)
}

// runRegistry runs `sok registry build <directory>`.
func runRegistry(a arguments, stdout io.Writer) error {
	action, err := a.positional(1, "registry action")
	if err != nil {
		return err
	}
	if action != "build" {
		return usage("unknown command: registry %s", action)
	}
	dir, err := a.positional(2, "directory")
	if err != nil {
		return err
	}
	if len(a.positionals) > 3 {
		return usage("unexpected argument %s", a.positionals[3])
	}
	var previous *Index
	if location, given := a.values["previous"]; given {
		if previous, err = readPreviousIndex(location); err != nil {
			return err
		}
	}
	result, err := BuildRegistry(dir, previous)
	if err != nil {
		return err
	}
	return printJSON(stdout, result)
}
