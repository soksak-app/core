// The settings components of the mygo workbench (F1290-20): each draws one control, label, row or button of a settings page. The
// settings pages compose these components and draw no control by hand, so a control of one page is the component of every page.
package workbench

import (
	"fmt"
	"math"
	"slices"
	"strconv"
	"strings"
	"unicode/utf8"

	"github.com/egoist/mygo/ui"
)

func (s *Shell) drawSettingsRow(c *ui.Context, row settingsRow, pane settingsPane) {
	if row.crumb != "" {
		// A row of a search result names its group above itself, settingsSearchCrumb of the spec, u-2 above the row
		// (docs/spec/settings.md#search).
		crumb := row.crumb
		row.crumb = ""
		ui.Column(c).FillWidth().Gap(pane.nameGap).Children(func() {
			s.settingsSearchCrumb(c, crumb)
			s.drawSettingsRow(c, row, pane)
		})
		return
	}
	if row.side {
		s.drawSideRow(c, row, pane)
		return
	}
	if row.card {
		s.drawSetCard(c, row, pane)
		return
	}
	if row.tool {
		s.drawToolbar(c, row, pane)
		return
	}
	if row.browse {
		s.drawBrowseCard(c, row, pane)
		return
	}
	if row.browseHead {
		s.drawBrowseHead(c, row, pane)
		return
	}
	if row.status {
		s.drawStatusList(c, row, pane)
		return
	}
	if row.wide {
		s.drawWideRow(c, row, pane)
		return
	}
	if len(row.controls) > 0 && row.controls[0].kind == controlCaption && !row.needs {
		// A row with a caption is a column: the caption line, then its buttons in a wrapping line (docs/spec/settings.md#plugins).
		ui.Column(c).FillWidth().Gap(pane.nameGap).Children(func() {
			s.drawControl(c, row.controls[0], pane)
			if len(row.controls) > 1 {
				ui.Row(c).FillWidth().Wrap().Gap(pane.nameGap).AlignItems(ui.Center).Children(func() {
					for _, control := range row.controls[1:] {
						s.drawControl(c, control, pane)
					}
				})
			}
		})
		return
	}
	if row.sections {
		// The sections of a plugin are the chips of settingsPluginSections of the spec (docs/spec/settings.md#plugin-page).
		s.settingsPluginSections(c, func() {
			for _, control := range row.controls {
				s.drawControl(c, control, pane)
			}
		})
		return
	}
	if row.list {
		line := func() {
			for _, control := range row.controls {
				s.drawControl(c, control, pane)
			}
		}
		if row.drawn != nil {
			row.drawn(c, line)
			return
		}
		ui.Row(c).FillWidth().Wrap().Children(line)
		return
	}
	if row.plugin != "" {
		s.drawPluginRow(c, row, pane)
		return
	}
	if row.catalog {
		s.drawCatalogRow(c, row, pane)
		return
	}
	if row.preview {
		s.drawPreviewRow(c, row, pane)
		return
	}
	// A row of Installed is the plugin row of its own grid; every other row is settingsRow of the spec: the label area and the control
	// column at its end, which a narrow box lays out by its breakpoints (docs/spec/settings.md#rows).
	s.settingsRow(c, func() {
		// A card row, a Browse row, the core row and an outdated sidecar row start with the Mark of their plugin or app in
		// settingsRowLead (docs/spec/projects.md#mark).
		if row.markID != "" {
			s.settingsRowLead(c, func() { s.drawMark(c, row.markID, row.markName) }, func() { s.drawRowLabel(c, row) }, func() {})
			return
		}
		s.drawRowLabel(c, row)
	}, func() {
		// A disabled row dims nothing itself: each control is disabled and dims at its own disabled opacity, and the label of the row
		// stays at full opacity. The error line of the identifier of the row New account and the warning line of a choice stand under
		// its controls, with the warn icon before the text, as the design's .c-help.err and .set-help--warn (docs/spec/settings.md#controls).
		if row.help == "" && row.warn == "" {
			s.drawRowControls(c, row, pane)
			return
		}
		ui.Column(c).FillWidth().Gap(pane.rowGap).AlignItems(ui.End).Children(func() {
			ui.Row(c).Gap(pane.rowGap).AlignItems(ui.Center).Wrap().Justify(ui.End).Children(func() { s.drawRowControls(c, row, pane) })
			if row.help != "" {
				// The error line is the generated controlsHelpLine: its warn icon and its message in the error token.
				s.controlsHelpLine(c, "core.settings-tab.text-error", row.helpKey, func() {
					s.controlsHelpIcon(c, "badge-warn", "no")
					s.controlsHelpText(c, row.help, false)
				}, true)
				return
			}
			ui.Row(c).Gap(pane.rowGap).AlignItems(ui.Center).Children(func() {
				s.controlsHelpIcon(c, "badge-warn", "warn")
				s.controlsHelpText(c, row.warn, true)
			})
		})
	}, func() {}, row.indent)
}

// drawRowLabel draws the label of a row in the label area of settingsRow: the name, controlsRowName, and the description,
// controlsRowDescription; the row Requires shows its description, None, in its control area, and the description of a row that warns is
// the warning settingsPluginWarn of the spec under its name (docs/spec/settings.md#plugin-page).
func (s *Shell) drawRowLabel(c *ui.Context, row settingsRow) {
	if row.name != "" {
		s.controlsRowName(c, row.name)
	}
	if row.pluginWarn {
		s.settingsPluginWarn(c, func() {
			s.settingsPluginWarnMark(c, "badge-warn")
			s.settingsPluginWarnText(c, row.description)
		})
		return
	}
	if row.description != "" && !row.needs {
		s.controlsRowDescription(c, row.description)
	}
}

// drawRowControls draws the controls of a row in its control column: the row Requires is the line settingsPluginNeeds of the spec, each
// required plugin settingsPluginNeed of its name and its badge, and a plugin without dependencies shows the name None; the removal control
// of a plugin page is the line settingsPluginRemoval (docs/spec/settings.md#plugin-page).
func (s *Shell) drawRowControls(c *ui.Context, row settingsRow, pane settingsPane) {
	if row.needs {
		s.settingsPluginNeeds(c, func() {
			if len(row.controls) == 0 {
				s.settingsPluginNeedName(c, row.description)
				return
			}
			for i := 0; i+1 < len(row.controls); i += 2 {
				name, badge := row.controls[i], row.controls[i+1]
				s.settingsPluginNeed(c, func() {
					s.settingsPluginNeedName(c, name.Label)
					s.drawControl(c, badge, pane)
				})
			}
		})
		return
	}
	if row.removal {
		s.settingsPluginRemoval(c, func() {
			for _, control := range row.controls {
				s.drawControl(c, control, pane)
			}
		})
		return
	}
	for _, control := range row.controls {
		s.drawControl(c, control, pane)
	}
}

// drawPluginRow draws a row of Installed as settingsPluginRow of the spec, the element core.settings-tab.plugin-row with the plugin id
// as its item: the lead, then the actions in the line settingsPluginActions at the start of the action column, as the design's .pl-go
// (docs/spec/settings.md#installed).
func (s *Shell) drawPluginRow(c *ui.Context, row settingsRow, pane settingsPane) {
	s.settingsPluginRow(s.binder.Name(c, "core.settings-tab.plugin-row", row.plugin), row.name, func() {
		s.drawPluginLead(c, row, pane)
	}, func() {
		s.settingsPluginActions(c, func() {
			for _, control := range row.controls {
				s.drawControl(c, control, pane)
			}
		})
	})
}

// drawWideRow draws a row of a wide component (Theme, Order, Chip) in settingsRowWide of the spec, the design's .c-row.wide: the label
// area over the control, which takes the whole row (docs/spec/settings.md#rows).
func (s *Shell) drawWideRow(c *ui.Context, row settingsRow, pane settingsPane) {
	s.settingsRowWide(c, func() { s.drawRowLabel(c, row) }, func() {
		switch {
		case len(row.sides) > 0:
			s.drawOrderList(c, row.name, row.sides, pane)
		case len(row.controls) > 0 && row.controls[0].kind == controlSwatch:
			// The swatches stand in the grid settingsThemeGrid of the spec: as many columns of the least width as the pane holds, which
			// share the free width (docs/spec/settings.md#theme).
			s.settingsThemeGrid(c, func() {
				for _, control := range row.controls {
					s.drawControl(c, control, pane)
				}
			})
		default:
			// The controls stand in settingsChips of the spec, in the flow of a line u-2 apart (F1987-45.47).
			s.settingsChips(c, func() {
				for _, control := range row.controls {
					s.drawControl(c, control, pane)
				}
			})
		}
	}, func() {}, func() {}, row.indent)
}

// drawCatalogRow draws a row of Browse as settingsPluginRow of the spec, as the page draws it: the Mark, the head with the name line of
// settingsPluginName and the badges, the description and the meta line, then the install action or state in settingsPluginActions
// (docs/spec/settings.md#browse).
func (s *Shell) drawCatalogRow(c *ui.Context, row settingsRow, pane settingsPane) {
	name := row.catalogName
	s.settingsPluginRow(c, row.markName, func() {
		s.drawMark(c, row.markID, row.markName)
		s.settingsPluginHead(c, func() {
			s.settingsPluginLab(c, func() {
				s.settingsPluginName(c, name.Name, name.Command.Name, name.Label, name.item(), name.Command.Params)
				for _, badge := range row.badges {
					s.drawControl(c, badge, pane)
				}
			})
			for _, line := range row.catalogLines {
				s.drawControl(c, line, pane)
			}
		})
	}, func() {
		s.settingsPluginActions(c, func() {
			for _, control := range row.controls {
				s.drawControl(c, control, pane)
			}
		})
	})
}

// drawPreviewRow draws the first row of the page of an uninstalled plugin as settingsPluginPreviewRow of the spec: the Mark, the head
// with the name and its badges and the meta line, and the install button in settingsPluginActions (docs/spec/settings.md#plugin-page).
func (s *Shell) drawPreviewRow(c *ui.Context, row settingsRow, pane settingsPane) {
	s.settingsPluginPreviewRow(c, row.name, func() {
		s.drawMark(c, row.markID, row.markName)
		s.settingsPluginHead(c, func() {
			s.settingsPluginLab(c, func() {
				s.controlsRowName(c, row.name)
				for _, badge := range row.badges {
					s.drawControl(c, badge, pane)
				}
			})
			s.settingsPluginMeta(c, row.description)
		})
	}, func() {
		s.settingsPluginActions(c, func() {
			for _, control := range row.controls {
				s.drawControl(c, control, pane)
			}
		})
	})
}

// drawPluginLead draws the lead of a row of Installed in the lead of settingsPluginRow: the Mark of the plugin
// (docs/spec/projects.md#mark), then the head, set-plugin-lead-gap apart. The head is the name line with the name at set-text in
// weight 550 and the badges of the row, set-plugin-lab-gap apart and at least set-plugin-lab-min-h high, the meta line
// set-plugin-meta-gap under it, in the UI mono font at set-text-xs in fg3 on one line that ends with an ellipsis, and the line of the
// operation of the plugin when it has one (docs/spec/settings.md#installed).
func (s *Shell) drawPluginLead(c *ui.Context, row settingsRow, pane settingsPane) {
	{
		s.drawMark(c, row.plugin, row.name)
		// The head is settingsPluginHead of the spec, its name line settingsPluginLab, and the name controlsRowName, the name of every
		// settings row.
		s.settingsPluginHead(c, func() {
			s.settingsPluginLab(c, func() {
				s.controlsRowName(c, row.name)
				for _, badge := range row.badges {
					s.drawControl(c, badge, pane)
				}
			})
			// The meta line is the paragraph settingsPluginMeta of the spec (docs/spec/settings.md#plugins).
			if row.description != "" {
				s.settingsPluginMeta(c, row.description)
			}
			if row.operation != "" {
				s.settingsPluginOperation(c, row.operation)
			}
		})
	}
}

// drawLabelArea draws the label area of a row, which takes the width that the control area leaves: the name, and under it the
// description of the row (docs/spec/settings.md#rows). A row without a label keeps the area empty.
func (s *Shell) drawLabelArea(c *ui.Context, name, description string, pane settingsPane) {
	if name == "" && description == "" {
		ui.Box(c).Grow(1).Basis(0)
		return
	}
	ui.Column(c).Grow(1).Basis(0).Gap(pane.nameGap).Children(func() {
		if name != "" {
			// The name line is the text controlsRowName of the spec, the .c-lab of the design: one line that ends with an ellipsis, so a
			// long label does not grow the row.
			s.controlsRowName(c, name)
		}
		if description != "" {
			// The description of a row is the paragraph controlsRowDescription of the spec, the .c-desc of the design.
			s.controlsRowDescription(c, description)
		}
	})
}

func (s *Shell) drawControl(c *ui.Context, control *SettingsControl, pane settingsPane) {
	switch control.kind {
	case controlButton:
		s.settingsButton(c, control)
	case controlSwatch:
		s.drawSwatch(c, control, pane)
	case controlSwitch:
		s.drawSwitch(c, control, pane)
	case controlSelect:
		width := float32(0)
		if control.accountKind {
			width = pane.accountKindW
		}
		if control.browseSort {
			width = pane.browseSortW
		}
		s.settingsSelect(c, control, width)
	case controlSegment:
		s.drawSegment(c, control, pane)
	case controlChips:
		// The chips are the radios settingsBrowseCategory of the spec: each shows its count, and a value with no plugin is disabled, except
		// all (docs/spec/settings.md#browse).
		options := make([]RadioChoice, 0, len(control.Options))
		for _, value := range control.Options {
			count := control.counts[value]
			options = append(options, RadioChoice{Value: value, Text: control.labels[value], Count: count, Disabled: value != "all" && count == 0})
		}
		s.binder.Control(c, control.Name, control.Command.Name, control.item())
		s.settingsBrowseCategory(c, "core.settings-tab.browse-categories", control.Name, "분류", control.item(), options, control.Value, control.Command.Name,
			func(value string) map[string]any {
				params := make(map[string]any, len(control.Command.Params)+1)
				for key, param := range control.Command.Params {
					params[key] = param
				}
				if control.param != "" {
					params[control.param] = value
				}
				return params
			})
	case controlSlider:
		s.drawSlider(c, control, pane)
	case controlStepper:
		s.drawStepper(c, control, pane)
	case controlText:
		s.drawTextControl(c, control)
	case controlCaption:
		// A caption without an element name is a plain box: the spec names no element for it (docs/spec/settings.md#controls).
		// Each Box call adds an element, so the caption makes its box once.
		var box ui.Element
		if control.Name != "" {
			box = s.exposedBox(c, control.Name, "", control.item())
		} else {
			box = ui.Box(c)
		}
		// The caption grows from the size of its text and shrinks to the room of its row, where its text wraps; a zero basis would be
		// its height in a column.
		if control.strong {
			box.Shrink(1).MinWidth(0).Role(ui.RoleGroup).Label(control.Label).Children(func() {
				s.settingsSetTitle(c, control.Label)
			})
			return
		}
		box.Grow(1).MinWidth(0).Role(ui.RoleGroup).Label(control.Label).Children(func() {
			if control.nameLine {
				s.controlsCaption(c, control.Label, true, true, false)
				return
			}
			// Every other caption is controlsCaption of the spec: the caption at --text-caption in muted, and the help caption, the .c-desc
			// of the design, at set-text-help (F1987-9.24).
			s.controlsCaption(c, control.Label, control.helpText, false, false)
		})
	case controlFolder:
		// The folder control is controlsFolder of the spec: the path controlsPath, which wraps anywhere, and the browse button
		// core.settings-tab.choose-folder after it.
		s.controlsFolder(c, control.Label, func() {
			s.controlsPath(c, control.Label, false)
			s.drawControl(c, control.browse, pane)
		})
	case controlSetup:
		s.drawSetupRow(c, control, pane)
	case controlAccount:
		s.drawAccountRow(c, control, pane)
	case controlChip:
		// The chip of a section is controlsChip of the spec, its name controlsChipText and its × controlsChipRemove
		// (docs/spec/components/controls.json). A section of a plugin that is not loaded is missing, with the tooltip that names the plugin
		// (docs/spec/plugins.md#missing-plugins); the × of a removable chip runs its command with the value of the chip.
		s.controlsChip(c, control.Name, control.item(), control.Label, control.missingTip, func() {
			s.controlsChipText(c, control.Label)
			if remove := control.remove; remove != nil {
				s.controlsChipRemove(c, remove.Name, remove.Command.Name, remove.item(), remove.Label, "settings-close", remove.Command.Params)
			}
		}, control.missingTip != "", control.remove != nil)
	case controlBadge, controlMark:
		// A badge of a command is the mark that the project value applies, controlsAppliedMark of the spec, whose press opens the
		// project scope (docs/spec/settings.md#scope-of-a-control); every other badge is controlsBadge.
		if command := control.Command; command != nil {
			s.controlsAppliedMark(c, control.Name, command.Name, control.item(), control.Label, command.Params)
			return
		}
		s.controlsBadge(c, control.Name, control.item(), control.Label, control.Icon, control.tone, "", false)
	}
}

// keyDraftParams returns the parameters of the add of a provider account: the parameters of its command and the typed text of the key
// field of the row as key, none while the field is empty; the draft goes, so the window keeps no key (docs/spec/plugins.md#accounts).
func (s *Shell) keyDraftParams(control *SettingsControl) map[string]any {
	sent := make(map[string]any, len(control.Command.Params)+1)
	for name, value := range control.Command.Params {
		sent[name] = value
	}
	if typed := s.settingsState.drafts[control.keyDraft]; typed != "" {
		sent["key"] = typed
	}
	delete(s.settingsState.drafts, control.keyDraft)
	return sent
}

// draftParams returns the parameters of a command that sends the typed text of the field of its item as value, and removes the draft from
// the page, so the typed text is not kept after the command runs (docs/spec/settings.md#secret-settings).
func (s *Shell) draftParams(control *SettingsControl) map[string]any {
	w := &s.settingsState
	key := control.item()
	params := make(map[string]any, len(control.Command.Params)+1)
	for name, value := range control.Command.Params {
		params[name] = value
	}
	params["value"] = w.drafts[key]
	delete(w.drafts, key)
	return params
}

// settingsButton draws a button of the settings through the generated controlsButton of the component set (F1987-7.125). A button
// without a command binds none, and a primary button and a small one take the variant and the size of the component set.
func (s *Shell) settingsButton(c *ui.Context, control *SettingsControl) {
	// A button without a variant is the default of the set, secondary (docs/spec/settings.md#controls).
	variant, size := control.variant, "md"
	if variant == "" {
		variant = "secondary"
	}
	if control.Primary {
		variant = "primary"
	}
	if control.small {
		size = "sm"
	}
	command, params := "", any(nil)
	if control.Command != nil {
		command, params = control.Command.Name, control.Command.Params
	}
	if control.draftValue {
		params = func() map[string]any { return s.draftParams(control) }
	}
	// The Add button of a provider sends the typed text of the key field of its row as key, and no key while the field is empty; the
	// draft goes when the command runs, so the window keeps no key (docs/spec/plugins.md#accounts).
	if control.keyDraft != "" {
		params = func() map[string]any { return s.keyDraftParams(control) }
	}
	// An icon-only button has no visible label, so its label is its tip (docs/spec/settings.md#pages).
	tip := ""
	if control.iconOnly {
		tip = control.Label
	}
	s.controlsButton(c, control.Name, command, control.Label, control.item(), tip, control.Icon, params, control.iconOnly, control.Disabled,
		control.On != nil && *control.On, variant, size)
}

// SwatchColors is the color of each part of a theme swatch, the .set-theme of the Theme of the component set
// (docs/spec/settings.md#theme, docs/spec/cases/settings-theme-swatch-tokens.json): the preview box in bg1 with the line edge, the rail
// bar, the two cards in bg2 with the line2 edge and the dot in rail, from the theme of the swatch, and the edge rail and the fill acc-soft
// of the chosen swatch, from the theme of the window.
type SwatchColors struct {
	Preview, PreviewEdge, Rail, Card, CardEdge, Dot, ChosenEdge, ChosenFill ui.Color
}

