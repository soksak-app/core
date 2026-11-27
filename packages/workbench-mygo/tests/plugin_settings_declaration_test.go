package workbench_test

import (
	"encoding/json"
	"fmt"
	"strings"
	"testing"

	host "github.com/soksak-app/core/packages/host/go/src"
	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// declarationPage is a settings page of plugin.json with one section of the items (docs/spec/settings.md#declarations).
func declarationPage(items string) string {
	return `,"settings":[{"id":"main","label":"Main","description":"Sample page.","sections":[{"id":"s","label":"S","description":"Sample section.","items":[` +
		items + `]}]}]`
}

// The settings pages of a plugin register each item with a key under the plugin id, with the value form of its component; an item with
// a source holds no setting (docs/spec/plugins.md#settings-declarations).
func TestTheSettingsPagesOfAPluginRegisterEachItemWithAKey(t *testing.T) {
	document := `{"plugins":[` + categoryPlugin("decl", declarationPage(
		`{"component":"Toggle","label":"Auto","key":"auto","default":false},`+
			`{"component":"Segmented","label":"Mode","key":"mode","default":"a","values":[{"value":"a","label":"A"},{"value":"b","label":"B"}]},`+
			`{"component":"Slider","label":"Gap","key":"gap","default":4,"min":0,"max":10,"step":1,"unit":"px"},`+
			`{"component":"Text","label":"Name","key":"name","kind":"text","default":"x","maxLength":8},`+
			`{"component":"Badge","label":"State","source":"decl.state"}`)) + `]}`
	f := categoryShell(t, enabledPlugins("decl"), document)
	var status struct {
		Values map[string]any `json:"values"`
	}
	if err := json.Unmarshal([]byte(f.status("core.settings")), &status); err != nil {
		t.Fatal(err)
	}
	var got []string
	for key, value := range status.Values {
		if strings.HasPrefix(key, "decl.") && !strings.HasSuffix(key, ".order") {
			got = append(got, fmt.Sprintf("%s=%v", key, value))
		}
	}
	for _, want := range []string{"decl.auto=false", "decl.mode=a", "decl.gap=4", "decl.name=x"} {
		if !strings.Contains(strings.Join(got, " "), want) {
			t.Fatalf("the settings of decl are %v, without %s", got, want)
		}
	}
	if len(got) != 4 {
		t.Fatalf("the settings of decl are %v", got)
	}
}

// The flat form of plugin settings is refused with the file that it came from.
func TestTheFlatFormOfPluginSettingsIsRefused(t *testing.T) {
	stored := &storedHost{installed: `{"plugins":[` + categoryPlugin("flat", `,"settings":{"x":{"label":"L","type":"enum","default":"a","values":["a"]}}`) + `]}`,
		plugins: enabledPlugins("flat")}
	stored.plugins.core = "1.0.0"
	queue := make(steps, 256)
	app, err := workbench.NewApp(workbench.AppOptions{SystemAppearance: systemAppearance, WatchAppearance: systemWatch, Detaching: func(host.Frontend) []string { return nil }, Environment: environment(t), Post: queue.post,
		Table:     func(host.Frontend) map[string]workbench.HostCall { return stored.table() },
		Report:    func(string) {},
		Installed: func() []byte { return []byte(stored.installedDocument()) }})
	if err != nil {
		t.Fatal(err)
	}
	window := &appWindow{}
	app.Build(window)
	app.Shown(window)
	queue.drain(t)
	want := "plugin flat: plugin.json settings: the flat form is removed; declare settings as an array of pages (docs/spec/settings.md#declarations)"
	queue.until(t, func() bool { return strings.Contains(fmt.Sprint(stored.written("workbench.record.error")), want) })
}
