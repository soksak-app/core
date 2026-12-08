package workbench_test

import (
	"encoding/json"
	"fmt"
	"os"
	"testing"
	"time"
	_ "time/tzdata"
)

// The account row writes the end of a login, until, in the local time zone as the design does, `2026. 12. 26. 04:24` before its word until: the shared
// cases docs/spec/cases/until-texts.json name an instant, a time zone and its text (docs/spec/plugins.md#accounts). Each case sets
// the local zone of the process to its zone, so the row reads the zone as it reads the zone of the system.
func TestAnAccountRowWritesItsUntilInTheLocalZoneAsTheSharedCasesDo(t *testing.T) {
	raw, err := os.ReadFile("../../../docs/spec/cases/until-texts.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []struct{ Until, Zone, Text string }
	}
	if err := json.Unmarshal(raw, &file); err != nil {
		t.Fatal(err)
	}
	local := time.Local
	t.Cleanup(func() { time.Local = local })
	for _, item := range file.Cases {
		zone, err := time.LoadLocation(item.Zone)
		if err != nil {
			t.Fatal(err)
		}
		time.Local = zone
		state, err := json.Marshal(map[string]any{"login": true, "source": nil, "until": item.Until, "usage": []any{}})
		if err != nil {
			t.Fatal(err)
		}
		host := &accountsHost{runs: []accountAnswer{{stdout: string(state)}}}
		f := accountsShell(t, host, []map[string]any{{"id": "work", "kind": "claude"}})
		f.click("core.chrome.settings", "")
		f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
		f.run("core.settings-tab.plugin", map[string]any{"plugin": "agents"})
		f.settle()
		want := item.Text + "까지"
		if _, ok := textNodeOf(f.tester.ElementTree(), want); !ok {
			t.Errorf("%s in %s draws no caption %q: %s", item.Until, item.Zone, want, fmt.Sprint(f.tester.Texts()))
		}
	}
}

// untilCaption is the caption of an until in the local zone of the process, for a test whose row label holds it.
func untilCaption(until string) string {
	moment, err := time.Parse(time.RFC3339Nano, until)
	if err != nil {
		panic(err)
	}
	return moment.In(time.Local).Format("2006. 01. 02. 15:04") + "까지"
}
