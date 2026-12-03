package workbench

import (
	"slices"
	"testing"
)

// TestInstallsLabelMatchesWebsInstallsLabel checks the count of installs in the form of web's installsLabel: the plain count below 1000,
// one decimal below 10000, and none from 10000 on (docs/spec/settings.md#browse).
func TestInstallsLabelMatchesWebsInstallsLabel(t *testing.T) {
	cases := map[int64]string{0: "0", 999: "999", 1000: "1.0k", 1500: "1.5k", 9999: "10.0k", 10000: "10k", 12345: "12k"}
	for count, want := range cases {
		if got := installsLabel(count); got != want {
			t.Fatalf("installsLabel(%d) = %q, want %q", count, got, want)
		}
	}
}

// TestUninstalledPluginShowsInstallsBetweenMakerAndUpdate checks the info rows of an uninstalled plugin in the order of the design
// (docs/design/settings-projects-plugins.html, pluginPreviewC), with the count of installs of the registry entry.
func TestUninstalledPluginShowsInstallsBetweenMakerAndUpdate(t *testing.T) {
	_, shell := browseShell(t, 1, func(map[string]any) {})
	maker := "soksak"
	item := PluginRow{ID: "probe", Name: "probe", Maker: &maker, installs: 1500}
	rows := shell.registryInfo(item)
	names := make([]string, 0, len(rows))
	for _, row := range rows {
		names = append(names, row.name)
	}
	if want := []string{"분류", "만든 이", "설치 수", "업데이트"}; !slices.Equal(names, want) {
		t.Fatalf("the info rows are %v, want %v", names, want)
	}
	if got := rows[2].description; got != "1.5k" {
		t.Fatalf("the 설치 수 row shows %q, want 1.5k", got)
	}
}