// NewSwatchColors gives the colors of a swatch whose theme has the palette theme in the shown scheme, in a window of the palette window.
func NewSwatchColors(window, theme Palette) SwatchColors {
	return SwatchColors{
		Preview: theme.Bg1, PreviewEdge: theme.Line, Rail: theme.Rail, Card: theme.Bg2, CardEdge: theme.Line2, Dot: theme.Rail,
		ChosenEdge: window.Rail, ChosenFill: window.AccSoft,
	}
}

// drawSwatch draws a theme with its own colors as the generated settingsThemeSwatch of the spec (docs/spec/settings.md#theme): its preview
// box, rail, and two cards with the dot in the colors of NewSwatchColors; the chosen swatch takes the rail edge on acc-soft of the window.
func (s *Shell) drawSwatch(c *ui.Context, control *SettingsControl, _ settingsPane) {
	// The catalog declares every token of every theme in both schemes (TestTheThemeOfTheViewsHoldsEveryDeclaredThemeToken), so a theme
	// without a palette is a broken declaration, and the draw stops with its error as SchemeOf does.
	palette, err := s.options.Declared.PaletteOf(*control.theme, s.settings.SchemeOf(s.value("mode")), 0, 0)
	if err != nil {
		panic(err)
	}
	colors := NewSwatchColors(s.palette, palette)
	on := control.On != nil && *control.On
	s.settingsThemeSwatch(c, control.Name, control.Command.Name, control.Label, control.item(), control.Command.Params, on, control.Disabled, func() {
		s.settingsThemePreview(c, colors.Preview, colors.PreviewEdge, func() {
			s.settingsThemeRail(c, colors.Rail, func() {})
			s.settingsThemeCard(c, colors.Card, colors.CardEdge, func() {
				s.settingsThemeDot(c, colors.Dot, func() {})
			})
			s.settingsThemeCard(c, colors.Card, colors.CardEdge, func() {})
		})
	})
}

// drawSwitch draws an on and off value as the Toggle of the component set, the .set-toggle of packages/workbench/settings.css: the track
// in edge and the knob in fg at the start while off, the track in rail and the knob in acc-fg at the end while on.
func (s *Shell) drawSwitch(c *ui.Context, control *SettingsControl, pane settingsPane) {
	on := control.On != nil && *control.On
	run := s.binder.Control(c, control.Name, control.Command.Name, control.item())
	body := s.controlsToggle(c, control.Name, control.Label, on, control.Disabled)
	if body.Changed() {
		params := make(map[string]any, len(control.Command.Params)+1)
		for key, param := range control.Command.Params {
			params[key] = param
		}
		// The switch turned over in this frame, so its new state is the other one of the state that it was drawn with.
		params[control.param] = !on
		run(params)
	}
	// The outline of a focused control lies inside its edge (outline-offset of minus the outline width in app.css).
	body.FocusRingOffset(-pane.focusOutline)
}

// settingsSelect draws the select of a setting as the Select of the component set (controlsSelect of docs/spec/components/controls.json):
// a choice per option with its label and its hint in the order of the options, as the page lists them, the text of the chosen choice the
// element core.settings-tab.select-value. A select of a prompt lists the empty value with the prompt text first and shows it while nothing is
// chosen, as the page does (docs/spec/settings.md#status). A side select has the width width of its column; the select of a setting fills
// its column and cuts a long label at its end.
func (s *Shell) settingsSelect(c *ui.Context, control *SettingsControl, width float32) {
	options := make([]RadioChoice, 0, len(control.Options)+1)
	now := control.Value
	if control.prompt != "" {
		options = append(options, RadioChoice{Value: "", Text: control.prompt})
		if now == nil {
			now = text("")
		}
	}
	for _, value := range control.Options {
		options = append(options, RadioChoice{Value: value, Text: control.labels[value], Hint: control.hints[value]})
	}
	box := s.controlsSelect(c, control.Name, control.Name, "core.settings-tab.select-value", control.Label, control.item(), options, now,
		control.Disabled, control.Command.Name, func(value string) map[string]any {
			params := make(map[string]any, len(control.Command.Params)+1)
			for key, param := range control.Command.Params {
				params[key] = param
			}
			if control.param != "" {
				params[control.param] = value
			}
			return params
		})
	if width > 0 {
		box.Width(width).Shrink(0)
	} else {
		box.Grow(1).Shrink(1).MinWidth(0)
	}
}

// drawSettingsTab draws the settings tab into rect of the frame while the tab is in front (settingsTabInFront). The menu stands at the
// left of the rect and the page at its right; the tab has no scrim, no card and no drag (docs/spec/settings.md#opening-and-closing).
func (s *Shell) drawSettingsTab(c *ui.Context, rect ui.Rect) {
	model := s.settingsState.model
	if !s.settingsTabInFront() || model == nil {
		return
	}
	pane := s.readSettingsPane()
	// The tab is settingsTab of the spec, the element core.settings-tab at the rectangle of the work area: the menu and the main column
	// side by side on bg1, in the UI font at set-text and the line height of the chrome (docs/spec/settings.md#pages).
	ui.Box(c).Absolute().Left(rect.X).Top(rect.Y).Size(rect.W, rect.H).Children(func() {
		s.settingsTab(c.Key(Exposed{Name: "core.settings-tab"}), func() {
			s.drawSettingsMenu(c, model, pane)
			// The main column is settingsMain of the spec: the head takes the height of its content, the foot its own height, and the body
			// the room between them.
			s.settingsMain(c, func() {
				width := rect.W - pane.menuW
				s.drawSettingsHead(c, model, width, pane)
				s.drawSettingsBody(c, model, pane)
				s.drawSettingsFoot(c, pane)
			})
		})
	})
}

// exposedBox is a box with an element name that takes no input.
func (s *Shell) exposedBox(c *ui.Context, name, command, item string) ui.Element {
	return ui.Box(c.Key(Exposed{Name: name, Command: command, Item: item}))
}

// drawSettingsToast draws the undo toast, the .set-toast of the web tab: one box of set-toast-h on bg4 with the edge, its text and
// the ghost sm button core.settings-tab.undo, which runs the command core.settings-tab.undo (docs/spec/settings.md#saving-and-undo).
func (s *Shell) drawSettingsToast(c *ui.Context, toast *settingsUndo, pane settingsPane) {
	text := toast.text
	// toastUndo and toastUndoText of the spec draw the row, a status with the text as its label, and its text (F1987-9.22); the place of
	// the foot shrinks to the room that the line of saving leaves, as a flex item of the page does.
	ui.Row(c).Shrink(1).MinWidth(0).Children(func() {
		s.toastUndo(c, "core.settings-tab.toast", text, func() {
			s.toastUndoText(c, text)
			s.settingsButton(c, &SettingsControl{Name: "core.settings-tab.undo", Label: "되돌리기", Command: settingCommand("core.settings-tab.undo", nil),
				kind: controlButton, small: true, variant: "ghost"})
		})
	})
}

// drawSettingsHead draws the head of the page: the title, the description, the badge of the head and the scope tabs, then the folder
// caption of the project scope. Each part is one object of the design and has its own component.
func (s *Shell) drawSettingsHead(c *ui.Context, model *settingsModel, width float32, pane settingsPane) {
	// The head has the height of its content, so the pane below it covers none of its lines (docs/spec/settings.md#pages).
	// The title block and the side of the scope control are the two parts of the head; the side stands beside the title block, its top at
	// the top of the title, with the head gap between them, and wraps below it when the width is short (.set-head of the design).
	// The head ends with a rule line of the border width above the pane (border-bottom of .set-head).
	// The head is settingsPageHead of the spec, as wide as the pane.
	ui.Column(c).Width(width).Shrink(0).Children(func() {
		s.settingsPageHead(c, func() {
			ui.Column(c).Shrink(0).Children(func() {
				if model.pluginHead != nil {
					s.drawPluginHead(c, model.pluginHead, pane)
				} else if model.searchTitle != "" {
					// The head of a search result names the query and the count line (docs/spec/settings.md#search).
					s.settingsPageTitle(c, "core.settings-tab.title", model.searchTitle)
					s.settingsPageDescription(c, "", model.searchLine)
				} else {
					s.drawSettingsTitle(c, pane)
				}
			})
			// The side stacks its parts with no space between them or under them, as the side of the web head (docs/spec/settings.md#page-head).
			s.settingsHeadScope(c, func() {
				if model.headBadge != nil {
					ui.Row(c).FillWidth().Children(func() {
						s.drawControl(c, model.headBadge, pane)
					})
				}
				if len(model.scopes) > 0 {
					s.drawSettingsScopeRow(c, model, pane)
				}
				if model.folder != "" {
					s.settingsHeadFolder(c, "core.settings-tab.folder", model.folder)
				}
			})
		})
	})
}

// generated:begin settingsPageTitle by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPageTitle draws the title of the head of a settings page, the name of a plugin on its page, showing text in the color fg. It is
// the element name.
func (s *Shell) settingsPageTitle(c *ui.Context, name, text string) {
	ui.Text(s.binder.Name(c, name, ""), text).Wrap().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setHeadTitle).FixedLineHeight(lineBox(s.metrics.setHeadTitle, s.metrics.lineHeight)).FontWeight(int(s.options.Declared.ChromeNumber("set-head-title-weight", ""))).LetterSpacing(s.metrics.setHeadTitle * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg).Role(ui.RoleHeading).Level(2)
}

// generated:end settingsPageTitle

// generated:begin settingsPageDescription by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPageDescription draws the description of the head of a settings page, one paragraph whose line breaks stay inside it, showing
// text in the color fg2. A nonempty name exposes the item as the element of that name, whose text the commands read.
func (s *Shell) settingsPageDescription(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, keptLines(text)).Padding(s.metrics.setHeadDescGap, 0, 0, 0).Wrap().MinWidth(0).Shrink(1).MaxWidthPercent(100).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextSm).FixedLineHeight(lineBox(s.metrics.setTextSm, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextSm * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg2).Role(ui.RoleParagraph)
}

// generated:end settingsPageDescription

// generated:begin settingsSectionNote by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSectionNote draws the note line under the box of a section, one paragraph that stands set-desc-after-gap below the box and wraps
// within the reading width, showing text in the color muted. It is no element.
func (s *Shell) settingsSectionNote(c *ui.Context, text string) {
	ui.Text(c, text).Padding(s.metrics.setDescAfterGap, 0, s.metrics.setGrpDGap, s.metrics.setGrpIndent).MaxWidth(s.step("w-reading")).Wrap().MinWidth(0).Shrink(1).MaxWidthPercent(100).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextHelp).FixedLineHeight(lineBox(s.metrics.setTextHelp, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextHelp * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted).Role(ui.RoleParagraph)
}

// generated:end settingsSectionNote

// generated:begin settingsBrowseCount by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsBrowseCount draws the cell of the count line of Browse at the end of its line: a row of no element name, and count draws its
// items.
func (s *Shell) settingsBrowseCount(c *ui.Context, count func()) {
	ui.Row(c).Margin(0, 0, 0, ui.Auto).AlignItems(ui.Stretch).Children(count)
}

// generated:end settingsBrowseCount

// generated:begin settingsBrowseHide by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsBrowseHide draws the switch Hide installed of Browse with its visible text after it, u-4 apart: a row of no element name, and
// items draws its items.
func (s *Shell) settingsBrowseHide(c *ui.Context, items func()) {
	ui.Row(c).AlignItems(ui.Center).Gap(s.step("u-4")).Children(items)
}

// generated:end settingsBrowseHide

// generated:begin settingsBrowseHideText by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsBrowseHideText draws the visible text of the switch Hide installed of Browse, at set-text-sm in fg2, showing text in the color
// fg2. It is no element.
func (s *Shell) settingsBrowseHideText(c *ui.Context, text string) {
	ui.Text(c, text).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextSm).FixedLineHeight(lineBox(s.metrics.setTextSm, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextSm * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg2).Role(ui.RoleParagraph)
}

// generated:end settingsBrowseHideText

// generated:begin settingsBrowseSub by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsBrowseSub draws the line of the maker, the switch and the count of Browse, set-browse-sub-gap apart on one line that wraps: a row
// of no element name, and cells draws its items.
func (s *Shell) settingsBrowseSub(c *ui.Context, cells func()) {
	ui.Row(c).Wrap().AlignContent(ui.Stretch).AlignItems(ui.Center).Gap(s.metrics.setBrowseSubGap).Children(cells)
}

// generated:end settingsBrowseSub

// generated:begin settingsBrowseSort by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsBrowseSort draws the cell of the select Sort of Browse, set-browse-sort-w wide: a row of no element name, and sort draws its
// items.
func (s *Shell) settingsBrowseSort(c *ui.Context, sort func()) {
	ui.Column(c).Shrink(0).Width(s.metrics.setBrowseSortW).Children(sort)
}

// generated:end settingsBrowseSort

// generated:begin settingsBrowseSearch by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsBrowseSearch draws the cell of the search of Browse, which grows from set-browse-search-min: a row of no element name, and field
// draws its items.
func (s *Shell) settingsBrowseSearch(c *ui.Context, field func()) {
	ui.Column(c).Grow(1).Shrink(1).MinWidth(0).Basis(s.metrics.setBrowseSearchMin).MinHeight(0).Children(field)
}

// generated:end settingsBrowseSearch

// generated:begin settingsBrowseTop by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsBrowseTop draws the line of the search and the sort of Browse, set-browse-top-gap apart on one line that wraps: a row of no
// element name, and cells draws its items.
func (s *Shell) settingsBrowseTop(c *ui.Context, cells func()) {
	ui.Row(c).Wrap().AlignContent(ui.Stretch).AlignItems(ui.Center).Gap(s.metrics.setBrowseTopGap).Children(cells)
}

// generated:end settingsBrowseTop

// generated:begin settingsBrowseHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsBrowseHead draws the head of Browse, its line of the search and the sort, the category chips and its line of the maker, the
// switch and the count, u-4 apart: a row of no element name, and lines draws its items.
func (s *Shell) settingsBrowseHead(c *ui.Context, lines func()) {
	ui.Column(c).Gap(s.step("u-4")).Children(lines)
}

// generated:end settingsBrowseHead

// generated:begin settingsHeadText by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsHeadText draws the title block of the page head, the back link of a plugin page, the title and the description, one under the
// other at its start, which wraps inside the head: a row of no element name, and parts draws its items.
func (s *Shell) settingsHeadText(c *ui.Context, parts func()) {
	ui.Column(c).MinWidth(0).AlignItems(ui.Start).Children(parts)
}

// generated:end settingsHeadText

// generated:begin settingsHeadScope by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsHeadScope draws the side of the page head, the scope control or the badge Global only with the folder caption under it, stacked
// at its start with no space between them: a row of no element name, and parts draws its items.
func (s *Shell) settingsHeadScope(c *ui.Context, parts func()) {
	ui.Column(c).MinWidth(0).AlignItems(ui.Start).Children(parts)
}

// generated:end settingsHeadScope
// generated:begin settingsHeadFolder by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsHeadFolder draws the folder caption of the project scope under the scope control, the whole path in the UI mono font at
// set-text-xs in the muted color, breaking after a space, a hyphen and a path separator, showing text in the color muted. It is the element
// name.
func (s *Shell) settingsHeadFolder(c *ui.Context, name, text string) {
	ui.Text(s.binder.Name(c, name, ""), pathBreaks(text)).Label(text).Wrap().MinWidth(0).Shrink(1).MaxWidthPercent(100).Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setTextXs).FixedLineHeight(lineBox(s.metrics.setTextXs, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextXs * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted).Role(ui.RoleParagraph)
}

