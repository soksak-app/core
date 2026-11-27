package workbench_test

import (
	"encoding/json"
	"testing"
)

// The status core.accounts holds one entry for each shown plugin that declares accounts, in the order of the plugin ids
// (docs/spec/plugins.md#accounts).
func TestTheAccountsStatusHoldsOneEntryForTheShownPlugin(t *testing.T) {
	host := &accountsHost{runs: []accountAnswer{{stdout: loggedIn}}}
	f := accountsShell(t, host, []map[string]any{{"id": "account-1", "name": "업무", "kind": "claude"}})
	f.click("core.chrome.settings", "")
	f.run("core.settings-tab.nav", map[string]any{"page": "installed"})
	f.shell.Registry().RunLater("core.settings-tab.plugin", json.RawMessage(`{"plugin":"agents"}`), func(any, error) {})
	f.settle()

	var status struct {
		Plugins []struct {
			Plugin   string `json:"plugin"`
			Accounts []struct {
				Name  string `json:"name"`
				Login *bool  `json:"login"`
			} `json:"accounts"`
		} `json:"plugins"`
	}
	if err := json.Unmarshal([]byte(f.status("core.accounts")), &status); err != nil {
		t.Fatalf("core.accounts is %s: %v", f.status("core.accounts"), err)
	}
	if len(status.Plugins) != 1 || status.Plugins[0].Plugin != "agents" || len(status.Plugins[0].Accounts) != 1 ||
		status.Plugins[0].Accounts[0].Name != "업무" || status.Plugins[0].Accounts[0].Login == nil || !*status.Plugins[0].Accounts[0].Login {
		t.Fatalf("core.accounts is %s, want one entry for agents with the account 업무", f.status("core.accounts"))
	}
}
