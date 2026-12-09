package workbench

import "fmt"

// setupStatusRows returns the rows of the SetupStatus component: the setup parts of the agent page, its summary and its actions
// (docs/spec/settings.md#agents). The declared section of the page holds them.
func (s *Shell) setupStatusRows(b *settingsBuilder) []settingsRow {
	parts := s.setupOperations.Parts()
	rows := make([]settingsRow, 0, len(parts)+2)
	for _, part := range parts {
		key := "setup:" + part.Part + ":" + part.File
		state := setupStates[part.State]
		if part.State == "missing" {
			state = setupStates[part.Reason]
		}
		if part.Enabled != nil && !*part.Enabled {
			state = "사용 안 함"
		}
		if part.State == "error" {
			state = part.Error
			s.errors.Show(key, part.Error, "")
		}
		// A missing part with the reason absent is an error the person sees (docs/spec/settings.md#agents). A path that is
		// switched off is not an error, so it is excluded.
		absent := part.State == "missing" && part.Reason == "absent" && !(part.Part == "path" && part.Enabled != nil && !*part.Enabled)
		if absent {
			s.errors.Record(key, setupNames[part.Part]+" 없음")
		} else {
			s.errors.ClearRecord(key)
		}
		// The label is the text of the row in document order, as the page reports the textContent of its row.
		control := b.add(SettingsControl{Name: "core.settings-tab.status-row", Key: text(key), Label: setupNames[part.Part] + state + part.File,
			kind: controlSetup, setup: &setupRow{name: setupNames[part.Part], state: state, tone: setupStateTone(part.State, absent, part.Enabled), file: part.File, failed: part.State == "error", absent: absent}})
		if part.Part == "path" && part.Enabled != nil {
			label := "켜기"
			if *part.Enabled {
				label = "끄기"
			}
			control.Label += label
			control.setup.action = b.button("setup-change:path", "core.settings-tab.setup-change", label, "core.setup.change",
				map[string]any{"part": "path", "enabled": !*part.Enabled})
		}
		// A missing skill or mcp part has its own button: Repair when the file differs, else the button core.settings-tab.setup-install (docs/spec/settings.md#agents).
		if (part.Part == "skill" || part.Part == "mcp") && part.State == "missing" {
			label := "설치"
			if part.Reason == "differs" {
				label = "고치기"
			}
			control.setup.action = b.small(key, "core.settings-tab.setup-install", label, "core.setup.install", map[string]any{"parts": []string{part.Part}})
		}
		rows = append(rows, settingsRow{controls: []*SettingsControl{control}, list: true})
	}
	if len(parts) == 0 {
		rows = append(rows, settingsRow{description: "이 컴퓨터에서 설정할 에이전트 항목이 없습니다."})
	}
	// The install-all control (element `setup-install-all`, command `core.settings-tab.setup-install-all`) is always shown and is disabled when no part of the skill and mcp kinds is not ok (docs/spec/settings.md#agents).
	// The summary is the badge of the count of the parts that differ or are missing with the warning icon, or All installed when every part is
	// ok (docs/spec/settings.md#agents).
	summary := b.add(SettingsControl{Name: "core.settings-tab.badge", Label: "모두 설치됨", tone: "ok", kind: controlBadge})
	if warn := countSetupWarnings(parts); warn > 0 {
		summary.Label = fmt.Sprintf("%d개 중 %d개가 다름", len(parts), warn)
		summary.tone = "warn"
		summary.Icon = "badge-warn"
	}
	kinds := missingSetupKinds(parts)
	install := b.small("setup-install-all", "core.settings-tab.setup-install-all", "모두 설치", "core.setup.install", map[string]any{"parts": kinds})
	install.Disabled = len(kinds) == 0
	install.Primary = true
	actions := []*SettingsControl{summary, install}
	actions = append(actions, b.small("setup-check", "core.settings-tab.setup-check", "다시 확인", "core.setup.check", nil))
	rows = append(rows, settingsRow{controls: actions, list: true, drawn: s.setupSummary})
	// The rows of the parts and the summary stand in the generated setup group, the column .set-setups of the page.
	rows[0].holder, rows[0].holds = s.setupStatus, len(rows)
	return rows
}

// setupStateTone returns the tone of the state badge of a part (docs/spec/settings.md#agents): a part that is switched off is neutral, a
// failure or an absent part is err, a part in state ok is ok, and a part that differs or is missing another way is warn.
func setupStateTone(state string, absent bool, enabled *bool) string {
	switch {
	case enabled != nil && !*enabled:
		return "neutral"
	case state == "error" || absent:
		return "err"
	case state == "ok":
		return "ok"
	case state == "missing":
		return "warn"
	}
	return ""
}