// generated:end settingsHeadFolder
// generated:begin settingsMenuCount by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsMenuCount draws the plain count at the end of a menu item when no badge tone applies, the description text of the design
// (.c-desc), showing text in the color muted. It is no element.
func (s *Shell) settingsMenuCount(c *ui.Context, text string) {
	ui.Text(c, text).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextHelp).FixedLineHeight(lineBox(s.metrics.setTextHelp, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextHelp * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end settingsMenuCount

// generated:begin settingsSearchCrumb by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSearchCrumb draws the group name above a row of a search result, the page and the group of its setting at set-text-help in fg3 on
// one line that ends with an ellipsis, showing text in the color muted. It is no element.
func (s *Shell) settingsSearchCrumb(c *ui.Context, text string) {
	ui.Text(c, text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextHelp).FixedLineHeight(lineBox(s.metrics.setTextHelp, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextHelp * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted).Role(ui.RoleParagraph)
}

// generated:end settingsSearchCrumb

// generated:begin settingsBrowseTitle by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsBrowseTitle draws the title of the card that opens Browse, at set-text in the weight set-browse-title-weight, showing text in the
// color fg. It is no element.
func (s *Shell) settingsBrowseTitle(c *ui.Context, text string) {
	ui.Text(c, text).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setText).FixedLineHeight(lineBox(s.metrics.setText, s.metrics.lineHeight)).FontWeight(int(s.options.Declared.ChromeNumber("set-browse-title-weight", ""))).LetterSpacing(s.metrics.setText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg).Role(ui.RoleParagraph)
}

// generated:end settingsBrowseTitle

// generated:begin settingsBrowseText by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsBrowseText draws the text of the card that opens Browse, its title over its caption, which takes the width that the button
// leaves: a row of no element name, and items draws its items.
func (s *Shell) settingsBrowseText(c *ui.Context, items func()) {
	ui.Column(c).Grow(1).Basis(0).MinWidth(0).MinHeight(0).Children(items)
}

// generated:end settingsBrowseText

// generated:begin settingsPluginWarnText by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginWarnText draws the text of the warning of the row Requires, at set-text-help in the warn color, which wraps, showing text
// in the color warn. It is no element.
func (s *Shell) settingsPluginWarnText(c *ui.Context, text string) {
	ui.Text(c, text).Wrap().MinWidth(0).Shrink(1).MaxWidthPercent(100).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextHelp).FixedLineHeight(lineBox(s.metrics.setTextHelp, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextHelp * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Warn).Role(ui.RoleParagraph)
}

// generated:end settingsPluginWarnText

// generated:begin settingsPluginWarnMark by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginWarnMark draws the warn mark of the warning of the row Requires, a declared icon set-menu-icon wide in the warn token,
// drawing the declared icon icon in warn, and returns it.
func (s *Shell) settingsPluginWarnMark(c *ui.Context, icon string) ui.Element {
	color := s.palette.Warn
	size := s.metrics.setMenuIcon
	mark := ui.Icon(c, s.declaredIcon(icon, "design")).Size(size, size).Shrink(0).TextColor(color)
	return mark
}

// generated:end settingsPluginWarnMark

// generated:begin settingsPluginWarn by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginWarn draws the warning of the row Requires of an installed plugin, the warn mark and its text u-2 apart on one line: a row
// of no element name, and items draws its items.
func (s *Shell) settingsPluginWarn(c *ui.Context, items func()) {
	ui.Row(c).AlignItems(ui.Center).Gap(s.step("u-2")).Children(items)
}

// generated:end settingsPluginWarn

// generated:begin settingsPluginSections by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginSections draws the read-only chips of the sections that a plugin provides, u-2 apart on one line that wraps: a row of no
// element name, and chips draws its items.
func (s *Shell) settingsPluginSections(c *ui.Context, chips func()) {
	ui.Row(c).Wrap().AlignContent(ui.Stretch).AlignItems(ui.Center).Gap(s.step("u-2")).Children(chips)
}

// generated:end settingsPluginSections
// generated:begin settingsChips by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsChips draws a row of chips and badges in one line, which the page places as one control: u-2 apart, centered across, wrapping at
// its width: a row of no element name, and children draws its items.
func (s *Shell) settingsChips(c *ui.Context, children func()) {
	ui.Row(c).Wrap().AlignContent(ui.Stretch).AlignItems(ui.Center).Gap(s.step("u-2")).Children(children)
}

// generated:end settingsChips

// generated:begin settingsBrowseBox by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsBrowseBox draws the dashed box of the card that opens Browse, its text and its button set-browse-card-gap apart at both ends of
// one line, padded by set-browse-card-pad-y and set-browse-card-pad-x with the corner set-browse-card-r: a row of no element name, and
// items draws its items.
func (s *Shell) settingsBrowseBox(c *ui.Context, items func()) {
	ui.Row(c).Padding(s.metrics.setBrowseCardPadY, s.metrics.setBrowseCardPadX, s.metrics.setBrowseCardPadY, s.metrics.setBrowseCardPadX).AlignItems(ui.Center).Justify(ui.SpaceBetween).Gap(s.metrics.setBrowseCardGap).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).BorderStyle(ui.BorderDashed).Radius(s.metrics.setBrowseCardR).Children(items)
}

// generated:end settingsBrowseBox

// generated:begin settingsBrowseCard by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsBrowseCard draws the card that opens Browse, set-browse-card-mt under what stands above it, holding its dashed box: a row of no
// element name, and box draws its items.
func (s *Shell) settingsBrowseCard(c *ui.Context, box func()) {
	ui.Column(c).Padding(s.metrics.setBrowseCardMt, 0, 0, 0).FillWidth().Children(box)
}

// generated:end settingsBrowseCard

// generated:begin settingsToolFill by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsToolFill draws the free room of the toolbar of Installed, which moves the items after it to the end of the line.
func settingsToolFill(c *ui.Context) {
	ui.Row(c).Grow(1).Children(func() {})
}

// generated:end settingsToolFill

// generated:begin settingsToolSearch by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsToolSearch draws the place of the search in the toolbar of Installed, set-tool-search-w wide: a row of no element name, and items
// draws its items.
func (s *Shell) settingsToolSearch(c *ui.Context, items func()) {
	ui.Row(c).Shrink(0).Width(s.metrics.setToolSearchW).AlignItems(ui.Stretch).Children(items)
}

// generated:end settingsToolSearch

// generated:begin settingsPluginTool by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginTool draws the toolbar of Installed, the search, the filter, the free room and Update all u-4 apart on one line that wraps,
// with u-6 under it: a row of no element name, and items draws its items.
func (s *Shell) settingsPluginTool(c *ui.Context, items func()) {
	ui.Row(c).Wrap().AlignContent(ui.Stretch).Padding(0, 0, s.step("u-6"), 0).FillWidth().AlignItems(ui.Center).Gap(s.step("u-4")).Children(items)
}

// generated:end settingsPluginTool

// generated:begin settingsPluginPage by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginPage draws the column of the parts of a plugin page, the tool row, the card of the rows and the card of Browse, or the box
// and its note, each of which keeps its own space: a row of no element name, and parts draws its items.
func (s *Shell) settingsPluginPage(c *ui.Context, parts func()) {
	ui.Column(c).FillWidth().Children(parts)
}

// generated:end settingsPluginPage

// generated:begin settingsFootSaved by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsFootSaved draws the text of the line of saving, at set-text-help in the muted color on one line, showing text in the color muted.
// It is no element.
func (s *Shell) settingsFootSaved(c *ui.Context, text string) {
	ui.Text(c, text).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextHelp).FixedLineHeight(lineBox(s.metrics.setTextHelp, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextHelp * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end settingsFootSaved

// generated:begin settingsFootOk by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsFootOk draws the ok mark of the line of saving, a declared icon set-menu-icon wide in the ok token, drawing the declared icon
// icon in ok, and returns it.
func (s *Shell) settingsFootOk(c *ui.Context, icon string) ui.Element {
	color := s.palette.Ok
	size := s.metrics.setMenuIcon
	mark := ui.Icon(c, s.declaredIcon(icon, "design")).Size(size, size).Shrink(0).TextColor(color)
	return mark
}

// generated:end settingsFootOk

// generated:begin settingsFootLine by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsFootLine draws the line of saving in the foot, the ok mark and the text u-4 apart on one line: a row of no element name, and
// items draws its items.
func (s *Shell) settingsFootLine(c *ui.Context, items func()) {
	ui.Row(c).Shrink(0).AlignItems(ui.Center).Gap(s.step("u-4")).Children(items)
}

// generated:end settingsFootLine

// generated:begin settingsFoot by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsFoot draws the foot of the settings tab, set-foot-h high on bg1 under a rule line, padded by u-8 at each side, with the line of
// saving at its start and the undo toast at its end: a row of no element name, and items draws its items.
func (s *Shell) settingsFoot(c *ui.Context, items func()) {
	ui.Row(c).Height(s.metrics.setFootH).Shrink(0).Padding(0, s.step("u-8"), 0, s.step("u-8")).FillWidth().AlignItems(ui.Center).Justify(ui.SpaceBetween).Gap(s.step("u-4")).Background(s.palette.Bg1).BorderWidth(s.palette.BorderWidth, 0, 0, 0).BorderColor(s.palette.Rule).Children(items)
}

// generated:end settingsFoot

// generated:begin settingsThemeGrid by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsThemeGrid draws the grid of the theme swatches, as many columns of at least theme-swatch-min-w as the pane holds, which share the
// rest of its width, theme-grid-gap apart, with theme-grid-margin under it: a row of no element name, and swatches draws its items.
func (s *Shell) settingsThemeGrid(c *ui.Context, swatches func()) {
	ui.Grid(c).ColumnTracks(ui.Fr(1).Min(s.metrics.themeSwatchMinW).AutoFill()).Padding(0, 0, s.metrics.themeGridMargin, 0).FillWidth().Gap(s.metrics.themeGridGap).Children(swatches)
}

// generated:end settingsThemeGrid

// generated:begin settingsThemeSwatch by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsThemeSwatch draws one theme swatch, the radio of a theme: its preview over its name in the UI mono font at set-text-xs, fg2, and
// fg at weight 600 with the rail edge on acc-soft while its theme is the chosen one, showing label in the color fg2. It presses the command
// command with params under the element name name.
func (s *Shell) settingsThemeSwatch(c *ui.Context, name, command, label, item string, params any, checked, disabled bool, children func()) ui.Element {
	color, weight, background, edge := s.palette.Fg2, s.weight("weight-regular"), ui.Color{}, ui.Color{}
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleRadio).Label(label).Cursor(ui.CursorPointer).FontWeight(weight).Checked(checked).Disabled(disabled).DimDisabled(false).ShowChildren().Column().AlignItems(ui.Center).Gap(float32(s.options.Declared.ChromeNumber("theme-swatch-gap", "px"))).Padding(float32(s.options.Declared.ChromeNumber("theme-swatch-pad", "px")), float32(s.options.Declared.ChromeNumber("theme-swatch-pad", "px")), float32(s.options.Declared.ChromeNumber("theme-swatch-pad", "px")), float32(s.options.Declared.ChromeNumber("theme-swatch-pad", "px"))).FillWidth().Radius(float32(s.options.Declared.ChromeNumber("theme-swatch-r", "px")))
	s.partFocus(button, button.FocusVisible(), float32(s.options.Declared.ChromeNumber("theme-swatch-r", "px")))
	if disabled {
		button.Opacity(s.step("alpha-4")).Cursor(ui.CursorNotAllowed)
	}
	// The hover draws the background in bg4 (packages/workbench/settings.css .set-theme:hover).
	hovered := button.Hovered()
	if hovered {
		background = s.palette.Bg4
	}
	if checked {
		color, weight, background, edge = s.palette.Fg, s.weight("weight-strong"), s.palette.AccSoft, s.palette.Rail
	}
	button.Background(background).Border(s.palette.BorderWidth, edge)
	button.Children(func() {
		ui.Column(c).FillWidth().Children(children)
		ui.Text(c, label).Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setTextXs).FixedLineHeight(lineBox(s.metrics.setTextXs, s.metrics.lineHeight)).FontWeight(weight).LetterSpacing(s.metrics.setTextXs * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
	})
	return button
}

// generated:end settingsThemeSwatch

// generated:begin settingsThemePreview by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsThemePreview draws the preview box of a theme swatch in the bg1 of its theme with its line edge, which holds the rail bar and the
// two cards: a row of no element name, and children draws its items.
func (s *Shell) settingsThemePreview(c *ui.Context, fill, edge ui.Color, children func()) {
	ui.Row(c).Height(float32(s.options.Declared.ChromeNumber("theme-box-h", "px"))).Padding(float32(s.options.Declared.ChromeNumber("theme-pair-inset", "px")), float32(s.options.Declared.ChromeNumber("theme-pair-inset", "px")), float32(s.options.Declared.ChromeNumber("theme-pair-inset", "px")), float32(s.options.Declared.ChromeNumber("theme-pair-left", "px"))).FillWidth().AlignItems(ui.Stretch).Gap(float32(s.options.Declared.ChromeNumber("theme-pair-gap", "px"))).Background(fill).BorderWidth(float32(s.options.Declared.ChromeNumber("theme-box-border", "px")), float32(s.options.Declared.ChromeNumber("theme-box-border", "px")), float32(s.options.Declared.ChromeNumber("theme-box-border", "px")), float32(s.options.Declared.ChromeNumber("theme-box-border", "px"))).BorderColor(edge).Radius(float32(s.options.Declared.ChromeNumber("theme-box-r", "px"))).Clip().Children(children)
}

// generated:end settingsThemePreview

// generated:begin settingsThemeRail by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsThemeRail draws the rail bar of a theme preview over its start across its height, in the rail of the theme: a row of no element
// name, and children draws its items.
func (s *Shell) settingsThemeRail(c *ui.Context, fill ui.Color, children func()) {
	ui.Row(c).FillHeight().Width(float32(s.options.Declared.ChromeNumber("theme-rail-w", "px"))).AlignItems(ui.Stretch).Background(fill).Absolute().TopPercent(50).Left(0).TranslatePercent(0, -50).Children(children)
}

// generated:end settingsThemeRail

// generated:begin settingsThemeCard by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsThemeCard draws a card of a theme preview in the bg2 of its theme with its line2 edge, which holds the dot of the first card: a
// row of no element name, and children draws its items.
func (s *Shell) settingsThemeCard(c *ui.Context, fill, edge ui.Color, children func()) {
	ui.Row(c).Grow(1).Basis(0).MinWidth(0).MinHeight(0).FillHeight().AlignItems(ui.Stretch).Background(fill).BorderWidth(float32(s.options.Declared.ChromeNumber("theme-box-border", "px")), float32(s.options.Declared.ChromeNumber("theme-box-border", "px")), float32(s.options.Declared.ChromeNumber("theme-box-border", "px")), float32(s.options.Declared.ChromeNumber("theme-box-border", "px"))).BorderColor(edge).Radius(float32(s.options.Declared.ChromeNumber("theme-card-r", "px"))).Children(children)
}

// generated:end settingsThemeCard

// generated:begin settingsThemeDot by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsThemeDot draws the dot of the first card of a theme preview at its bottom end corner, in the rail of the theme: a row of no
// element name, and children draws its items.
func (s *Shell) settingsThemeDot(c *ui.Context, fill ui.Color, children func()) {
	ui.Row(c).Height(float32(s.options.Declared.ChromeNumber("theme-dot", "px"))).Width(float32(s.options.Declared.ChromeNumber("theme-dot", "px"))).AlignItems(ui.Stretch).Background(fill).Radius(float32(s.options.Declared.ChromeNumber("theme-dot", "px")) * 50 / 100).Absolute().Bottom(float32(s.options.Declared.ChromeNumber("theme-dot-inset", "px"))).Right(float32(s.options.Declared.ChromeNumber("theme-dot-inset", "px"))).Children(children)
}

// generated:end settingsThemeDot

// generated:begin settingsPluginRemoval by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginRemoval draws the removal control of an installed plugin page, the button Remove… or, while the removal is asked, the
// buttons Cancel and Remove, u-4 apart on one line: a row of no element name, and buttons draws its items.
func (s *Shell) settingsPluginRemoval(c *ui.Context, buttons func()) {
	ui.Row(c).AlignItems(ui.Center).Gap(s.step("u-4")).Children(buttons)
}

// generated:end settingsPluginRemoval

// generated:begin settingsPluginNeedName by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginNeedName draws the name of a required plugin in the row Requires, or the text None, at set-text-sm, showing text in the
// color fg2. It is no element.
func (s *Shell) settingsPluginNeedName(c *ui.Context, text string) {
	ui.Text(c, text).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextSm).FixedLineHeight(lineBox(s.metrics.setTextSm, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextSm * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg2).Role(ui.RoleParagraph)
}

// generated:end settingsPluginNeedName

// generated:begin settingsPluginNeed by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginNeed draws one required plugin of the row Requires, its name and after it its badge u-2 apart on one line: a row of no
// element name, and items draws its items.
func (s *Shell) settingsPluginNeed(c *ui.Context, items func()) {
	ui.Row(c).AlignItems(ui.Center).Gap(s.step("u-2")).Children(items)
}

// generated:end settingsPluginNeed

// generated:begin settingsPluginNeeds by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginNeeds draws the value of the row Requires of a plugin page before installation, each required plugin with its badge u-4
// apart on one line that wraps, or the name None of a plugin without dependencies: a row of no element name, and needs draws its items.
func (s *Shell) settingsPluginNeeds(c *ui.Context, needs func()) {
	ui.Row(c).Wrap().AlignContent(ui.Stretch).AlignItems(ui.Center).Gap(s.step("u-4")).Children(needs)
}

// generated:end settingsPluginNeeds

// generated:begin settingsSetNew by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSetNew draws the line of the button New set under the set cards, which keeps the button at its own width at the start of the
// line: a row of no element name, and items draws its items.
func (s *Shell) settingsSetNew(c *ui.Context, items func()) {
	ui.Row(c).AlignItems(ui.Center).Children(items)
}

// generated:end settingsSetNew

// generated:begin settingsSetList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSetList draws the list of the sidebar sets of a page, the set cards, the editor of the edited set and the line of the button New
// set, u-4 apart in one column that fills the width of the page: a row of no element name, and items draws its items.
func (s *Shell) settingsSetList(c *ui.Context, items func()) {
	ui.Column(c).FillWidth().Gap(s.step("u-4")).Children(items)
}

// generated:end settingsSetList

// generated:begin settingsSetRowsCard by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSetRowsCard draws a run of miscellaneous rows on the Sets page, clipped in the card color and rail border: a row of no element
// name, and rows draws its items.
func (s *Shell) settingsSetRowsCard(c *ui.Context, rows func()) {
	ui.Column(c).FillWidth().Background(s.palette.Card).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Rail).Radius(float32(s.options.Declared.ChromeNumber("r-sm-ratio", "px"))).Clip().Gap(s.palette.BorderWidth).Dividers(s.palette.BorderWidth, s.palette.Rule).Children(rows)
}

// generated:end settingsSetRowsCard

// generated:begin settingsSetCard by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSetCard draws the card of one sidebar set (.set-row): its body and its actions set-card-gap apart, padded by set-card-pad-y and
// set-card-pad-x, in the rule edge of the set-card-r corner on the background color, the rail edge while the set is edited, a group named
// by the set as the element name labelled by label of the item item: a row, and children draws its items.
func (s *Shell) settingsSetCard(c *ui.Context, name, item, label string, children func(), on bool) {
	row := ui.Row(s.binder.Name(c, name, item)).Padding(float32(s.options.Declared.ChromeNumber("set-card-pad-y", "px")), float32(s.options.Declared.ChromeNumber("set-card-pad-x", "px")), float32(s.options.Declared.ChromeNumber("set-card-pad-y", "px")), float32(s.options.Declared.ChromeNumber("set-card-pad-x", "px"))).FillWidth().AlignItems(ui.Center).Gap(float32(s.options.Declared.ChromeNumber("set-card-gap", "px"))).Background(s.palette.Bg).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Rule).Radius(float32(s.options.Declared.ChromeNumber("set-card-r", "px"))).Role(ui.RoleGroup).Label(label)
	if on {
		row.BorderColor(s.palette.Rail)
	}
	row.Children(children)
}

// generated:end settingsSetCard

// generated:begin settingsSetBody by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSetBody draws the body of a set card, its head over the line of its section chips, set-card-line-gap apart, which takes the rest
// of the card: a row of no element name, and children draws its items.
func (s *Shell) settingsSetBody(c *ui.Context, children func()) {
	ui.Column(c).Grow(1).Basis(0).MinWidth(0).MinHeight(0).Gap(float32(s.options.Declared.ChromeNumber("set-card-line-gap", "px"))).Children(children)
}

// generated:end settingsSetBody

// generated:begin settingsSetHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSetHead draws the head of a set card, its name, its layout badge and its usage line set-card-name-gap apart on a line that wraps:
// a row of no element name, and children draws its items.
func (s *Shell) settingsSetHead(c *ui.Context, children func()) {
	ui.Row(c).Wrap().AlignContent(ui.Stretch).AlignItems(ui.Center).Gap(float32(s.options.Declared.ChromeNumber("set-card-name-gap", "px"))).Children(children)
}

// generated:end settingsSetHead

// generated:begin settingsSetTitle by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSetTitle draws the name of a set on its card in fg at weight 600, broken anywhere, showing text in the color fg. It is no
// element.
func (s *Shell) settingsSetTitle(c *ui.Context, text string) {
	ui.Text(c, text).Wrap().MinWidth(0).Shrink(1).MaxWidthPercent(100).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setText).FixedLineHeight(lineBox(s.metrics.setText, s.metrics.lineHeight)).FontWeight(s.weight("weight-strong")).LetterSpacing(s.metrics.setText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
}

// generated:end settingsSetTitle

// generated:begin settingsSetActions by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSetActions draws the actions of a set card, its buttons or the confirmation of its removal, u-2 apart at its end: a row of no
// element name, and children draws its items.
func (s *Shell) settingsSetActions(c *ui.Context, children func()) {
	ui.Row(c).Shrink(0).AlignItems(ui.Center).Gap(s.step("u-2")).Children(children)
}

// generated:end settingsSetActions

// generated:begin settingsSetConfirm by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSetConfirm draws the confirmation of the removal of a set, its line and the buttons Cancel and Delete u-4 apart: a row of no
// element name, and children draws its items.
func (s *Shell) settingsSetConfirm(c *ui.Context, children func()) {
	ui.Row(c).AlignItems(ui.Center).Gap(s.step("u-4")).Children(children)
}

// generated:end settingsSetConfirm

// generated:begin settingsSetEditor by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSetEditor draws the editor of the edited set (.set-edit): its lines u-4 apart in a box padded by u-6 in the rail edge of the
// small corner of the theme on the card color: a row of no element name, and children draws its items.
func (s *Shell) settingsSetEditor(c *ui.Context, children func()) {
	ui.Column(c).Padding(s.step("u-6"), s.step("u-6"), s.step("u-6"), s.step("u-6")).FillWidth().Gap(s.step("u-4")).Background(s.palette.Card).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Rail).Radius(s.radiusRatio("r-sm-ratio")).Children(children)
}

// generated:end settingsSetEditor

// generated:begin settingsSetEditorLine by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSetEditorLine draws one line of the set editor, its label column and its value column u-6 apart: a row of no element name, and
// children draws its items.
func (s *Shell) settingsSetEditorLine(c *ui.Context, children func()) {
	ui.Row(c).FillWidth().AlignItems(ui.Center).Gap(s.step("u-6")).Children(children)
}

// generated:end settingsSetEditorLine

// generated:begin settingsSetEditorLabel by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSetEditorLabel draws the label column of a line of the set editor, set-label-w wide: a row of no element name, and children draws
// its items.
func (s *Shell) settingsSetEditorLabel(c *ui.Context, children func()) {
	ui.Row(c).Shrink(0).Width(float32(s.options.Declared.ChromeNumber("set-label-w", "px"))).AlignItems(ui.Stretch).Children(children)
}

// generated:end settingsSetEditorLabel

// generated:begin settingsSetEditorValue by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSetEditorValue draws the value column of a line of the set editor, which takes the rest of the line: a row of no element name,
// and children draws its items.
func (s *Shell) settingsSetEditorValue(c *ui.Context, children func()) {
	ui.Column(c).Grow(1).Basis(0).MinWidth(0).MinHeight(0).Children(children)
}

// generated:end settingsSetEditorValue

