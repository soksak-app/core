package workbench_test

import "testing"

// The language row is a select of the declared choices: automatic (system), Korean, English and Japanese (docs/spec/settings.md#behavior).
// Its automatic choice names the system language, so the select shows the label of the value auto while the setting is auto.
func TestTheLanguageRowIsASelectThatNamesTheAutomaticChoice(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "behavior"})
	if !f.tester.HasText("자동 (시스템)") {
		t.Fatalf("the language select shows no 자동 (시스템); the texts are %q", f.tester.Texts())
	}
}
