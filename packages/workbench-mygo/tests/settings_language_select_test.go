package workbench_test

import "testing"

// The language row is a select of the declared choices: automatic (system), Korean, English and Japanese (docs/spec/settings.md, 동작).
// Its automatic choice names the system language, so the select shows 자동 (시스템) while the setting is auto.
func TestTheLanguageRowIsASelectThatNamesTheAutomaticChoice(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "behavior"})
	if !f.tester.HasText("자동 (시스템)") {
		t.Fatalf("the language select shows no 자동 (시스템); the texts are %q", f.tester.Texts())
	}
}