// generated:begin settingsSetEditorSections by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSetEditorSections draws the sections of the set editor, its chips or the line No sections yet over the select Add section…, u-2
// apart: a row of no element name, and children draws its items.
func (s *Shell) settingsSetEditorSections(c *ui.Context, children func()) {
	ui.Column(c).Gap(s.step("u-2")).Children(children)
}

// generated:end settingsSetEditorSections

// generated:begin settingsSetEditorName by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSetEditorName draws the name of a line of the set editor (.lab) in fg at the caption size and the row name weight, showing text
// in the color fg. It is no element.
func (s *Shell) settingsSetEditorName(c *ui.Context, text string) {
	ui.Text(c, text).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.textCaption()).FixedLineHeight(lineBox(s.textCaption(), s.metrics.lineHeight)).FontWeight(int(s.options.Declared.ChromeNumber("set-row-name-weight", ""))).LetterSpacing(s.textCaption() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
}

// generated:end settingsSetEditorName

// generated:begin settingsAccount by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsAccount draws one account of a plugin (.set-account), a group of its lines u-4 apart: its head, its captions, its error, its
// usage and its buttons as the element name labelled by label of the item item: a row, and children draws its items.
func (s *Shell) settingsAccount(c *ui.Context, name, item, label string, children func()) {
	ui.Column(s.binder.Name(c, name, item)).FillWidth().Gap(s.step("u-4")).Role(ui.RoleGroup).Label(label).Children(children)
}

// generated:end settingsAccount

// generated:begin settingsAccountHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsAccountHead draws the head of an account, its identifier, its kind value and its login badge u-2 apart on a line that wraps: a
// row of no element name, and children draws its items.
func (s *Shell) settingsAccountHead(c *ui.Context, children func()) {
	ui.Row(c).Wrap().AlignContent(ui.Stretch).AlignItems(ui.Center).Gap(s.step("u-2")).Children(children)
}

// generated:end settingsAccountHead

// generated:begin settingsAccountName by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsAccountName draws the identifier of an account in the UI mono font at set-text in fg, showing text in the color fg. It is no
// element.
func (s *Shell) settingsAccountName(c *ui.Context, text string) {
	ui.Text(c, text).Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setText).FixedLineHeight(lineBox(s.metrics.setText, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
}

// generated:end settingsAccountName

// generated:begin settingsAccountKind by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsAccountKind draws the kind value of an account in the UI mono font at set-text-help in fg3, set-account-kind-w wide, with the
// label of the kind as its tooltip, showing text in the color muted. It is the element name.
func (s *Shell) settingsAccountKind(c *ui.Context, name, item, text, tip string) {
	ui.Text(s.binder.Name(c, name, item), text).Width(float32(s.options.Declared.ChromeNumber("set-account-kind-w", "px"))).Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setTextHelp).FixedLineHeight(lineBox(s.metrics.setTextHelp, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextHelp * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted).Tooltip(tip)
}

// generated:end settingsAccountKind

// generated:begin settingsAccountButtons by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsAccountButtons draws the buttons of an account u-2 apart on a line that wraps: a row of no element name, and children draws its
// items.
func (s *Shell) settingsAccountButtons(c *ui.Context, children func()) {
	ui.Row(c).Wrap().AlignContent(ui.Stretch).AlignItems(ui.Center).Gap(s.step("u-2")).Children(children)
}

// generated:end settingsAccountButtons

// generated:begin settingsAccountNew by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsAccountNew draws the form of a new account (.acct-add): the identifier field, the kind select and the button Add u-4 apart, at
// the start of the column: a row of no element name, and children draws its items.
func (s *Shell) settingsAccountNew(c *ui.Context, children func()) {
	ui.Column(c).FillWidth().AlignItems(ui.Start).Gap(s.step("u-4")).Children(children)
}

// generated:end settingsAccountNew

// generated:begin settingsAccountKindBox by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsAccountKindBox draws the box of the kind select of a new account, set-account-kind-w wide: a row of no element name, and children
// draws its items.
func (s *Shell) settingsAccountKindBox(c *ui.Context, children func()) {
	ui.Column(c).Width(float32(s.options.Declared.ChromeNumber("set-account-kind-w", "px"))).Children(children)
}

// generated:end settingsAccountKindBox

// generated:begin settingsAccountKey by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsAccountKey draws the key of an account of a custom provider: its masked field, which fills the line, and its buttons Set and
// Clear u-4 apart, centred on one line: a row of no element name, and children draws its items.
func (s *Shell) settingsAccountKey(c *ui.Context, children func()) {
	ui.Row(c).FillWidth().AlignItems(ui.Center).Gap(s.step("u-4")).Children(children)
}

// generated:end settingsAccountKey

// generated:begin settingsAccountModels by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsAccountModels draws the model mapping of an account of a custom provider, one column of its rows and the add model button u-2
// apart, at the start of the column: a row of no element name, and children draws its items.
func (s *Shell) settingsAccountModels(c *ui.Context, children func()) {
	ui.Column(c).FillWidth().AlignItems(ui.Start).Gap(s.step("u-2")).Children(children)
}

// generated:end settingsAccountModels

// generated:begin settingsAccountModel by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsAccountModel draws one row of the model mapping of an account (.set-account-model): its alias select or field in
// settingsAccountKindBox, its model field, which fills the line, and its remove button u-2 apart, centred on one line, named by its element
// and its row number as the element name labelled by label of the item item: a row, and children draws its items.
func (s *Shell) settingsAccountModel(c *ui.Context, name, item, label string, children func()) {
	ui.Row(s.binder.Name(c, name, item)).FillWidth().AlignItems(ui.Center).Gap(s.step("u-2")).Role(ui.RoleGroup).Label(label).Children(children)
}

// generated:end settingsAccountModel

// generated:begin settingsPluginActions by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginActions draws the actions of a plugin row, its buttons and its switch in one line at the start of the action column of the
// row, set-control-w wide: a row of no element name, and actions draws its items.
func (s *Shell) settingsPluginActions(c *ui.Context, actions func()) {
	ui.Row(c).Shrink(0).Width(s.metrics.setControlW).AlignItems(ui.Center).Gap(s.step("u-4")).Children(actions)
}

// generated:end settingsPluginActions

// generated:begin settingsAccountList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsAccountList draws the list of the account rows of a plugin, or of one row for each plugin of the agent page, one column that
// fills the width of its section: a row of no element name, and rows draws its items.
func (s *Shell) settingsAccountList(c *ui.Context, rows func()) {
	ui.Column(c).FillWidth().Children(rows)
}

// generated:end settingsAccountList

// generated:begin settingsPluginList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginList draws the list of the plugin rows of Installed and of a search result, one column of rows that fills the width of its
// box: a row of no element name, and rows draws its items.
func (s *Shell) settingsPluginList(c *ui.Context, rows func()) {
	ui.Column(c).FillWidth().Gap(s.palette.BorderWidth).Dividers(s.palette.BorderWidth, s.palette.Rule).Children(rows)
}

// generated:end settingsPluginList
// generated:begin settingsPluginRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginRow draws one row of the plugin pages (.c-row of a plugin): a plugin row of Installed, the core update row, the row of an
// outdated sidecar, a row of Browse or the first row of a plugin page before install, a group named label of its lead and its actions,
// set-plugin-row-gap apart, padded by set-plugin-row-pad-y and set-plugin-row-pad-x; the caller gives it its element name: a row of no
// element name, and each nested part draws its items.
func (s *Shell) settingsPluginRow(c *ui.Context, label string, lead, children func()) {
	row := ui.Row(c).Padding(float32(s.options.Declared.ChromeNumber("set-plugin-row-pad-y", "px")), float32(s.options.Declared.ChromeNumber("set-plugin-row-pad-x", "px")), float32(s.options.Declared.ChromeNumber("set-plugin-row-pad-y", "px")), float32(s.options.Declared.ChromeNumber("set-plugin-row-pad-x", "px"))).FillWidth().AlignItems(ui.Center).Gap(float32(s.options.Declared.ChromeNumber("set-plugin-row-gap", "px"))).Role(ui.RoleGroup).Label(label)
	width := row.LayoutBounds().W
	if width > 0 && width < s.step("bp-row-narrow") {
		row.Column().AlignItems(ui.Stretch).Gap(s.step("u-2"))
	}
	row.Draw(func(_ *ui.Painter, box ui.Rect) {
		for _, step := range []float32{s.step("bp-row-narrow")} {
			if (width > 0 && width < step) != (box.W > 0 && box.W < step) {
				c.Invalidate()
				return
			}
		}
	})
	row.Children(func() {
		ui.Row(c).MinWidth(0).Grow(1).Basis(0).MinWidth(0).MinHeight(0).AlignItems(ui.Center).Gap(float32(s.options.Declared.ChromeNumber("set-plugin-lead-gap", "px"))).Children(func() {
			lead()
		})
		children()
	})
}

// generated:end settingsPluginRow
// generated:begin settingsPluginName by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginName draws the name of a catalog plugin in its row of Browse (.bl-n), a button of no frame at set-text in weight-strong in
// fg that opens the page of the plugin, showing label in the color fg. It presses the command command with params under the element name
// name.
func (s *Shell) settingsPluginName(c *ui.Context, name, command, label, item string, params any) ui.Element {
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).AlignItems(ui.Center)
	s.partFocus(button, button.FocusVisible(), 0)
	button.Children(func() {
		ui.Text(c, label).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setText).FixedLineHeight(lineBox(s.metrics.setText, s.metrics.lineHeight)).FontWeight(s.weight("weight-strong")).LetterSpacing(s.metrics.setText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
	})
	return button
}

// generated:end settingsPluginName
// generated:begin settingsPluginPreviewRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginPreviewRow draws the first row of a plugin page before install (.c-row of pluginPreviewC): a group named label of its lead,
// the Mark and the head set-lead-gap apart, and its install button, set-plugin-row-gap apart, padded by set-plugin-row-pad-y and
// set-plugin-row-pad-x: a row of no element name, and each nested part draws its items.
func (s *Shell) settingsPluginPreviewRow(c *ui.Context, label string, lead, children func()) {
	row := ui.Row(c).Padding(float32(s.options.Declared.ChromeNumber("set-plugin-row-pad-y", "px")), float32(s.options.Declared.ChromeNumber("set-plugin-row-pad-x", "px")), float32(s.options.Declared.ChromeNumber("set-plugin-row-pad-y", "px")), float32(s.options.Declared.ChromeNumber("set-plugin-row-pad-x", "px"))).FillWidth().AlignItems(ui.Center).Gap(float32(s.options.Declared.ChromeNumber("set-plugin-row-gap", "px"))).Role(ui.RoleGroup).Label(label)
	width := row.LayoutBounds().W
	if width > 0 && width < s.step("bp-row-narrow") {
		row.Column().AlignItems(ui.Stretch).Gap(s.step("u-2"))
	}
	row.Draw(func(_ *ui.Painter, box ui.Rect) {
		for _, step := range []float32{s.step("bp-row-narrow")} {
			if (width > 0 && width < step) != (box.W > 0 && box.W < step) {
				c.Invalidate()
				return
			}
		}
	})
	row.Children(func() {
		ui.Row(c).MinWidth(0).Grow(1).Basis(0).MinWidth(0).MinHeight(0).AlignItems(ui.Center).Gap(float32(s.options.Declared.ChromeNumber("set-lead-gap", "px"))).Children(func() {
			lead()
		})
		children()
	})
}

// generated:end settingsPluginPreviewRow

// generated:begin settingsPluginOperation by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginOperation draws the wrapped operation caption of a plugin row in muted help size, showing text in the color muted. It is no
// element.
func (s *Shell) settingsPluginOperation(c *ui.Context, text string) {
	ui.Text(c, text).Wrap().MinWidth(0).Shrink(1).MaxWidthPercent(100).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextHelp).FixedLineHeight(lineBox(s.metrics.setTextHelp, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextHelp * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted).Role(ui.RoleParagraph)
}

// generated:end settingsPluginOperation

// generated:begin settingsPluginMeta by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginMeta draws the meta line of a plugin row, its category, its package or key and its version in the mono font on one line
// that the row cuts with an ellipsis, showing text in the color muted. It is no element.
func (s *Shell) settingsPluginMeta(c *ui.Context, text string) {
	ui.Text(c, text).Padding(s.metrics.setPluginMetaGap, 0, 0, 0).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setTextXs).FixedLineHeight(lineBox(s.metrics.setTextXs, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextXs * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted).Role(ui.RoleParagraph)
}

// generated:end settingsPluginMeta

// generated:begin settingsPluginAbout by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginAbout draws the description of a plugin in a row of Browse, one line at set-text-help in the muted color, which ends with
// an ellipsis, showing text in the color muted. It is no element.
func (s *Shell) settingsPluginAbout(c *ui.Context, text string) {
	ui.Text(c, text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextHelp).FixedLineHeight(lineBox(s.metrics.setTextHelp, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextHelp * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted).Role(ui.RoleParagraph)
}

// generated:end settingsPluginAbout

// generated:begin settingsMenuLabel by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsMenuLabel draws the label of a group of the settings menu (the settings, plugins, and plugins-with-settings group names), showing
// text in the color muted. It is no element.
func (s *Shell) settingsMenuLabel(c *ui.Context, text string) {
	ui.Text(c, text).Padding(s.step("u-6"), s.metrics.setMenuItemPadStart, s.step("u-2"), s.metrics.setMenuItemPadStart).Wrap().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.textSmall()).FixedLineHeight(lineBox(s.textSmall(), s.metrics.lineHeight)).FontWeight(s.weight("weight-strong")).LetterSpacing(s.textSmall() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted).Role(ui.RoleParagraph)
}

// generated:end settingsMenuLabel

// drawSettingsTitle draws the title of the page and its description, the caption under the title.
func (s *Shell) drawSettingsTitle(c *ui.Context, pane settingsPane) {
	// The title is the heading core.settings-tab.title, settingsPageTitle of the spec.
	s.settingsPageTitle(c, "core.settings-tab.title", s.pageHeadTitle())
	// The description is one paragraph of no element name, settingsPageDescription of the spec.
	if description := s.pageHeadDescription(); description != "" {
		s.settingsPageDescription(c, "", description)
	}
}

// drawPluginHead draws the head of the page of a plugin as the head of every page (pageHead of the web tab): its back button, its name as
// the title at set-head-title and weight 650, and its description as one paragraph, the element core.settings-tab.plugins.about whose
// line breaks stay inside it (settingsPageDescription; docs/spec/settings.md#plugin-page).
func (s *Shell) drawPluginHead(c *ui.Context, plugin *pluginHead, pane settingsPane) {
	s.drawBackLink(c, plugin.back, pane)
	s.settingsPageTitle(c, "core.settings-tab.title", plugin.name)
	if plugin.about != "" {
		s.settingsPageDescription(c, "core.settings-tab.plugins.about", plugin.about)
	}
}

// drawBackLink draws the back link of a plugin page, settingsBackLink of the spec, at the start of its line (docs/spec/settings.md#plugin-page).
func (s *Shell) drawBackLink(c *ui.Context, control *SettingsControl, pane settingsPane) {
	ui.Row(c).Children(func() {
		s.settingsBackLink(c, control.Name, control.Command.Name, control.Label, control.item(), "settings-left", control.Command.Params)
	})
}

// drawBrowseHead draws the head of Browse, settingsBrowseHead of the spec: the line of the search, which grows, and the select Sort, the
// category chips, and the line of the maker, the switch and the count line at its end (docs/spec/settings.md#browse).
func (s *Shell) drawBrowseHead(c *ui.Context, row settingsRow, pane settingsPane) {
	search, order, category, makers, hide, count := row.controls[0], row.controls[1], row.controls[2], row.controls[3], row.controls[4], row.controls[5]
	s.settingsBrowseHead(c, func() {
		s.settingsBrowseTop(c, func() {
			s.settingsBrowseSearch(c, func() {
				s.drawControl(c, search, pane)
			})
			s.settingsBrowseSort(c, func() {
				s.drawControl(c, order, pane)
			})
		})
		s.drawControl(c, category, pane)
		s.settingsBrowseSub(c, func() {
			s.drawControl(c, makers, pane)
			s.drawControl(c, hide, pane)
			s.settingsBrowseCount(c, func() {
				s.drawControl(c, count, pane)
			})
		})
	})
}

// drawSettingsScopeRow draws the scope segment of the head: one Segmented core.settings-tab.scope that holds one segment of each scope
// (docs/spec/settings.md#page-head).
func (s *Shell) drawSettingsScopeRow(c *ui.Context, model *settingsModel, pane settingsPane) {
	ui.Row(c).FillWidth().Children(func() {
		s.pressedSegments(c, "scope", "설정 범위", model.scopes)
	})
}

// drawSettingsMenu draws the menu at the left of the tab as the menu of the settings design: the search field on top, the group of
// the core pages, the group of the plugin list pages, and the group of the plugins with settings (docs/spec/settings.md#menu).
func (s *Shell) drawSettingsMenu(c *ui.Context, model *settingsModel, pane settingsPane) {
	// The menu is settingsMenu of the spec, one column that scrolls in the height of the tab.
	s.settingsMenu(c, func() {
		s.drawSearchControl(c, model.find)
		group := ""
		for _, control := range model.nav {
			if control.menuGroup != group {
				group = control.menuGroup
				s.settingsMenuLabel(c, group)
			}
			s.drawSettingsNavItem(c, control, pane)
		}
	})
}

// drawSettingsNavItem draws an item of the menu, settingsMenuItem of the spec: its icon, its name, and its badge, count or dot at the
// end (docs/spec/settings.md#menu).
func (s *Shell) drawSettingsNavItem(c *ui.Context, control *SettingsControl, pane settingsPane) {
	on := control.On != nil && *control.On
	s.settingsMenuItem(c, control.Name, control.Command.Name, control.Label, control.item(), control.menuIcon, control.Command.Params, on, func() {
		if control.dot {
			// The dot of an enabled plugin, settingsMenuDot, stands at the end.
			s.settingsMenuDot(c, "core.settings-tab.dot", "사용 중", control.item())
		}
		switch {
		case control.Badge != "" && control.tone != "":
			// A count with a tone is the Badge of the component set, titled with its count (docs/spec/settings.md#menu).
			s.controlsBadge(c, "core.settings-tab.badge", "", control.Badge, "", control.tone, control.Title, false)
		case control.Badge != "":
			// A count without a tone is the plain count settingsMenuCount (docs/spec/settings.md#menu).
			s.settingsMenuCount(c, control.Badge)
		}
	})
}

func (s *Shell) drawSettingsBody(c *ui.Context, model *settingsModel, pane settingsPane) {
	w := &s.settingsState
	key := fmt.Sprint(w.page, w.scope, w.chosen, w.editing)
	if key != w.scrollKey {
		w.scrollKey, w.scroll.X, w.scroll.Y = key, 0, 0
	}
	w.keepReveal()
	// The pane is settingsBody of the spec, the element core.settings-tab.pane: it takes all the room above the foot, so the foot stands
	// at the bottom of the tab however short the page is, and scrolls the groups inside its padding at the position of the tab.
	s.settingsBody(c.Key(Exposed{Name: "core.settings-tab.pane"}), func() {
		for _, group := range model.groups {
			// Only a group that core.settings-tab.nav names is revealed; the card of a plugin has no name, which no request names.
			s.drawSettingsGroup(c, group, pane, w.revealGroup != "" && group.name == w.revealGroup)
		}
	}, &w.scroll)
}

// generated:begin settingsPreview by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPreview draws the box of the look preview, set-preview-height high on bg0 in the rule line at the set-preview-radius corner,
// which lays its two sample cards side by side the gutter apart and inside its edge, so at the gap 0 the cards share one line; a group
// named by its label, which no text shows: a row of no element name, and cards draws its items.
func (s *Shell) settingsPreview(c *ui.Context, label string, cards func()) {
	ui.Row(c).Height(float32(s.options.Declared.ChromeNumber("set-preview-height", "px"))).Padding(s.palette.Gutter(), s.palette.Gutter(), s.palette.Gutter(), s.palette.Gutter()).AlignItems(ui.Stretch).Gap(s.palette.Gutter()).Background(s.palette.Bg0).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Rule).Radius(float32(s.options.Declared.ChromeNumber("set-preview-radius", "px"))).Role(ui.RoleGroup).Label(label).Children(cards)
}

