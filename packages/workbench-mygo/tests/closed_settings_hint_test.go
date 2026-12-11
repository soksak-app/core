package workbench_test

import "testing"

// Closing the settings tab leaves no closed-settings hint or reopen element.
func TestClosingSettingsTabLeavesNoClosedHint(t *testing.T) {
	f := projectWithPlugins(t)
	f.click("core.chrome.settings", "")
	f.run("core.settings.close", nil)
	f.settle()
	if f.tester.HasText("설정이 닫혀 있다") || f.tester.HasText("설정 열기") {
		t.Fatalf("the closed settings hint remains after the tab closed: %q", f.tester.Texts())
	}
	if nodes := exposedAll(f.tester.ElementTree(), "core.settings-tab.reopen"); len(nodes) != 0 {
		t.Fatalf("the closed settings reopen element remains: %v", nodes)
	}
}
