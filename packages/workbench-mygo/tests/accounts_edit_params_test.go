package workbench_test

import "testing"

// The name button and the cancel button of an account edit run core.settings-tab.account-edit with the plugin they name, as the
// declared command requires it (docs/spec/plugins.md#accounts).
func TestTheAccountEditButtonsSendThePluginTheyNeed(t *testing.T) {
	host := &accountsHost{runs: []accountAnswer{{stdout: loggedIn}}}
	f := accountsShell(t, host, []map[string]any{{"id": "account-1", "name": "업무", "kind": "claude"}})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "agents"})
	f.settle()

	pressed := 0
	for _, control := range f.modal().Controls {
		if control.Command == nil || control.Command.Name != "core.settings-tab.account-edit" {
			continue
		}
		pressed++
		if err := f.finish(control.Command.Name, control.Command.Params); err != nil {
			t.Errorf("the account edit button %q sends %v and fails: %v", control.Label, control.Command.Params, err)
		}
		f.settle()
	}
	if pressed < 1 {
		t.Fatal("no account edit button is drawn")
	}
}
