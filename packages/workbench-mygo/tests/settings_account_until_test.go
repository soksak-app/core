package workbench_test

import (
	"encoding/json"
	"fmt"
	"os"
	"testing"
	"time"
	_ "time/tzdata"
)

// The account row writes the end of a login, until, and the resets of a usage line in the local time zone as the design writes an
// instant, `2026. 12. 26. 04:24`: the shared cases docs/spec/cases/account-times.json name an instant, a time zone and its text
// (docs/spec/plugins.md#accounts). Each case sets the local zone of the process to its zone, so the row reads the zone as it reads the
// zone of the system.
func TestAnAccountRowWritesItsUntilInTheLocalZoneAsTheSharedCasesDo(t *testing.T) {
	raw, err := os.ReadFile("../../../docs/spec/cases/account-times.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []struct{ Instant, Zone, Text string }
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
		usage := []any{map[string]any{"label": "5시간", "used": 42, "resets": item.Instant}}
		state, err := json.Marshal(map[string]any{"login": true, "source": nil, "until": item.Instant, "usage": usage})
		if err != nil {
			t.Fatal(err)
		}
		host := &accountsHost{runs: []accountAnswer{{stdout: string(state)}}}
		f := accountsShell(t, host, []map[string]any{{"id": "work", "kind": "claude"}})
		f.click("core.chrome.settings", "")
		f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
		f.run("core.settings-tab.plugin", map[string]any{"plugin": "agents"})
		f.settle()
		for _, want := range []string{item.Text + "까지", "5시간 42% · " + item.Text + " 초기화"} {
			if _, ok := textNodeOf(f.tester.ElementTree(), want); !ok {
				t.Errorf("%s in %s draws no caption %q: %s", item.Instant, item.Zone, want, fmt.Sprint(f.tester.Texts()))
			}
		}
	}
}

// localInstant is the text of an instant in the local zone of the process, for a test whose row label holds an until or a resets.
func localInstant(instant string) string {
	moment, err := time.Parse(time.RFC3339Nano, instant)
	if err != nil {
		panic(err)
	}
	return moment.In(time.Local).Format("2006. 01. 02. 15:04")
}
