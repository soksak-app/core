package host

import (
	"testing"
)

// host.window carries the GPU process of WebKit that the native facts report, and null when it does not exist or the facts of the
// platform do not report it.
// contract: window.facts.graphics-process
func TestWindowReportsTheGraphicsProcess(t *testing.T) {
	for _, c := range []struct {
		name     string
		graphics string
		want     string
	}{
		{name: "a GPU process", graphics: `4201`, want: `4201`},
		{name: "a platform that does not report it", want: `null`},
		{name: "a GPU process that does not exist", graphics: `null`, want: `null`},
	} {
		t.Run(c.name, func(t *testing.T) {
			member := ""
			if c.graphics != "" {
				member = `"graphicsProcess":` + c.graphics + `,`
			}
			status, err := windowStatusMembers(t, windowFactsText(member), false)
			if err != nil {
				t.Fatal(err)
			}
			if got := string(status["graphicsProcess"]); got != c.want {
				t.Fatalf("host.window graphicsProcess is %s, want %s", got, c.want)
			}
		})
	}
	for _, invalid := range []string{`0`, `-1`, `"4201"`, `{}`} {
		if _, err := windowStatusMembers(t, windowFactsText(`"graphicsProcess":`+invalid+`,`), false); err == nil {
			t.Fatalf("host.window accepted the graphics process %s", invalid)
		}
	}
	if _, declared := hostStatus["host.window"].Schema["properties"].(map[string]any)["graphicsProcess"]; !declared {
		t.Fatal("host.window does not declare graphicsProcess")
	}
}
