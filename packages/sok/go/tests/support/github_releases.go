package support

// Serves the releases list of the GitHub API from a local HTTP server, so that a registry build reads download counts of
// test releases without the network (docs/spec/registry.md#build). The server lists one release for each plugin release
// file that the plugins of a registry folder name, with the count FixtureDownloads, and the address is set in the
// environment variable SOK_GITHUB_API for the test. The server reads the folder on each request, so the folder may be
// written after the call. The counts are test data.

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"sort"
	"testing"
)

// FixtureDownloads is the download count that each plugin release file of a fixture registry has.
const FixtureDownloads = 7

// ServeGitHubReleases sets SOK_GITHUB_API to a server that lists the plugin release files of the registry folder dir.
func ServeGitHubReleases(t *testing.T, dir string) {
	t.Helper()
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Query().Get("page") != "1" {
			w.Write([]byte("[]"))
			return
		}
		body, err := releasesOf(dir)
		if err != nil {
			http.Error(w, err.Error(), http.StatusInternalServerError)
			return
		}
		w.Write(body)
	}))
	t.Cleanup(server.Close)
	t.Setenv("SOK_GITHUB_API", server.URL)
}

// releasesOf returns the releases list of the GitHub API that holds one release with an asset for each plugin release file
// of the folder dir.
func releasesOf(dir string) ([]byte, error) {
	files, err := filepath.Glob(filepath.Join(dir, "plugins", "*.json"))
	if err != nil {
		return nil, err
	}
	names := map[string]bool{}
	for _, file := range files {
		data, err := os.ReadFile(file)
		if err != nil {
			return nil, err
		}
		var entry struct {
			Versions []struct {
				Release struct {
					URL string `json:"url"`
				} `json:"release"`
			} `json:"versions"`
		}
		if err := json.Unmarshal(data, &entry); err != nil {
			return nil, err
		}
		for _, version := range entry.Versions {
			names[filepath.Base(version.Release.URL)] = true
		}
	}
	sorted := make([]string, 0, len(names))
	for name := range names {
		sorted = append(sorted, name)
	}
	sort.Strings(sorted)
	assets := make([]map[string]any, 0, len(sorted))
	for _, name := range sorted {
		assets = append(assets, map[string]any{"name": name, "download_count": FixtureDownloads})
	}
	return json.Marshal([]map[string]any{{"assets": assets}})
}
