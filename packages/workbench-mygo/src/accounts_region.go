package workbench

import (
	"slices"
	"strconv"
	"time"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// The state of the region settings-accounts on mygo (docs/spec/regions/settings-accounts.json, docs/spec/settings.md#plugin-page): the
// accounts of one plugin and its new account row as the region reads them. The shared cases docs/spec/cases/account-region-state.json
// give the same state on every workbench.

// accountRegionState is the state of the region for the accounts of plugin, its declaration declared and the draft of the new account
// row, whose instants are written in zone.
func accountRegionState(plugin string, accounts []AccountView, declared *accountsDeclaration, draft accountDraft, zone *time.Location) map[string]any {
	rows := make([]any, 0, len(accounts))
	for _, account := range accounts {
		// default: docs/spec/settings.md#plugins, an account whose kind the declaration no longer names shows its kind value.
		label := account.Kind
		for _, kind := range declared.Kinds {
			if kind.Value == account.Kind {
				label = kind.Label
			}
		}
		var program any
		lines := []any{}
		provider := providerOf(declared, account.Kind)
		if provider != nil {
			label, program, lines = provider.Label, provider.Interface, accountModelLines(plugin, account, provider)
		}
		var until any
		if account.Login != nil && *account.Login && account.Until != nil {
			until = instantText(*account.Until, zone)
		}
		usage := make([]any, 0, len(account.Usage))
		for index, used := range account.Usage {
			line := used.Label + " " + sok.JSNumber(used.Used) + "%"
			if used.Resets != nil {
				line += " · " + instantText(*used.Resets, zone) + " 초기화"
			}
			usage = append(usage, map[string]any{"key": account.ID + ":usage:" + strconv.Itoa(index+1), "text": line})
		}
		rows = append(rows, map[string]any{"plugin": plugin, "id": account.ID, "kind": account.Kind, "kindLabel": label, "state": accountStateWord(account, provider != nil),
			"until": until, "source": textOrNil(account.Source), "error": textOrNil(account.Error), "usage": usage, "provider": program, "models": lines})
	}
	// default: docs/spec/settings.md#plugins, the new account row selects the first declared kind until the person chooses one.
	kind := draft.kind
	if kind == "" {
		kind = declared.Kinds[0].Value
	}
	kinds := make([]any, 0, len(declared.Kinds)+len(declared.Providers))
	for _, item := range declared.Kinds {
		kinds = append(kinds, map[string]any{"value": item.Value, "text": item.Label})
	}
	for _, item := range declared.Providers {
		kinds = append(kinds, map[string]any{"value": item.ID, "text": item.Label})
	}
	line := accountIDLine(draft.id, accounts)
	var refused any
	if line != "" {
		refused = line
	}
	return map[string]any{"plugin": plugin, "accounts": rows, "fresh": map[string]any{
		"id": draft.id, "kind": kind, "provider": providerOf(declared, kind) != nil, "blocked": draft.id == "" || line != "", "error": refused, "kinds": kinds}}
}

// textOrNil is the text that value points to, or nil, which is null in the state.
func textOrNil(value *string) any {
	if value == nil {
		return nil
	}
	return *value
}

// providerOf returns the declared custom provider id, or nil.
func providerOf(declared *accountsDeclaration, id string) *accountProvider {
	for index := range declared.Providers {
		if declared.Providers[index].ID == id {
			return &declared.Providers[index]
		}
	}
	return nil
}

// accountStateWord is the state word of an account: the key of an account of a provider, else its login (docs/spec/plugins.md#accounts).
func accountStateWord(account AccountView, provided bool) string {
	switch {
	case provided && account.Key != nil && *account.Key == "set":
		return "key"
	case provided:
		return "no-key"
	case account.Running:
		return "running"
	case account.Login == nil:
		return "unknown"
	case *account.Login:
		return "in"
	}
	return "out"
}

// accountModelLines are the lines of the model mapping of an account of provider: each row, and its error as a line of its own after it.
func accountModelLines(plugin string, account AccountView, provider *accountProvider) []any {
	lines := []any{}
	// default: a record of a provider holds models, which recordsReason checked.
	if account.Models == nil {
		return lines
	}
	for index, model := range *account.Models {
		row := index + 1
		key := account.ID + ":" + strconv.Itoa(row)
		alias, options := model.Alias, []any{}
		if provider.Interface == "claude" {
			// default: a row of a claude provider without an alias shows the first alias.
			if alias == "" {
				alias = claudeAliases[0]
			}
			// An alias that is not one of the declared four is an option of its own, so its error line names it.
			aliases := slices.Clone(claudeAliases)
			if !slices.Contains(aliases, alias) {
				aliases = append(aliases, alias)
			}
			for _, value := range aliases {
				options = append(options, map[string]any{"value": value, "text": value})
			}
		}
		lines = append(lines, map[string]any{"line": "model", "key": key, "plugin": plugin, "id": account.ID, "row": row, "interface": provider.Interface,
			"alias": alias, "options": options, "model": model.Model})
		if model.Error != nil {
			lines = append(lines, map[string]any{"line": "error", "key": key + ":error", "error": *model.Error})
		}
	}
	return lines
}

// accountRows returns the row of the accounts of a plugin, the region settings-accounts, and adds its elements to the status of the tab.
func (s *Shell) accountRows(b *settingsBuilder, plugin *LoadedPlugin, declared *accountsDeclaration) []settingsRow {
	accounts, err := s.accounts.List(plugin.ID)
	if err != nil {
		// A record of another form fails the page through the error display, and the group shows no account.
		s.accounts.fail(plugin.ID, err)
		accounts = []AccountView{}
	}
	draft := s.accountDraftOf(plugin.ID)
	// The error of the identifier goes through the error display path, which records it once when it appears (docs/spec/settings.md#controls).
	where := "settings account-id:" + plugin.ID
	if line := accountIDLine(draft.id, accounts); line != "" {
		s.errors.Record(where, line)
	} else {
		s.errors.ClearRecord(where)
	}
	id := "region:settings-accounts:" + plugin.ID
	tree, err := s.region(id, "settings-accounts", accountRegionState(plugin.ID, accounts, declared, draft, time.Local))
	if err != nil {
		s.accounts.fail(plugin.ID, err)
		return nil
	}
	regionControls(b, tree)
	return []settingsRow{{region: id}}
}