// generated:end settingsPreview

// generated:begin settingsPreviewCard by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPreviewCard draws one sample card of the look preview, which takes an equal share of the width of the box: a column on bg1 in the
// edge line at the radius of a card, square at the seam, clipped to it, that holds the head and the body; at the seam it stands one line
// back over the card before it, so the two share one line: a row of no element name, and children draws its items.
func (s *Shell) settingsPreviewCard(c *ui.Context, children func(), aftersettingspreviewcardinrootseamline bool) {
	row := ui.Column(c).Grow(1).Basis(0).MinWidth(0).MinHeight(0).Background(s.palette.Bg1).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.palette.CardRadius()).Clip()
	if aftersettingspreviewcardinrootseamline {
		row.Margin(0, 0, 0, s.palette.BwBack())
	}
	row.Children(children)
}

// generated:end settingsPreviewCard

// generated:begin settingsPreviewHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPreviewHead draws the head of a sample card of the look preview, the metrics of a card head: head-h high, padded by card-head-pad
// at each side, with the dot of a card head and the name card-head-gap apart, which its caller gives, over its rule line, in the mono font
// of the font setting at card-tab-at-base in fg2: a row of no element name, and children draws its items.
func (s *Shell) settingsPreviewHead(c *ui.Context, children func()) {
	ui.Row(c).Height(s.metrics.headH).Padding(0, s.metrics.cardHeadPad, 0, s.metrics.cardHeadPad).AlignItems(ui.Center).Gap(s.metrics.cardHeadGap).BorderWidth(0, 0, s.palette.BorderWidth, 0).BorderColor(s.palette.Rule).Font(s.fontToken("set-preview-font")).FontSize(s.textAt(s.metrics.cardTabAtBase)).TextColor(s.palette.Fg2).Children(children)
}

// generated:end settingsPreviewHead

// generated:begin settingsPreviewBody by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPreviewBody draws the body of a sample card of the look preview: its sample lines, which keep their line breaks and break no
// line, clipped by the card, padded by set-preview-pad-y and u-6, in the font of the font setting at the size setting with the line
// set-preview-line-height in fg2: a row of no element name, and lines draws its items.
func (s *Shell) settingsPreviewBody(c *ui.Context, lines func()) {
	ui.Column(c).Padding(float32(s.options.Declared.ChromeNumber("set-preview-pad-y", "px")), s.step("u-6"), float32(s.options.Declared.ChromeNumber("set-preview-pad-y", "px")), s.step("u-6")).Clip().Font(s.fontToken("font")).FontSize(float32(s.settings.Value("size").(float64))).LineHeight(float32(s.options.Declared.ChromeNumber("set-preview-line-height", ""))).TextColor(s.palette.Fg2).Children(lines)
}

// generated:end settingsPreviewBody

// generated:begin settingsPreviewName by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPreviewName draws the name in the head of a sample card of the look preview, on one line in the mono font of the font setting at
// card-tab-at-base in fg2, showing text in the color fg2. It is no element.
func (s *Shell) settingsPreviewName(c *ui.Context, text string) {
	ui.Text(c, text).SingleLine().Font(s.fontToken("set-preview-font")).FontSize(s.textAt(s.metrics.cardTabAtBase)).FixedLineHeight(lineBox(s.textAt(s.metrics.cardTabAtBase), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textAt(s.metrics.cardTabAtBase) * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg2)
}

// generated:end settingsPreviewName

// generated:begin settingsPreviewLine by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPreviewLine draws one sample line of the look preview, its spans next to each other with no space between them: a row of no
// element name, and spans draws its items.
func (s *Shell) settingsPreviewLine(c *ui.Context, spans func()) {
	ui.Row(c).AlignItems(ui.Stretch).Children(spans)
}

// generated:end settingsPreviewLine

// generated:begin settingsPreviewSpan by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPreviewSpan draws one span of a sample line of the look preview by its tone: plain in fg2, the color of its body, bold in fg at
// weight-strong, and accent in rail, showing text in the color fg2. It is no element.
func (s *Shell) settingsPreviewSpan(c *ui.Context, text string, tone string) {
	tone = s.choiceOr("settingsPreviewSpan", "tone", tone, "plain", "plain", "bold", "accent")
	color, weight := s.palette.Fg2, s.weight("weight-regular")
	if tone == "bold" {
		color, weight = s.palette.Fg, s.weight("weight-strong")
	}
	if tone == "accent" {
		color = s.palette.Rail
	}
	if tone == "bold" {
		color = s.palette.Fg
	}
	if tone == "accent" {
		color = s.palette.Rail
	}
	ui.Text(c, text).SingleLine().Font(s.fontToken("font")).FontSize(s.textBody()).FixedLineHeight(lineBox(s.textBody(), s.metrics.setPreviewLineHeight)).FontWeight(weight).LetterSpacing(s.textBody() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
}

// generated:end settingsPreviewSpan

// drawSettingsGroup draws a section of a page as the group of the design (.c-grp, .c-grp-t, .c-grp-d): its label in the text color and
// its description above the box (.c-card) that holds its rows, with one edge line between two rows. Every section of every page has
// this drawing, and each group has set-grp-gap under it, the last one too, as the design draws .c-grp (docs/spec/settings.md#pages).
// drawPreview draws the cards of the look preview with the applied values by the parts of the spec (docs/spec/settings.md#look,
// F1987-61.06): the box settingsPreview, two cards settingsPreviewCard side by side, each with its head settingsPreviewHead of the dot of a
// card head and its name, and its body settingsPreviewBody of the sample lines, one row of settingsPreviewSpan of each span; at the seam the
// second card stands one line over the first, as the page draws it after a shown card. The box is a group named label, the label of its
// section, which no text shows.
func (s *Shell) drawPreview(c *ui.Context, label string) {
	// A span of a sample line: its text and its tone of settingsPreviewSpan (the design's b, em and the body text of .card-b).
	type span struct{ text, tone string }
	card := func(name string, after bool, lines ...[]span) {
		s.settingsPreviewCard(c, func() {
			s.settingsPreviewHead(c, func() {
				s.cardHeadDot(c)
				ui.Text(c, name).SingleLine()
			})
			s.settingsPreviewBody(c, func() {
				for _, line := range lines {
					ui.Row(c).Children(func() {
						for _, part := range line {
							s.settingsPreviewSpan(c, part.text, part.tone)
						}
					})
				}
			})
		}, after && s.palette.Seam())
	}
	s.settingsPreview(c, label, func() {
		card("터미널", false, []span{{"~/project1", "bold"}, {" $ sok status", "plain"}}, []span{{"●", "accent"}, {" 3 cards · 2 agents", "plain"}})
		card("브라우저", true, []span{{"localhost:5173", "plain"}}, []span{{"200", "bold"}, {" GET /settings", "plain"}})
	})
}

// drawSettingsGroup draws a group of a page in settingsSection of the spec, a group named after its title, set-grp-gap above the next
// one as the page draws it; a revealed group scrolls its top into view.
func (s *Shell) drawSettingsGroup(c *ui.Context, group settingsGroup, pane settingsPane, reveal bool) {
	if group.preview {
		s.settingsSection(c, group.name, func() { s.drawPreview(c, group.name) })
		return
	}
	inner := pane
	inner.columnGap = pane.boxColumnGap
	s.settingsSection(c, group.name, func() {
		if reveal {
			ui.Box(c).FillWidth().Height(0).ScrollIntoView()
		}
		// The title is the heading core.settings-tab.section-title and the description one paragraph, controlsSectionTitle and
		// controlsSectionDescription of the spec (docs/spec/settings.md#controls).
		if group.name != "" {
			s.controlsSectionTitle(c, "core.settings-tab.section-title", group.name)
		}
		if group.text != "" {
			s.controlsSectionDescription(c, group.text)
		}
		if group.bare {
			s.drawBareRows(c, group.rows, pane, inner)
			return
		}
		if group.browse {
			s.settingsBrowseColumn(c, func() {
				for _, row := range group.rows {
					s.drawSettingsRow(c, row, inner)
				}
			})
			return
		}
		// The tool row of Installed stands before the box and its browse card after it, outside the card of the rows
		// (docs/spec/settings.md#installed).
		rows := group.rows
		var after []settingsRow
		for len(rows) > 0 && rows[0].tool {
			s.drawSettingsRow(c, rows[0], inner)
			rows = rows[1:]
		}
		for len(rows) > 0 && rows[len(rows)-1].browse {
			after = append([]settingsRow{rows[len(rows)-1]}, after...)
			rows = rows[:len(rows)-1]
		}
		// The box is the card of the rows, controlsBox of the spec, a group named after the section, so the rows of a section stay one
		// exposed card. The line between two rows is in the rule color (.c-row of the design).
		label := ""
		if group.name != "" {
			label = group.name + " 카드"
		}
		s.controlsBox(c, label, func() {
			if group.order {
				// The rows of a side list stand directly in the card, as the design's .sl in its .c-card.
				s.drawSideList(c, group.name, rows, inner)
				return
			}
			// The box draws the line between two of its items; a holder of rows draws the lines between its own rows.
			rule := func() {
				s.controlsStepRule(c, func() {})
			}
			draw := func() {
				for index := 0; index < len(rows); {
					row := rows[index]
					// The rows of the setup group stand in its generated part, setupStatus of the spec, with a rule line between two of them
					// (docs/spec/settings.md#agents).
					if row.holder != nil {
						run := rows[index:min(index+row.holds, len(rows))]
						row.holder(c, func() {
							for at, held := range run {
								if at > 0 {
									rule()
								}
								s.drawBoxRow(c, held, pane, inner)
							}
						})
						index += len(run)
						continue
					}
					// The account rows of a plugin stand in the column settingsAccountList of the spec, with a rule line between two of them
					// (docs/spec/settings.md#plugin-page).
					if row.account {
						end := index
						for end < len(rows) && rows[end].account {
							end++
						}
						run := rows[index:end]
						s.settingsAccountList(c, func() {
							for at, account := range run {
								if at > 0 {
									rule()
								}
								if account.accountNew {
									s.drawAccountNew(c, account, pane)
									continue
								}
								s.drawBoxRow(c, account, pane, inner)
							}
						})
						index = end
						continue
					}
					if row.plugin != "" || row.preview {
						// A row of Installed and the first row of a plugin page before install hold their own padding, so the element core.settings-tab.plugin-row is the whole row (.set-plugin-row).
						s.drawSettingsRow(c, row, inner)
					} else {
						s.drawBoxRow(c, row, pane, inner)
					}
					index++
				}
			}
			// The rows of plugins stand in the column settingsPluginList of the spec, as the list of Installed of the page
			// (docs/spec/settings.md#installed).
			if slices.ContainsFunc(rows, func(row settingsRow) bool { return row.plugin != "" }) {
				s.settingsPluginList(c, draw)
				return
			}
			draw()
		})
		for _, row := range after {
			s.drawSettingsRow(c, row, inner)
		}
		// The line under the box of a side list is the design's .lay-cap: the shortcuts of the workspace group, then the badge of the
		// project order and its reset, in one wrapping line (docs/spec/settings.md#order-rows).
		if len(group.keys) > 0 || len(group.caption) > 0 {
			s.controlsKeyLine(c, func() {
				for _, pair := range group.keys {
					s.drawKeyPair(c, pair)
				}
				for _, control := range group.caption {
					s.drawControl(c, control, pane)
				}
			})
		}
		// The note line under the box is the paragraph settingsSectionNote of the spec (docs/spec/settings.md#plugin-page).
		if group.note != "" {
			s.settingsSectionNote(c, group.note)
		}
	})
}

// drawBareRows draws the rows of a group without its card, u-4 apart, as the design's .sets: a set card and the line of the button New
// set stand on the page, and each run of other rows, the editor of the edited set, stands in one card with the padding of a row
// (docs/spec/settings.md#sidebar-sets).
func (s *Shell) drawBareRows(c *ui.Context, rows []settingsRow, pane, inner settingsPane) {
	// The rows stand in the column settingsSetList of the spec, and the button New set in its line settingsSetNew.
	s.settingsSetList(c, func() {
		for index := 0; index < len(rows); {
			if rows[index].setNew {
				s.settingsSetNew(c, func() {
					for _, control := range rows[index].controls {
						s.drawControl(c, control, pane)
					}
				})
				index++
				continue
			}
			if rows[index].editor {
				end := index
				for end < len(rows) && rows[end].editor {
					end++
				}
				s.drawSetEditor(c, rows[index:end], pane)
				index = end
				continue
			}
			if rows[index].card || rows[index].list {
				s.drawSettingsRow(c, rows[index], inner)
				index++
				continue
			}
			end := index
			for end < len(rows) && !rows[end].card && !rows[end].list && !rows[end].setNew && !rows[end].editor {
				end++
			}
			run := rows[index:end]
			s.settingsSetRowsCard(c, func() {
				for _, row := range run {
					s.drawBoxRow(c, row, pane, inner)
				}
			})
			index = end
		}
	})
}

// drawSetEditor draws the lines of the editor of the edited set in the generated settingsSetEditor: each line settingsSetEditorLine
// holds its name settingsSetEditorName, or the caption of a line without a name, in settingsSetEditorLabel and its controls in
// settingsSetEditorValue; the line Sections holds its chips settingsPluginSections, or its caption, over the select Add section… in
// settingsSetEditorSections (docs/spec/settings.md#set-editor).
func (s *Shell) drawSetEditor(c *ui.Context, rows []settingsRow, pane settingsPane) {
	s.settingsSetEditor(c, func() {
		for _, row := range rows {
			s.settingsSetEditorLine(c, func() {
				s.settingsSetEditorLabel(c, func() {
					if row.name != "" {
						s.settingsSetEditorName(c, row.name)
					} else if row.description != "" {
						s.controlsCaption(c, row.description, false, false, false)
					}
				})
				s.settingsSetEditorValue(c, func() {
					controls := func() {
						for _, control := range row.controls {
							s.drawControl(c, control, pane)
						}
					}
					if !row.list {
						ui.Row(c).Children(controls)
						return
					}
					s.settingsSetEditorSections(c, func() {
						if len(row.controls) > 0 {
							s.settingsPluginSections(c, controls)
						} else if row.description != "" {
							s.controlsCaption(c, row.description, false, false, false)
						}
						if row.adder != nil {
							s.drawControl(c, row.adder, pane)
						}
					})
				})
			})
		}
	})
}

// drawAccountNew draws the form of a new account in the generated settingsAccountNew inside the padding of a row of the box: the
// identifier field, the kind select in settingsAccountKindBox and the button Add, then the error line of the identifier
// (docs/spec/settings.md#plugin-page).
func (s *Shell) drawAccountNew(c *ui.Context, row settingsRow, pane settingsPane) {
	ui.Column(c).FillWidth().Padding(pane.rowPadY, pane.rowPadX, pane.rowPadY, pane.rowPadX).Children(func() {
		s.settingsAccountNew(c, func() {
			for _, control := range row.controls {
				if control.accountKind {
					s.settingsAccountKindBox(c, func() { s.drawControl(c, control, pane) })
					continue
				}
				s.drawControl(c, control, pane)
			}
		})
		if row.help != "" {
			s.controlsHelpLine(c, "core.settings-tab.text-error", row.helpKey, func() {
				s.controlsHelpIcon(c, "badge-warn", "no")
				s.controlsHelpText(c, row.help, false)
			}, true)
		}
	})
}

// drawBoxRow draws a row in the box of its section inside the padding of the design's .c-row. The row of a dependent item is the sub row
// of the design (.c-row.sub): it starts set-row-sub-pad inside the box, and a branch line of the line width in the edge color runs from
// the line above the row down to the middle of the row, set-row-sub-branch-x inside the row, and turns toward the row in a corner of
// set-row-sub-branch-r, set-row-sub-branch-w wide (docs/spec/settings.md#dependency-and-validation-rules).
func (s *Shell) drawBoxRow(c *ui.Context, row settingsRow, pane, inner settingsPane) {
	// settingsRow and settingsRowWide carry the padding of a row themselves, so the width of the box decides both their layout and their
	// padding, and a sub row of them starts set-row-sub-pad in at every width; a row of its own kind stands in settingsRowPad, the
	// padding of a row, which a narrow box makes smaller.
	draw := func() {
		if row.padsItself() {
			s.drawSettingsRow(c, row, inner)
			return
		}
		s.settingsRowPad(c, func() { s.drawSettingsRow(c, row, inner) }, row.indent)
	}
	// A sub row stands in the line settingsRowBranch of the spec, which draws its branch.
	if row.indent {
		s.settingsRowBranch(c, draw)
		return
	}
	draw()
}

// padsItself says that drawSettingsRow draws the row as settingsRow or settingsRowWide of the spec, which carry the padding of a row;
// a search crumb stands above its row at its own look, as the page draws it beside the row.
func (row settingsRow) padsItself() bool {
	if row.side || row.card || row.tool || row.browse || row.browseHead || row.status {
		return false
	}
	if row.wide {
		return true
	}
	if len(row.controls) > 0 && row.controls[0].kind == controlCaption && !row.needs {
		return false
	}
	// A setup row is settingsRow of the spec in the line of its part.
	if row.list && len(row.controls) == 1 && row.controls[0].kind == controlSetup {
		return true
	}
	return !row.sections && !row.list && row.plugin == ""
}

// drawSetCard draws a sidebar set as the card of the design's .set-row (settings-36 page 3), the .set-set of the web tab: on the
// background with the rule border, set-card-r round, set-card-pad-y by set-card-pad-x, and set-card-gap between its columns. The name, the
// badges and the section chips fill its first column, and the buttons stand in a second column at the end of the same row. The edge of the
// edited set takes the rail color.
func (s *Shell) drawSetCard(c *ui.Context, row settingsRow, pane settingsPane) {
	// The card and its parts are the generated settingsSetCard, settingsSetBody, settingsSetHead and settingsSetActions; the head is the
	// first line, and each other line wraps its controls as the chips of settingsPluginSections (docs/spec/settings.md#sidebar-sets).
	s.settingsSetCard(c, "core.settings-tab.set-card", row.key, row.name, func() {
		s.settingsSetBody(c, func() {
			for index, line := range row.lines {
				draw := func() {
					for _, control := range line {
						s.drawControl(c, control, pane)
					}
				}
				if index == 0 {
					s.settingsSetHead(c, draw)
				} else {
					s.settingsPluginSections(c, draw)
				}
			}
		})
		s.settingsSetActions(c, func() {
			for _, control := range row.controls {
				s.drawControl(c, control, pane)
			}
		})
	}, row.current)
}

// generated:begin settingsSideList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSideList draws the side list of a sidebar group, a list of its rows that stand directly in the card of the section with no
// border, the rule line between two rows: a row of no element name, and items draws its items.
func (s *Shell) settingsSideList(c *ui.Context, label string, items func()) {
	ui.Column(c).FillWidth().Gap(s.palette.BorderWidth).Dividers(s.palette.BorderWidth, s.palette.Rule).Role(ui.RoleList).Label(label).Children(items)
}

// generated:end settingsSideList
// generated:begin settingsSideRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSideRow draws one row of a side list (.sl-r): its number in set-side-n in the mono font, its side name in set-side-name-w at
// weight-strong, its marks in the width that is left, its controls and then its children, the buttons up and down, u-4 apart, at least
// set-side-row-min-h high as the element name labelled by label of the item item: a row, and each nested part draws its items.
func (s *Shell) settingsSideRow(c *ui.Context, name, item, number, label string, marks, controls, children func()) {
	ui.Row(s.binder.Name(c, name, item)).MinHeight(float32(s.options.Declared.ChromeNumber("set-side-row-min-h", "px"))).Padding(float32(s.options.Declared.ChromeNumber("set-side-pad-y", "px")), float32(s.options.Declared.ChromeNumber("set-side-pad-end", "px")), float32(s.options.Declared.ChromeNumber("set-side-pad-y", "px")), float32(s.options.Declared.ChromeNumber("set-side-pad-start", "px"))).FillWidth().AlignItems(ui.Center).Gap(s.step("u-4")).Role(ui.RoleListItem).Label(label).Children(func() {
		ui.Row(c).Width(float32(s.options.Declared.ChromeNumber("set-side-n", "px"))).Shrink(0).Children(func() {
			ui.Text(c, number).SingleLine().Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setTextXs).FixedLineHeight(lineBox(s.metrics.setTextXs, s.metrics.lineHeight)).FontWeight(s.weight("weight-strong")).LetterSpacing(s.metrics.setTextXs * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
		})
		ui.Row(c).Width(float32(s.options.Declared.ChromeNumber("set-side-name-w", "px"))).Shrink(0).Children(func() {
			ui.Text(c, label).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setText).FixedLineHeight(lineBox(s.metrics.setText, s.metrics.lineHeight)).FontWeight(s.weight("weight-strong")).LetterSpacing(s.metrics.setText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
		})
		ui.Row(c).MinWidth(0).Grow(1).Basis(0).MinWidth(0).MinHeight(0).AlignItems(ui.Center).Gap(s.step("u-4")).Children(func() {
			marks()
		})
		ui.Row(c).Shrink(0).AlignItems(ui.Center).Gap(s.step("u-4")).Children(func() {
			controls()
		})
		children()
	})
}

// generated:end settingsSideRow
// generated:begin settingsSideSelect by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSideSelect draws the column of the set select of a side row, set-order-select-w wide: a row of no element name, and field draws
// its items.
func (s *Shell) settingsSideSelect(c *ui.Context, field func()) {
	ui.Column(c).Shrink(0).Width(float32(s.options.Declared.ChromeNumber("set-order-select-w", "px"))).Children(field)
}

// generated:end settingsSideSelect
// generated:begin settingsSideNote by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSideNote draws the note of a side row, such as the note that a side shows only while its plugin has the focus, in the caption
// size in muted, showing text in the color muted. It is no element.
func (s *Shell) settingsSideNote(c *ui.Context, text string) {
	ui.Text(c, text).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.step("size-caption")).FixedLineHeight(s.step("line-caption")).FontWeight(s.weight("weight-regular")).LetterSpacing(s.step("size-caption") * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end settingsSideNote
// generated:begin settingsSideMoves by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSideMoves draws the buttons up and down of a side row, next to each other with no gap (.sl-mv): a row of no element name, and
// moves draws its items.
func (s *Shell) settingsSideMoves(c *ui.Context, moves func()) {
	ui.Row(c).Shrink(0).AlignItems(ui.Center).Children(moves)
}

// generated:end settingsSideMoves
// drawSideList draws the rows of a side list as the design's .sl (sideList) in the list settingsSideList of the spec, named by label,
// which draws the rule line between two rows (docs/spec/settings.md#order-rows).
func (s *Shell) drawSideList(c *ui.Context, label string, rows []settingsRow, pane settingsPane) {
	s.settingsSideList(c, label, func() {
		for _, row := range rows {
			s.drawSideRow(c, row, pane)
		}
	})
}

// drawSideRow draws a row of a side list as settingsSideRow of the spec, the design's .sl-r: the badges and the note
// (settingsSideNote) as its marks, the set select in settingsSideSelect and each further control as its controls, and the buttons up
// and down in settingsSideMoves.
func (s *Shell) drawSideRow(c *ui.Context, row settingsRow, pane settingsPane) {
	var moves []*SettingsControl
	marks := func() {
		for _, control := range row.controls {
			if control.kind == controlBadge || control.kind == controlMark {
				s.drawControl(c, control, pane)
			}
		}
		if row.note != "" {
			s.settingsSideNote(c, row.note)
		}
	}
	controls := func() {
		for _, control := range row.controls {
			if control.kind == controlBadge || control.kind == controlMark {
				continue
			}
			if control.Name == "core.settings-tab.order" {
				moves = append(moves, control)
				continue
			}
			ui.Row(c).Disabled(control.Disabled).DimDisabled(false).Shrink(0).Children(func() {
				if control.kind == controlSelect {
					s.settingsSideSelect(c, func() { s.settingsSelect(c, control, pane.orderSelectW) })
					return
				}
				s.drawControl(c, control, pane)
			})
		}
	}
	s.settingsSideRow(c, "core.settings-tab.side-row", row.sideItem, row.number, row.name, marks, controls, func() {
		s.drawOrderButtons(c, moves, pane)
	})
}

// drawOrderList draws an Order as settingsOrderList of the spec, a list named by the row, and each row as settingsOrderRow: the number,
// the label with its note and badges, the buttons up and down, and the further controls of a side (F1987-31.03).
func (s *Shell) drawOrderList(c *ui.Context, name string, rows []settingsRow, pane settingsPane) {
	s.settingsOrderList(c, name+" 순서", func() {
		for index, row := range rows {
			// The first row draws no rule line, as the page's :first-child does (F1987-63.01).
			topLine := s.palette.BorderWidth
			if index == 0 {
				topLine = 0
			}
			s.drawOrderRow(c, row, topLine, pane)
		}
	})
}

// drawOrderRow draws one row of an Order through settingsOrderRow of the spec.
func (s *Shell) drawOrderRow(c *ui.Context, row settingsRow, topLine float32, pane settingsPane) {
	var moves, rest []*SettingsControl
	for _, control := range row.controls {
		switch {
		case control.kind == controlBadge || control.kind == controlMark:
		case control.Name == "core.settings-tab.order":
			moves = append(moves, control)
		default:
			rest = append(rest, control)
		}
	}
	marks := func() {
		if row.note != "" {
			s.settingsSideNote(c, row.note)
		}
		for _, control := range row.controls {
			if control.kind == controlBadge || control.kind == controlMark {
				s.drawControl(c, control, pane)
			}
		}
	}
	s.settingsOrderRow(c, "core.settings-tab.order-row", row.number, topLine, row.number, row.name, marks, func() {
		for _, control := range moves {
			s.drawControl(c, control, pane)
		}
	}, func() {
		for _, control := range rest {
			ui.Row(c).Disabled(control.Disabled).DimDisabled(false).Shrink(0).Children(func() {
				if control.kind == controlSelect {
					s.settingsSelect(c, control, pane.orderSelectW)
					return
				}
				s.drawControl(c, control, pane)
			})
		}
	})
}

// drawOrderButtons draws the buttons ↑ and ↓ of a side row in settingsSideMoves, next to each other with no gap, as the design's .sl-mv.
func (s *Shell) drawOrderButtons(c *ui.Context, moves []*SettingsControl, pane settingsPane) {
	if len(moves) == 0 {
		return
	}
	s.settingsSideMoves(c, func() {
		for _, control := range moves {
			s.drawControl(c, control, pane)
		}
	})
}

// drawSlider draws a bounded number as the Slider of the component set, the .set-slider of packages/workbench/settings.css: the range
// core.settings-tab.set and the value box core.settings-tab.number-value with its unit. A drag shows each value in the box and runs the
// command once, with the value at the release, as the page reports a range only on change; a key runs it for each step. A value typed
// into the box runs the command as typed when the box submits or loses the focus, so the store judges it (docs/spec/settings.md#controls).
// snapStep returns value at the nearest multiple of step; a step of zero or less takes the nearest integer. A slider uses it on
// release and on a change, so the stored value is a multiple of the step of its row (docs/spec/settings.md#controls).
func snapStep(value, step float64) float64 {
	if step <= 0 {
		return math.Round(value)
	}
	return math.Round(value/step) * step
}

func (s *Shell) drawSlider(c *ui.Context, control *SettingsControl, pane settingsPane) {
	value, err := strconv.ParseFloat(*control.Value, 64)
	if err != nil {
		s.fail(fmt.Errorf("the setting %s is not a number: %s", control.item(), *control.Value))
		return
	}
	drag := s.sliderDrag
	if drag != nil && drag.item != control.item() {
		drag = nil
	}
	if drag != nil {
		value = drag.value
	}
	s.controlsSlider(c, control.item(), func() {
		s.binder.Control(c, "core.settings-tab.set", control.Command.Name, control.item())
		// The range is the generated controlsSliderRange of the spec: its track, its thumb, its focus ring and its disabled look.
		// Its change keeps the value of a drag, which the box shows, and runs the setting once at the release or a change of the keys
		// with a value that differs from the stored one.
		slider := s.controlsSliderRange(c, "core.settings-tab.set", &value, control.lo, control.hi, control.step, control.item(), control.Disabled, func(moved float64, done bool) {
			moved = snapStep(moved, control.step)
			if !done {
				s.sliderDrag = &sliderDrag{item: control.item(), value: moved}
				return
			}
			s.sliderDrag = nil
			if valueText(moved) != *control.Value {
				s.runControl(control, moved)
			}
		})
		// A canceled press runs no change, so the drag ends with the press.
		if drag := s.sliderDrag; drag != nil && drag.item == control.item() && !slider.Pressed() {
			s.sliderDrag = nil
		}
		shown := *control.Value
		if drag := s.sliderDrag; drag != nil && drag.item == control.item() {
			shown = valueText(drag.value)
		}
		s.drawSliderBox(c, control, shown)
	})
}

// drawSliderBox draws the value box of a Slider: the box controlsSliderValueBox core.settings-tab.number-box, which holds the spin button
// controlsSliderValue core.settings-tab.number-value and the unit controlsSliderUnit. The box shows shown while the person types nothing;
// the keys Up and Down run the value one step away, and none past its bound.
func (s *Shell) drawSliderBox(c *ui.Context, control *SettingsControl, shown string) {
	w := &s.settingsState
	key := control.item()
	value, drafted := w.drafts[key]
	if !drafted {
		value = shown
	}
	s.controlsSliderValueBox(c, "core.settings-tab.number-box", key, func() {
		s.binder.Control(c, "core.settings-tab.number-value", control.Command.Name, key)
		field, step := s.controlsSliderValue(c, "core.settings-tab.number-value", &value, control.Label, control.Disabled)
		if now, err := strconv.ParseFloat(shown, 64); err == nil && step != 0 && !control.Disabled {
			next := math.Min(math.Max(snapStep(now+float64(step)*control.step, control.step), control.lo), control.hi)
			if next != now {
				delete(w.drafts, key)
				s.runControl(control, next)
				return
			}
		}
		if field.Changed() {
			w.drafts[key] = value
			drafted = true
		}
		if drafted && (field.Submitted() || !field.Focused()) {
			delete(w.drafts, key)
			if number, err := strconv.ParseFloat(value, 64); err == nil {
				s.runControl(control, number)
			} else {
				s.runControl(control, value)
			}
		}
		s.controlsSliderUnit(c, control.unit)
	}, control.Label, control.Disabled)
}

// drawSegment draws a segment of two or three listed values as the Segmented of the component set (controlsSegmented): one radio per
// value in the declared order, the current value checked. Each radio runs the setting command with its value.
func (s *Shell) drawSegment(c *ui.Context, control *SettingsControl, pane settingsPane) {
	s.binder.Control(c, control.Name, control.Command.Name, control.item())
	options := make([]RadioChoice, 0, len(control.Options))
	for _, value := range control.Options {
		options = append(options, RadioChoice{Value: value, Text: control.labels[value]})
	}
	s.controlsSegmented(c, "core.settings-tab.segmented", control.Name, control.Label, control.item(), options, control.Value, control.Disabled,
		control.Command.Name, func(value string) map[string]any {
			params := make(map[string]any, len(control.Command.Params)+1)
			for key, param := range control.Command.Params {
				params[key] = param
			}
			if control.param != "" {
				params[control.param] = value
			}
			return params
		})
}

// pressedSegments draws the pressed buttons run of one group as the Segmented of the component set (controlsSegmented): the item of
// each button is <group>:<value>, the button that is on is the checked radio, and a radio runs the command of the run with the params
// of its button.
func (s *Shell) pressedSegments(c *ui.Context, group, label string, run []*SettingsControl) {
	options := make([]RadioChoice, 0, len(run))
	params := make(map[string]map[string]any, len(run))
	var now *string
	for _, control := range run {
		value := strings.TrimPrefix(control.item(), group+":")
		options = append(options, RadioChoice{Value: value, Text: control.Label})
		params[value] = control.Command.Params
		if control.On != nil && *control.On {
			now = &value
		}
	}
	s.controlsSegmented(c, "core.settings-tab.segmented", run[0].Name, label, group, options, now, false, run[0].Command.Name,
		func(value string) map[string]any { return params[value] })
}

// generated:begin settingsBrowseCategory by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsBrowseCategory draws the category chips of Browse, each a pill with its label and count: the box of the role radiogroup under the
// element name name and a radio under the element name choice per choice of options, the one of now checked; item tells the radios of one
// group apart, and press gives the params of the command of a radio with its value. The arrows, Home and End move the focus and choose
// (ui.RadioGroup). A now that is no value and an empty list are reported once, and the group is then disabled with no radio checked.
func (s *Shell) settingsBrowseCategory(c *ui.Context, name, choice, label, item string, options []RadioChoice, now *string, command string, press func(value string) map[string]any) {
	known := false
	for _, option := range options {
		known = known || now != nil && option.Value == *now
	}
	failed := len(options) == 0 || now != nil && !known
	if len(options) == 0 {
		s.partError("settingsBrowseCategory: the options are empty")
	} else if failed {
		s.partError("settingsBrowseCategory: now " + *now + " is no value of the options")
	}
	off := failed
	group := ui.RadioGroup(s.binder.Name(c, name, item), func() {
		for _, option := range options {
			on := !failed && now != nil && option.Value == *now
			button := s.binder.Press(c, choice, command, item+":"+option.Value, press(option.Value)).Role(ui.RoleRadio).Checked(on).Label(option.Text).Cursor(ui.CursorPointer)
			// A choice of its own field Disabled is drawn disabled as the group is (F1987-17.01).
			dead := off || option.Disabled
			if dead {
				button.Disabled(true).DimDisabled(false).Opacity(float32(s.options.Declared.ChromeNumber("set-cat-disabled-opacity", "")))
			}
			color := s.palette.Fg2
			border := s.palette.Edge
			button.Background(s.palette.Bg)
			countColor := s.palette.Muted
			if on {
				button.FontWeight(s.weight("weight-strong"))
				color = s.palette.Fg
				border = faded(s.palette.Rail, s.chromePercent("set-cat-on-border-mix"))
				countColor = s.palette.Fg2
				button.Background(s.palette.AccSoft)
			}
			if !on && !dead && button.Hovered() {
				color = s.palette.Fg
				border = mixed(s.palette.Fg, s.palette.Edge, s.chromePercent("set-hover-edge-mix"))
			}
			size := s.metrics.setTextSm
			button.Row().Height(s.metrics.setCatH).Padding(0, s.metrics.setCatPadX, 0, s.metrics.setCatPadX).Gap(s.metrics.setCatGap).Radius(s.metrics.setCatR).Border(s.palette.BorderWidth, border).AlignItems(ui.Center).FontSize(size).Children(func() {
				if option.Icon != "" {
					ui.Icon(c, s.designIcon(option.Icon)).Size(s.metrics.setMenuIcon, s.metrics.setMenuIcon).Shrink(0).TextColor(color)
				}
				text := ui.Text(c, option.Text).NoWrap().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(size).TextColor(color)
				if on {
					text.FontWeight(s.weight("weight-strong"))
				}
				ui.Text(c, strconv.Itoa(option.Count)).NoWrap().Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setCatCountSize).TextColor(countColor)
			})
		}
	}).Row().Wrap().Gap(s.metrics.setBrowseCatsGap)
	if label != "" {
		group.Label(label)
	}
}

// generated:end settingsBrowseCategory

// drawToolbar draws a toolbar row, the head of the page nav:installed in the settings design: one wrapping line with the gap u-4 and the margin
// u-6 under it. A search is set-tool-search-w wide, the pressed buttons that follow one another are the choices of one Segmented,
// and the room that is left stands before the other buttons, so they end at the end of the line.
// drawBrowseCard draws the browse card of Installed as the web .set-browse-card: one line of the title and its text on the left and the
// button on the right, set-browse-card-gap apart, in a dashed box of the line2 token with the radius set-browse-card-r, the padding
// set-browse-card-pad-y and set-browse-card-pad-x, and the space set-browse-card-mt above it (docs/spec/settings.md#installed).
func (s *Shell) drawBrowseCard(c *ui.Context, row settingsRow, pane settingsPane) {
	// The card, its dashed box, its text and its title are settingsBrowseCard, settingsBrowseBox, settingsBrowseText and
	// settingsBrowseTitle of the spec; the caption is the .set-caption of the muted token at text-caption.
	s.settingsBrowseCard(c, func() {
		s.settingsBrowseBox(c, func() {
			s.settingsBrowseText(c, func() {
				s.settingsBrowseTitle(c, row.name)
				s.controlsCaption(c, row.description, false, false, false)
			})
			for _, control := range row.controls {
				s.drawControl(c, control, pane)
			}
		})
	})
}

func (s *Shell) drawToolbar(c *ui.Context, row settingsRow, pane settingsPane) {
	// The toolbar, the place of its search and its free room are settingsPluginTool, settingsToolSearch and settingsToolFill of the spec
	// (docs/spec/settings.md#installed).
	s.settingsPluginTool(c, func() {
		controls := row.controls
		filled := false
		for len(controls) > 0 {
			control := controls[0]
			switch {
			case control.searchable:
				s.settingsToolSearch(c, func() { s.drawControl(c, control, pane) })
				controls = controls[1:]
			case control.On != nil:
				end := 1
				for end < len(controls) && controls[end].On != nil {
					end++
				}
				run := controls[:end]
				// The item of a choice is <group>:<value>, and the box takes the group as its item, as the web box takes its key.
				group, _, found := strings.Cut(run[0].item(), ":")
				if !found {
					panic(fmt.Sprintf("the item %q of a choice has no group separator", run[0].item()))
				}
				s.pressedSegments(c, group, "", run)
				controls = controls[end:]
			default:
				if !filled {
					settingsToolFill(c)
					filled = true
				}
				s.drawControl(c, control, pane)
				controls = controls[1:]
			}
		}
	})
}

// drawStepper draws a stepper, the segment − [number unit] +: each button runs the setting command with the value one step lower or
// higher, and is disabled at the bound it would pass. The number box takes a typed value as typed and runs the command when it submits
// or loses the focus; the store refuses a value it does not accept (docs/spec/settings.md#controls). Its parts are the components
// controlsNumber, controlsStepButton, controlsStepRule, controlsStepValue, controlsStepUnit and controlsStepUnitText of
// docs/spec/components/controls.json; this method only composes them and runs their commands.
func (s *Shell) drawStepper(c *ui.Context, control *SettingsControl, pane settingsPane) {
	value, err := strconv.ParseFloat(*control.Value, 64)
	if err != nil {
		s.fail(fmt.Errorf("the setting %s is not a number: %s", control.item(), *control.Value))
		return
	}
	s.binder.Control(c, control.Name, control.Command.Name, control.item())
	down, up := stepperTargets(value, control.step, control.lo, control.hi)
	s.controlsNumber(c, "core.settings-tab.stepper", control.item(), func() {
		s.drawStepButton(c, control, "−", "down", value <= control.lo, down)
		s.controlsStepRule(c, func() {
			s.drawStepNumber(c, control, value, down, up)
		})
		if control.unit != "" {
			s.controlsStepUnit(c, func() {
				s.controlsStepUnitText(c, control.unit)
			})
		}
		s.drawStepButton(c, control, "+", "up", value >= control.hi, up)
	}, control.Label, control.Disabled)
}

// drawStepNumber draws the number of a stepper, controlsStepValue. A value that the person types is sent as typed, so the store judges it.
// The keys Up and Down of the number run the step of the − or + button, and none past its bound.
func (s *Shell) drawStepNumber(c *ui.Context, control *SettingsControl, value, down, up float64) {
	w := &s.settingsState
	key := control.item()
	text, drafted := w.drafts[key]
	if !drafted {
		text = *control.Value
	}
	// The number is exposed as core.settings-tab.number-value with the setting key, as the web page does.
	s.binder.Control(c, "core.settings-tab.number-value", control.Command.Name, control.item())
	field, step := s.controlsStepValue(c, "core.settings-tab.number-value", &text, control.Label, control.Disabled)
	switch {
	case step < 0 && value > control.lo:
		delete(w.drafts, key)
		s.runControl(control, down)
		return
	case step > 0 && value < control.hi:
		delete(w.drafts, key)
		s.runControl(control, up)
		return
	}
	if field.Changed() {
		w.drafts[key] = text
		drafted = true
	}
	if drafted && (field.Submitted() || !field.Focused()) {
		delete(w.drafts, key)
		if number, err := strconv.ParseFloat(text, 64); err == nil {
			s.runControl(control, number)
		} else {
			s.runControl(control, text)
		}
	}
}

// drawStepButton draws one step of a stepper, controlsStepButton; its item is the setting key and the direction, and it runs the
// setting command with next. A step at its bound, or in a disabled stepper, is disabled and takes no press.
func (s *Shell) drawStepButton(c *ui.Context, control *SettingsControl, mark, direction string, atBound bool, next float64) {
	params := make(map[string]any, len(control.Command.Params)+1)
	for key, param := range control.Command.Params {
		params[key] = param
	}
	if control.param != "" {
		params[control.param] = next
	}
	s.controlsStepButton(c, control.Name, control.Command.Name, mark, control.item()+":"+direction, params, atBound || control.Disabled)
}

// fieldErrorColor is the error token: the help error of a field and the border of an invalid field, which the design draws with --err.
func (s *Shell) fieldErrorColor() ui.Color {
	return s.palette.No
}

// drawTextControl draws a one-line field. A setting takes its text when the field submits or loses the focus, as the change
// of an input does, and the search takes each change.
func (s *Shell) drawTextControl(c *ui.Context, control *SettingsControl) {
	w := &s.settingsState
	key := control.item()
	if control.searchable {
		s.drawSearchControl(c, control)
		return
	}
	value, drafted := w.drafts[key]
	if !drafted {
		value = *control.Value
	}
	// The field and its empty line form one column; the line shows while the text is empty (docs/spec/settings.md#sidebar-sets).
	ui.Box(c).Grow(1).Basis(0).Children(func() {
		s.binder.Control(c, control.Name, control.Command.Name, key)
		// The field fills the width of its column at the input height. The basis of a plain field is its width in a row, so in this
		// column the field takes the input height as its basis, and a long maximum length does not make it tall.
		// The field of the spec (controlsTextInput): the set-input look at the input height, the mono font of an address field, the mask
		// of a secret and the error edge of a value that the validate line refuses (docs/spec/settings.md#controls). A masked field hides
		// what it holds: its text stays in the draft until Enter or its set button runs the command, never on blur.
		pane := s.readSettingsPane()
		// The field checks the value after the key of the frame, so the error edge shows in the frame of the key (F1987-7.79).
		refused := func(text string) bool { return control.validate != nil && control.validate(text) != "" }
		field := s.controlsTextInput(c, control.Name, &value, control.Label, key, control.masked, control.mono, refused, false, 0, 0).Basis(pane.fieldH)
		if field.Changed() {
			// A field of a maxLength holds that many characters, Unicode scalar values: its value holds no text that an input method
			// composes, which the composition commits when it ends, so the cut never splits a composed syllable
			// (docs/spec/settings.md#controls).
			if control.maxLength > 0 && !field.Composing() {
				value = cutAtLength(value, control.maxLength)
			}
			w.drafts[key] = value
			drafted = true
		}
		// An invalid value draws the field with the error border and its line in the error token, as .set-input--invalid and
		// .set-help--err of the design do (docs/spec/settings.md#controls).
		// The error line of the field is the generated controlsHelpLine, shown while the validate line gives a message.
		if control.validate != nil {
			message := control.validate(value)
			s.controlsHelpLine(c, "core.settings-tab.text-error", key, func() {
				s.controlsHelpIcon(c, "badge-warn", "no")
				s.controlsHelpText(c, message, false)
			}, message != "")
		}
		// The key field of the new account row keeps its text as the key that the Add button sends; Enter runs the add as the button does, and the draft goes
		// with it (docs/spec/plugins.md#accounts).
		if control.draftKey {
			if field.Submitted() && !control.blocked {
				s.binder.run(control.Command.Name, s.keyDraftParams(control))
			}
			return
		}
		if drafted && (field.Submitted() || (!control.masked && !field.Focused())) {
			// A value that the validate line rejects is not stored, as the web Text does: the draft stays with its line and no command runs
			// (docs/spec/settings.md#controls).
			if control.validate == nil || control.validate(value) == "" {
				delete(w.drafts, key)
				s.runControl(control, value)
			}
		}
	})
}

// drawSearchControl draws the Search of the settings design (.c-search and .c-kbd) from the spec: the box controlsSearchBox
// core.settings-tab.search-box, which draws the border, the hover and the focus of its field, holds the search icon controlsSearchIcon,
// the bare field controlsSearchField and the key hint controlsSearchKey at the end (F1987-7.87). The box is keyed by the element name of
// its field, or by the key of the search field of a plugin. The design draws no clear control, so the field has none and the end of the
// box stays free for the hint. Escape empties the field, as it empties a search field of the browser.
func (s *Shell) drawSearchControl(c *ui.Context, control *SettingsControl) {
	value := *control.Value
	tab := &s.settingsState
	if draft, drafted := tab.drafts[control.draft]; control.draft != "" && drafted {
		value = draft
	}
	// A plugin Search keeps its text as the draft of the settings tab; the search of the menu keeps it in its own state.
	set := func(text string) {
		if control.draft != "" {
			tab.drafts[control.draft] = text
			s.settingsInputsChanged()
		}
		s.runControl(control, text)
	}
	item := control.Name
	if control.Name == "core.settings-tab.item-search" {
		item = control.item()
	}
	s.controlsSearchBox(c, "core.settings-tab.search-box", item, func() {
		s.controlsSearchIcon(c)
		s.binder.Control(c, control.Name, control.Command.Name, control.item())
		field := s.controlsSearchField(c, control.Name, &value, control.Label, control.Label)
		if field.Changed() {
			set(value)
		}
		if value != "" && field.Shortcut(0, ui.KeyEscape) {
			set("")
		}
		if control.kbd != "" {
			s.controlsSearchKey(c, func() { s.controlsSearchKeyText(c, control.kbd) })
		}
	}, control.Label)
}

// drawSetupRow draws the name, state, file and optional action of a setup part. The error of a part shows in the error toast.
func (s *Shell) drawSetupRow(c *ui.Context, control *SettingsControl, pane settingsPane) {
	row := control.setup
	// The row is settingsRow of the spec: the name in its label area, and the state, the file and the action in its control column,
	// which starts at the same x as the controls of every row and follows the breakpoints of a narrow box.
	s.exposedBox(c, control.Name, "", control.item()).FillWidth().Role(ui.RoleGroup).Label(control.Label).Children(func() {
		s.settingsRow(c, func() {
			if row.name != "" {
				s.controlsRowName(c, row.name)
			}
		}, func() {
			s.setupControl(c, func() {
				// A failed part keeps a state label; the error text shows in the error toast.
				// The state is the badge of the design: its label and tone come from the part (docs/spec/settings.md#agents).
				label, tone := row.state, row.tone
				if row.failed {
					label, tone = "오류", "err"
				}
				if label != "" {
					s.controlsBadge(c, "", "", label, "", tone, "", false)
				}
				s.setupFile(c, row.file)
			})
			if row.action != nil {
				s.settingsButton(c, row.action)
			}
		}, func() {}, false)
	})
}

// drawAccountRow draws a row of the group Accounts: the line of the account, its usage lines, and its controls in one line.
func (s *Shell) drawAccountRow(c *ui.Context, control *SettingsControl, pane settingsPane) {
	row := control.account
	// The row and its parts are the generated settingsAccount, settingsAccountHead, settingsAccountName, settingsAccountKind and
	// settingsAccountButtons; its lines are captions of the component set (docs/spec/settings.md#plugin-page).
	s.settingsAccount(c, control.Name, control.item(), control.Label, func() {
		s.settingsAccountHead(c, func() {
			s.settingsAccountName(c, row.id)
			s.settingsAccountKind(c, "core.settings-tab.account-kind-value", control.item(), row.kind, accountKindTip(row))
			s.drawControl(c, row.login, pane)
		})
		for _, line := range row.detail {
			s.controlsCaption(c, line, false, false, false)
		}
		if row.source != nil {
			s.drawControl(c, row.source, pane)
		}
		// The failure of the last status run is the error line of the row: a status text in the error color.
		if row.error != "" {
			s.controlsHelpLine(c, "core.settings-tab.text-error", control.item(), func() {
				s.controlsHelpText(c, row.error, false)
			}, true)
		}
		for _, line := range row.usage {
			s.controlsCaption(c, line, false, false, false)
		}
		// The key of an account of a custom provider and its model rows are the generated settingsAccountKey, settingsAccountModels and
		// settingsAccountModel; the alias of a row stands in settingsAccountKindBox, and the error line of a row under it
		// (docs/spec/plugins.md#accounts).
		if row.key != nil {
			s.settingsAccountKey(c, func() {
				for _, item := range row.key {
					s.drawControl(c, item, pane)
				}
			})
		}
		if row.models != nil {
			s.settingsAccountModels(c, func() {
				for _, line := range row.models.rows {
					s.settingsAccountModel(c, line.row.Name, line.row.item(), line.row.Label, func() {
						s.settingsAccountKindBox(c, func() { s.drawControl(c, line.alias, pane) })
						s.drawControl(c, line.model, pane)
						s.drawControl(c, line.remove, pane)
					})
					if line.error != "" {
						s.controlsHelpLine(c, "core.settings-tab.text-error", line.errorKey, func() {
							s.controlsHelpIcon(c, "badge-warn", "no")
							s.controlsHelpText(c, line.error, false)
						}, true)
					}
				}
				s.drawControl(c, row.models.add, pane)
			})
		}
		s.settingsAccountButtons(c, func() {
			for _, item := range row.controls {
				s.drawControl(c, item, pane)
			}
		})
	})
}

// drawSettingsFoot draws the foot of the tab, the .set-foot of the web tab on bg1 under its top rule (.c-foot of the design): the icon
// badge-ok in the ok tone and the saved note of docs/spec/settings.md#saving-and-undo at its start, then the undo toast at its end while
// one is shown (docs/spec/settings.md#saving-and-undo).
func (s *Shell) drawSettingsFoot(c *ui.Context, pane settingsPane) {
	// The foot, its line, the ok mark and the text are settingsFoot, settingsFootLine, settingsFootOk and settingsFootSaved of the spec.
	s.settingsFoot(c.Key(settingsFootRow{}), func() {
		s.settingsFootLine(c, func() {
			s.settingsFootOk(c, "badge-ok")
			s.settingsFootSaved(c, "바꾼 값은 바로 저장된다")
		})
		if toast := s.settingsState.undo; toast != nil {
			holder := ui.Box(c).Children(func() {
				s.drawSettingsToast(c, toast, pane)
			})
			s.errors.Hold(toast.id, holder.Hovered() || holder.FocusWithin())
		}
	})
}

// drawStatusList draws a Status as the wide row of the design: its label area over the list (.set-status), a box of the rule border and
// set-status-r corner whose rows (.set-status__row) stand on the background with a rule line between two rows. A row is the badge in the
// column set-status-badge-w wide, its label at set-text and weight 550 over its path, which ends with … when it does not fit, and the
// item command button core.settings-tab.button at its end (docs/spec/settings.md#declarations).
func (s *Shell) drawStatusList(c *ui.Context, row settingsRow, pane settingsPane) {
	ui.Column(c).FillWidth().Gap(pane.rowGap).Children(func() {
		if row.name != "" || row.description != "" {
			ui.Row(c).FillWidth().Children(func() { s.drawLabelArea(c, row.name, row.description, pane) })
		}
		// A Status without rows draws no list: the box of the design holds rows, and an empty box is a line that the design does not show.
		if len(row.controls) == 0 {
			return
		}
		// The box is settingsStatusList of the spec, a list named by the item, which draws the rule line between two rows (F1987-8.83).
		s.settingsStatusList(c, row.name, func() {
			for _, control := range row.controls {
				line := control.status
				// The row is settingsStatusRow of the spec: the badge column, the label over the path, its tooltip, and the action (F1987-31.01).
				s.settingsStatusRow(c, control.Name, control.item(), line.label, line.path, func() { s.drawControl(c, line.badge, pane) }, func() {
					if line.action != nil {
						s.drawControl(c, line.action, pane)
					}
				})
			}
		})
	})
}

// drawKeyPair draws one item of a key line (KeyLine, docs/spec/settings.md#order-rows): controlsKeyItem of the spec, which holds the key
// box controlsKeyBox and its label controlsKeyText.
func (s *Shell) drawKeyPair(c *ui.Context, pair keyPair) {
	s.controlsKeyItem(c, func() {
		s.controlsKeyBox(c, pair.key)
		s.controlsKeyText(c, " "+pair.label)
	})
}

// designIcon is the declared icon name in its box and shape at the named stroke design of the settings design, the designIcon of
// packages/workbench/icons.js.
func (s *Shell) designIcon(name string) *ui.SVG {
	return s.declaredIcon(name, "design")
}

// badgeTones are the tones of the Badge, one table for every badge that the window draws: those of the Badge of the view component kit
// (docs/spec/plugins.md#view-component-kit) and of the form component set (docs/spec/settings.md#controls).
var badgeTones = []string{"ok", "warn", "err", "acc", "neutral"}

// cutAtLength returns the first most characters of text, Unicode scalar values (docs/spec/text-limits.md#unit), or text when it has
// no more.
func cutAtLength(text string, most int) string {
	if utf8.RuneCountInString(text) <= most {
		return text
	}
	return string([]rune(text)[:most])
}

// generated:begin settingsMenuDot by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsMenuDot draws the ok dot at the end of a menu item of an enabled plugin as the element name of the item item with the role image
// and the label label, and returns it.
func (s *Shell) settingsMenuDot(c *ui.Context, name, label, item string) ui.Element {
	fill := s.palette.Ok
	diameter := s.step("u-3")
	return ui.Box(s.binder.Name(c, name, item)).Size(diameter, diameter).Radius(diameter / 2).Shrink(0).Background(fill).Role(ui.RoleImage).Label(label).Tooltip(label)
}

// generated:end settingsMenuDot
// generated:begin settingsBackLink by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsBackLink draws the back link above the title of a plugin page, the arrow and the name of the page it returns to in the accent,
// underlined under the pointer (.vs-link, .bl-back), showing label in the color rail. It presses the command command with params under the
// element name name.
func (s *Shell) settingsBackLink(c *ui.Context, name, command, label, item, icon string, params any) ui.Element {
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).AlignItems(ui.Center).Gap(s.step("u-4")).Padding(s.metrics.setBackPadY, 0, s.metrics.setBackPadY, 0).Margin(0, 0, s.metrics.setBackSpace, 0)
	s.partFocus(button, button.FocusVisible(), 0)
	// The hover draws underlines it (docs/design/settings-projects-plugins.html:386 .vs-link:hover).
	hovered := button.Hovered()
	button.Children(func() {
		ui.Icon(c, s.declaredIcon(icon, "design")).Size(s.metrics.setMenuIcon, s.metrics.setMenuIcon).TextColor(s.palette.Rail)
		labelText := ui.Text(c, label).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextSm).FixedLineHeight(lineBox(s.metrics.setTextSm, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextSm * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Rail)
		if hovered {
			labelText.Underline()
		}
	})
	return button
}

// generated:end settingsBackLink
// generated:begin settingsMenu by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsMenu draws the side menu of the settings tab (.c-nav): the search field on top, then the label and the items of each group, in
// one column that scrolls: a row of no element name, and children draws its items.
func (s *Shell) settingsMenu(c *ui.Context, children func()) {
	ui.Scroll(c).Shrink(0).FillHeight().Padding(s.metrics.setMenuPadY, s.metrics.setMenuPadX, s.metrics.setMenuPadY, s.metrics.setMenuPadX).Width(s.metrics.setMenuW).Gap(s.metrics.setMenuGap).Background(s.palette.Card).BorderWidth(0, s.palette.BorderWidth, 0, 0).BorderColor(s.palette.Rule).Children(children)
}

// generated:end settingsMenu
// generated:begin settingsMenuItem by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsMenuItem draws one item of the settings menu (.c-nav-i): its icon, its page name and its end, a badge, a count or a dot; on bg4
// in fg under the pointer and bold in fg on acc-soft while it is the shown page, showing label in the color fg2. It presses the command
// command with params under the element name name.
func (s *Shell) settingsMenuItem(c *ui.Context, name, command, label, item, icon string, params any, selected bool, end func()) ui.Element {
	color, weight, background := s.palette.Fg2, s.weight("weight-regular"), ui.Color{}
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).FontWeight(weight).ShowChildren().Shrink(0).AlignItems(ui.Center).Gap(s.step("u-4")).Padding(0, s.step("u-4"), 0, s.metrics.setMenuItemPadStart).FillWidth().Radius(s.metrics.setR)
	s.partFocus(button, button.FocusVisible(), s.metrics.setR)
	button.Height(s.metrics.setMenuItemH)
	// The hover draws the label in the token fg and the background in bg4 (docs/design/settings-projects-plugins.html:300 .c-nav-i:hover).
	hovered := button.Hovered() && !selected
	if hovered {
		color, background = s.palette.Fg, s.palette.Bg4
	}
	if selected {
		color, weight, background = s.palette.Fg, s.weight("weight-strong"), s.palette.AccSoft
	}
	button.Background(background)
	button.Children(func() {
		ui.Icon(c, s.declaredIcon(icon, "design")).Size(s.metrics.setMenuIcon, s.metrics.setMenuIcon).TextColor(color)
		ui.Text(c, label).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setText).FixedLineHeight(lineBox(s.metrics.setText, s.metrics.lineHeight)).FontWeight(weight).LetterSpacing(s.metrics.setText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
		ui.Row(c).Margin(0, 0, 0, ui.Auto).AlignItems(ui.Center).Children(end)
	})
	return button
}

// generated:end settingsMenuItem
// generated:begin settingsTab by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsTab draws the settings tab surface: the menu column and the main column side by side on bg1, in the UI font at set-text and the
// line height of the chrome: a row of no element name, and children draws its items.
func (s *Shell) settingsTab(c *ui.Context, children func()) {
	ui.Row(c).FillHeight().FillWidth().Grow(1).Shrink(1).MinWidth(0).MinHeight(0).AlignItems(ui.Stretch).Background(s.palette.Bg1).Clip().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setText).LineHeight(float32(s.options.Declared.ChromeNumber("line-height", ""))).TextColor(s.palette.Fg).Children(children)
}

// generated:end settingsTab

// generated:begin settingsSurface by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSurface draws the surface of the form components in a document of its own, such as a view: a column of the text color, font, size
// and line height of the settings tab, the container of its rows, in border boxes and whole words: a row of no element name, and children
// draws its items.
func (s *Shell) settingsSurface(c *ui.Context, children func()) {
	ui.Column(c).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setText).LineHeight(float32(s.options.Declared.ChromeNumber("line-height", ""))).TextColor(s.palette.Fg).KeepAll().Children(children)
}

// generated:end settingsSurface

// generated:begin settingsMain by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsMain draws the main column beside the menu of the settings tab (.c-main): the page head, the pane and the foot, one under the
// other in the room beside the menu and the height of the tab: a row of no element name, and children draws its items.
func (s *Shell) settingsMain(c *ui.Context, children func()) {
	ui.Column(c).Grow(1).Basis(0).MinWidth(0).MinHeight(0).FillHeight().Children(children)
}

// generated:end settingsMain
// generated:begin settingsBody by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsBody draws the pane of the settings tab (.c-scroll): the sections of the page or the search result in one column that takes the
// room between the head and the foot and scrolls them: a row of no element name, and children draws its items.
func (s *Shell) settingsBody(c *ui.Context, children func(), position *ui.ScrollState) {
	ui.Scroll(c).TrackScroll(position).Grow(1).Shrink(1).MinWidth(0).MinHeight(0).Padding(s.step("u-8"), s.metrics.setPadX, s.metrics.setPanePadB, s.metrics.setPadX).Children(children)
}

// generated:end settingsBody
// generated:begin settingsPluginHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginHead draws the head of a plugin row (.c-lab-row): the name line, the meta line and the line of its operation, one under the
// other in the room beside the Mark: a row of no element name, and children draws its items.
func (s *Shell) settingsPluginHead(c *ui.Context, children func()) {
	ui.Column(c).Grow(1).Basis(0).MinWidth(0).MinHeight(0).Children(children)
}

// generated:end settingsPluginHead
// generated:begin settingsPluginLab by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPluginLab draws the name line of a plugin row (.c-lab): the name and the badges on lines that wrap: a row of no element name, and
// children draws its items.
func (s *Shell) settingsPluginLab(c *ui.Context, children func()) {
	ui.Row(c).MinHeight(s.metrics.setPluginLabMinH).Wrap().AlignContent(ui.Stretch).AlignItems(ui.Center).Gap(s.metrics.setPluginLabGap).Children(children)
}

// generated:end settingsPluginLab
// generated:begin settingsStatusList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsStatusList draws the box of the rows of a Status (.integ-list): its rows one under the other, the rule line between two, in the
// rule border and the set-status-r corner that clips them: a row of no element name, and children draws its items.
func (s *Shell) settingsStatusList(c *ui.Context, label string, children func()) {
	ui.Column(c).FillWidth().BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Rule).Radius(s.metrics.setStatusR).Clip().Gap(s.palette.BorderWidth).Dividers(s.palette.BorderWidth, s.palette.Rule).Role(ui.RoleList).Label(label).Children(children)
}

// generated:end settingsStatusList
// generated:begin settingsStatusRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsStatusRow draws one row of a Status (.integ-row): the badge column set-status-badge-w wide, the label over the path in the mono
// font, which take the rest of the line, and the action, the parts of the caller, at its end, on the background color; the path is the
// tooltip of the row as the element name labelled by title of the item item: a row, and each nested part draws its items.
func (s *Shell) settingsStatusRow(c *ui.Context, name, item, title, path string, badge, children func()) {
	ui.Row(s.binder.Name(c, name, item)).Padding(float32(s.options.Declared.ChromeNumber("set-status-pad-y", "px")), s.metrics.setInputPad, float32(s.options.Declared.ChromeNumber("set-status-pad-y", "px")), s.metrics.setInputPad).FillWidth().AlignItems(ui.Center).Gap(s.metrics.setSliderGap).Background(s.palette.Bg).Role(ui.RoleListItem).Label(title).Tooltip(path).Children(func() {
		ui.Row(c).Width(float32(s.options.Declared.ChromeNumber("set-status-badge-w", "px"))).Shrink(0).Children(func() {
			badge()
		})
		ui.Column(c).MinWidth(0).Grow(1).Basis(0).MinWidth(0).MinHeight(0).Children(func() {
			ui.Text(c, title).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setText).FixedLineHeight(lineBox(s.metrics.setText, s.metrics.lineHeight)).FontWeight(int(s.options.Declared.ChromeNumber("set-row-name-weight", ""))).LetterSpacing(s.metrics.setText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
			ui.Text(c, path).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setTextXs).FixedLineHeight(lineBox(s.metrics.setTextXs, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextXs * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
		})
		children()
	})
}

// generated:end settingsStatusRow
// generated:begin settingsOrderRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsOrderRow draws one row of an Order (.c-order-row): its top rule line of topLine inside its height, none on the first row, its
// number in the mono font, its label that fills the row with its marks, its buttons up and down side by side, and the further controls of
// the caller, u-4 apart as the element name labelled by label of the item item: a row whose top line has the width topLine, and each nested
// part draws its items.
func (s *Shell) settingsOrderRow(c *ui.Context, name, item string, topLine float32, number, label string, marks, moves, children func()) {
	ui.Row(s.binder.Name(c, name, item)).Height(float32(s.options.Declared.ChromeNumber("set-order-row-h", "px"))).Shrink(0).Padding(0, float32(s.options.Declared.ChromeNumber("set-order-pad-end", "px")), 0, float32(s.options.Declared.ChromeNumber("set-order-pad-start", "px"))).FillWidth().AlignItems(ui.Center).Gap(s.step("u-4")).BorderWidth(topLine, 0, 0, 0).BorderColor(s.palette.Rule).Role(ui.RoleListItem).Label(label).Children(func() {
		ui.Row(c).Width(float32(s.options.Declared.ChromeNumber("set-order-n", "px"))).Shrink(0).Children(func() {
			ui.Text(c, number).FillWidth().SingleLine().Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setTextXs).FixedLineHeight(lineBox(s.metrics.setTextXs, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextXs * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
		})
		ui.Row(c).MinWidth(0).Grow(1).Basis(0).MinWidth(0).MinHeight(0).AlignItems(ui.Center).Gap(s.step("u-2")).Children(func() {
			ui.Text(c, label).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setText).FixedLineHeight(lineBox(s.metrics.setText, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
			marks()
		})
		ui.Row(c).Shrink(0).Children(func() {
			moves()
		})
		children()
	})
}

// generated:end settingsOrderRow
// generated:begin settingsOrderList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsOrderList draws the box of the rows of an Order (.c-order): its rows one under the other in the edge border and the set-r corner
// on the background color, each row after the first with its own top rule line: a row of no element name, and children draws its items.
func (s *Shell) settingsOrderList(c *ui.Context, label string, children func()) {
	ui.Column(c).FillWidth().Background(s.palette.Bg).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.metrics.setR).Clip().Role(ui.RoleList).Label(label).Children(children)
}

// generated:end settingsOrderList
// generated:begin settingsOrderBlock by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsOrderBlock draws the block of an Order (.set-order-block): the box of the rows over the line under it, such as the shortcut line,
// u-4 apart: a row of no element name, and children draws its items.
func (s *Shell) settingsOrderBlock(c *ui.Context, children func()) {
	ui.Column(c).FillWidth().Gap(s.step("u-4")).Children(children)
}

// generated:end settingsOrderBlock
// generated:begin settingsFold by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsFold draws the head of a folding section (.set-fold): the chevron that turns down while the box shows, the title on one line, and
// at its end the summary while the box is folded and the end parts, showing label in the color fg. It presses the command command with
// params under the element name name.
func (s *Shell) settingsFold(c *ui.Context, name, command, label, chevron, summary string, params any, expanded bool, end func()) ui.Element {
	background := ui.Color{}
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).Expanded(expanded).ShowChildren().AlignItems(ui.Center).Gap(s.step("u-2")).Padding(0, s.step("u-4"), 0, s.metrics.setGrpIndent).FillWidth().Radius(s.metrics.setR)
	s.partFocus(button, button.FocusVisible(), s.metrics.setR)
	button.Height(s.metrics.fieldH)
	// The hover draws the background in bg4 (canvas/Components.dc.html:173 .set-fold:hover).
	hovered := button.Hovered()
	if hovered {
		background = s.palette.Bg4
	}
	button.Background(background)
	button.Children(func() {
		chevronIcon := ui.Icon(c, s.declaredIcon(chevron, "icon")).Size(s.metrics.setMenuIcon, s.metrics.setMenuIcon).TextColor(s.palette.Muted)
		if expanded {
			chevronIcon.Rotate(90)
		}
		ui.Text(c, label).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextSm).FixedLineHeight(lineBox(s.metrics.setTextSm, s.metrics.lineHeight)).FontWeight(int(s.options.Declared.ChromeNumber("set-grp-t-weight", ""))).LetterSpacing(s.metrics.setTextSm * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
		ui.Row(c).Margin(0, 0, 0, ui.Auto).Shrink(0).AlignItems(ui.Center).Gap(s.step("u-4")).Children(func() {
			if !expanded && summary != "" {
				ui.Text(c, summary).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextHelp).FontWeight(s.weight("weight-regular")).TextColor(s.palette.Muted)
			}
			end()
		})
	})
	return button
}

// generated:end settingsFold

// generated:begin settingsSection by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsSection draws a section of a settings page (.c-grp): the title or the fold head, the description, the parts before the box, the
// box of its rows and the parts after it, set-grp-gap above the next section; a group named after its title: a row of no element name, and
// children draws its items.
func (s *Shell) settingsSection(c *ui.Context, label string, children func()) {
	ui.Column(c).Margin(0, 0, float32(s.options.Declared.ChromeNumber("set-grp-gap", "px")), 0).FillWidth().Role(ui.RoleGroup).Label(label).Children(children)
}

// generated:end settingsSection

// generated:begin settingsFoldTitle by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsFoldTitle draws the title heading of a folding section, which holds its fold head across the section from its start
// (.set-group__name--fold): a row of no element name, and head draws its items.
func (s *Shell) settingsFoldTitle(c *ui.Context, head func()) {
	ui.Column(c).Role(ui.RoleHeading).Level(3).Padding(0, 0, s.metrics.setGrpTGap, 0).Margin(0, 0, 0, 0).FillWidth().Children(head)
}

// generated:end settingsFoldTitle

// generated:begin settingsFoldBox by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsFoldBox draws the holder of the box of a folding section, which shows while the section is open and takes no place while it is
// folded (.set-group[data-folded="true"] > .set-box): a row of no element name, and box draws its items.
func (s *Shell) settingsFoldBox(c *ui.Context, box func(), open bool) {
	row := ui.Column(c).FillWidth()
	if !(open) {
		row.Hidden(true)
	}
	row.Children(box)
}

// generated:end settingsFoldBox
// generated:begin settingsPageHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsPageHead draws the page head: title block (back link, title, description) and the side block (scope control or badge, folder
// caption), ruled below: a row of no element name, and children draws its items.
func (s *Shell) settingsPageHead(c *ui.Context, children func()) {
	ui.Row(c).Shrink(0).Wrap().AlignContent(ui.Stretch).Padding(s.step("u-8"), s.metrics.setPadX, float32(s.options.Declared.ChromeNumber("set-head-pad-b", "px")), s.metrics.setPadX).AlignItems(ui.Start).Justify(ui.SpaceBetween).Gap(s.step("u-8")).BorderWidth(0, 0, s.palette.BorderWidth, 0).BorderColor(s.palette.Rule).Children(children)
}

// generated:end settingsPageHead

// generated:begin settingsBrowseColumn by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsBrowseColumn draws the column of the page Browse of the plugin settings: its head, the list of the shown plugins and the row that
// shows more, u-6 apart across the width of the pane: a row of no element name, and children draws its items.
func (s *Shell) settingsBrowseColumn(c *ui.Context, children func()) {
	ui.Column(c).FillWidth().Gap(s.step("u-6")).Children(children)
}

// generated:end settingsBrowseColumn

// groupChoicesWidth is the width of the choices that drawGroupChoices draws in the header of the group card id, 0 for a group that offers
// none: the border and the padding of the box, each segment with its label, in the weight 600 for the stored choice, and its side
// padding, and the padding between the segments. The header fit counts it with the elements that lead the name
// (docs/spec/groups.md#owned-groups). The measure belongs to the Segmented that draws the choices, so it is a function of this file.
func (s *Shell) groupChoicesWidth(c *ui.Context, id string) float32 {
	choices, stored := storedChoices(s.planes.Owned()[id])
	if choices == nil {
		return 0
	}
	size, family := s.settingsText("set-text-sm"), s.settingsFont()
	// The metrics are those that controlsSegmented draws the box and its segments with.
	width := 2*s.palette.BorderWidth + 2*s.metrics.setSegPad + float32(len(choices)-1)*s.metrics.setSegPad
	for _, choice := range choices {
		span := ui.Span{Text: choice, Size: size, Font: family}
		if choice == stored {
			span.Weight = 600
		}
		width += spanWidth(c, span) + 2*s.metrics.setSegBPad
	}
	return width
}

// generated:begin settingsRowPad by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsRowPad draws the line of a row of its own kind in the box of its section (.c-row in .c-card), such as a caption row, a list row
// or a plugin card: the row inside the padding of a row, which a narrow box makes smaller; settingsRow and settingsRowWide carry this
// padding themselves; a sub row of its own kind starts set-row-sub-pad inside the box: a row of no element name, and children draws its
// items.
func (s *Shell) settingsRowPad(c *ui.Context, children func(), sub bool) {
	row := ui.Column(c).Padding(s.metrics.setRowPadY, s.metrics.setRowPadX, s.metrics.setRowPadY, s.metrics.setRowPadX).FillWidth()
	width := row.LayoutBounds().W
	if width > 0 && width < s.step("bp-row-stack") {
		row.Padding(s.step("u-4"), s.step("u-6"), s.step("u-4"), s.step("u-6"))
	} else if width > 0 && width < s.step("bp-row-narrow") {
		row.Padding(s.step("u-2"), s.step("u-6"), s.step("u-2"), s.step("u-6"))
	}
	if sub {
		row.PaddingStart(s.metrics.setRowSubPad)
	}
	row.Draw(func(_ *ui.Painter, box ui.Rect) {
		for _, step := range []float32{s.step("bp-row-narrow"), s.step("bp-row-stack")} {
			if (width > 0 && width < step) != (box.W > 0 && box.W < step) {
				c.Invalidate()
				return
			}
		}
	})
	row.Children(children)
}

// generated:end settingsRowPad

// generated:begin settingsRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsRow draws a settings row (.c-row): the label area, the name with its description or settingsRowLead, and the control column
// set-control-w wide at its end (.c-ctl), with the control and the scope marks that wrap at its end; a narrow row gives its label a share
// of the row and its control the rest, and a narrower one stacks them; a sub row (.c-row.sub) starts set-row-sub-pad inside the box at
// every width; the row carries the padding of .c-row, so the width of its box decides both its layout and its padding: a row of no element
// name, and each nested part draws its items.
func (s *Shell) settingsRow(c *ui.Context, label, control, children func(), sub bool) {
	row := ui.Row(c).MinHeight(s.metrics.setRowH).Padding(s.metrics.setRowPadY, s.metrics.setRowPadX, s.metrics.setRowPadY, s.metrics.setRowPadX).FillWidth().AlignItems(ui.Center).Gap(s.metrics.setRowGap)
	width := row.LayoutBounds().W
	if width > 0 && width < s.step("bp-row-stack") {
		row.Column().AlignItems(ui.Stretch).Gap(s.step("u-2")).Padding(s.step("u-4"), s.step("u-6"), s.step("u-4"), s.step("u-6")).MinHeight(0)
	} else if width > 0 && width < s.step("bp-row-narrow") {
		row.Gap(s.step("u-6")).Padding(s.step("u-2"), s.step("u-6"), s.step("u-2"), s.step("u-6")).MinHeight(0)
	}
	if sub {
		row.PaddingStart(s.metrics.setRowSubPad)
	}
	row.Draw(func(_ *ui.Painter, box ui.Rect) {
		for _, step := range []float32{s.step("bp-row-narrow"), s.step("bp-row-stack")} {
			if (width > 0 && width < step) != (box.W > 0 && box.W < step) {
				c.Invalidate()
				return
			}
		}
	})
	row.Children(func() {
		var labelRow ui.Element
		if width > 0 && width < s.step("bp-row-stack") {
			labelRow = ui.Column(c).Shrink(0).Gap(s.step("u-2"))
		} else if width > 0 && width < s.step("bp-row-narrow") {
			labelRow = ui.Column(c).Shrink(0).Gap(s.step("u-2")).MaxWidthPercent(float32(s.options.Declared.ChromeNumber("set-row-label-max", "%")))
		} else {
			labelRow = ui.Column(c).Grow(1).Basis(0).MinWidth(0).MinHeight(0).Gap(s.step("u-2"))
		}
		labelRow.Children(func() {
			label()
		})
		var controlRow ui.Element
		if width > 0 && width < s.step("bp-row-stack") {
			controlRow = ui.Row(c).FillWidth().Shrink(0).AlignItems(ui.Center).Wrap().AlignContent(ui.Stretch).Justify(ui.Start).Gap(s.step("u-4")).MinHeight(0)
		} else if width > 0 && width < s.step("bp-row-narrow") {
			controlRow = ui.Row(c).Width(s.metrics.setControlW).Grow(1).Basis(0).MinWidth(0).MinHeight(0).AlignItems(ui.Center).Wrap().AlignContent(ui.Stretch).Justify(ui.Start).Gap(s.step("u-4")).MinHeight(s.metrics.fieldH)
		} else {
			controlRow = ui.Row(c).Width(s.metrics.setControlW).Shrink(0).AlignItems(ui.Center).Wrap().AlignContent(ui.Stretch).Justify(ui.End).Gap(s.step("u-4"))
		}
		controlRow.Children(func() {
			control()
		})
		children()
	})
}

// generated:end settingsRow

// generated:begin settingsRowLead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsRowLead draws the label area of a row that leads with a mark (.c-l): the mark, then the name with its description, set-lead-gap
// apart: a row of no element name, and each nested part draws its items.
func (s *Shell) settingsRowLead(c *ui.Context, lead, label, children func()) {
	ui.Row(c).FillWidth().AlignItems(ui.Center).Gap(float32(s.options.Declared.ChromeNumber("set-lead-gap", "px"))).Children(func() {
		ui.Row(c).Shrink(0).AlignItems(ui.Center).Children(func() {
			lead()
		})
		ui.Column(c).Grow(1).Basis(0).MinWidth(0).MinHeight(0).Gap(s.step("u-2")).Children(func() {
			label()
		})
		children()
	})
}

// generated:end settingsRowLead

// generated:begin settingsRowWide by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsRowWide draws a wide settings row (.c-row.wide): the name with its description over the control, which takes the whole row, and
// the scope marks that wrap after it; a sub row (.c-row.sub) starts set-row-sub-pad inside the box at every width; the row carries the
// padding of .c-row, so the width of its box decides both its layout and its padding: a row of no element name, and each nested part draws
// its items.
func (s *Shell) settingsRowWide(c *ui.Context, label, control, marks, children func(), sub bool) {
	row := ui.Column(c).MinHeight(s.metrics.setRowH).Padding(s.metrics.setRowPadY, s.metrics.setRowPadX, s.metrics.setRowPadY, s.metrics.setRowPadX).FillWidth().Gap(s.step("u-4"))
	width := row.LayoutBounds().W
	if width > 0 && width < s.step("bp-row-stack") {
		row.Gap(s.step("u-2")).Padding(s.step("u-4"), s.step("u-6"), s.step("u-4"), s.step("u-6")).MinHeight(0)
	} else if width > 0 && width < s.step("bp-row-narrow") {
		row.Gap(s.step("u-2")).Padding(s.step("u-2"), s.step("u-6"), s.step("u-2"), s.step("u-6")).MinHeight(0)
	}
	if sub {
		row.PaddingStart(s.metrics.setRowSubPad)
	}
	row.Draw(func(_ *ui.Painter, box ui.Rect) {
		for _, step := range []float32{s.step("bp-row-narrow"), s.step("bp-row-stack")} {
			if (width > 0 && width < step) != (box.W > 0 && box.W < step) {
				c.Invalidate()
				return
			}
		}
	})
	row.Children(func() {
		ui.Column(c).Gap(s.step("u-2")).Children(func() {
			label()
		})
		ui.Row(c).AlignItems(ui.Center).Wrap().AlignContent(ui.Stretch).Gap(s.step("u-4")).Children(func() {
			ui.Column(c).FillWidth().Children(func() {
				control()
			})
			marks()
		})
		children()
	})
}

// generated:end settingsRowWide

// generated:begin settingsRowBranch by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block

// settingsRowBranch draws the line of a sub row in the box of its section (.c-row.sub): the row, which carries its padding and starts
// set-row-sub-pad inside the box, and a branch line in edge from the line above the row down to its middle, which turns toward the row: a
// row of no element name, and children draws its items.
func (s *Shell) settingsRowBranch(c *ui.Context, children func()) {
	ui.Column(c).FillWidth().Children(func() {
		ui.Box(c).Absolute().Left(s.metrics.setRowSubBranchX).Top(-s.palette.BorderWidth).BottomPercent(50).Width(s.metrics.setRowSubBranchW).BorderWidth(0, 0, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(0, 0, 0, s.metrics.setRowSubBranchR)
		children()
	})
}

// generated:end settingsRowBranch
