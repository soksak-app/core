// The settings components of the mygo workbench (F1290-20): each draws one control, label, row or button of a settings page. The
// settings pages compose these components and draw no control by hand, so a control of one page is the component of every page.
package workbench

import (
	"fmt"
	"math"
	"slices"
	"strconv"
	"strings"

	"github.com/egoist/mygo/ui"
)

func (s *Shell) drawSettingsRow(c *ui.Context, row settingsRow, pane settingsPane) {
	if row.side {
		s.drawSideRow(c, row, pane)
		return
	}
	if row.card {
		s.drawSetCard(c, row, pane)
		return
	}
	if len(row.controls) > 0 && row.controls[0].kind == controlSwatch {
		// .th-grid: as many columns of the least width as the pane holds, which share the free width.
		ui.Grid(c).ColumnTracks(ui.Fr(1).Min(pane.swatchMinW).AutoFill()).FillWidth().Gap(pane.gridGap).Margin(0, 0, pane.gridMargin, 0).Children(func() {
			for _, control := range row.controls {
				s.drawControl(c, control, pane)
			}
		})
		return
	}
	if len(row.controls) > 0 && row.controls[0].kind == controlCaption {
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
	if row.list {
		ui.Row(c).FillWidth().Wrap().Children(func() {
			for _, control := range row.controls {
				s.drawControl(c, control, pane)
			}
		})
		return
	}
	// A row that wraps stacks its lines at its start, so a control stands in the middle of its row only in a row that does not.
	marked := slices.ContainsFunc(row.controls, func(control *SettingsControl) bool {
		return strings.HasPrefix(control.item(), "reset:") || control.kind == controlMark
	})
	// A row of the Installed page is the element core.settings-tab.plugin-row with the plugin id as its item.
	// The group role and the label keep the row in the element tree; an unlabelled container is not kept.
	line := ui.Row(c).FillWidth().MinHeight(pane.rowH).Gap(pane.rowGap).AlignItems(ui.Center)
	if row.plugin != "" {
		line = ui.Row(s.binder.Name(c, "core.settings-tab.plugin-row", row.plugin)).Role(ui.RoleGroup).Label(row.name).FillWidth().MinHeight(pane.rowH).Gap(pane.rowGap).AlignItems(ui.Center)
	}
	if marked {
		line.Wrap()
	}
	if row.indent {
		// A dependent row is indented at its start; its control area keeps the end of the row.
		line.Padding(0, 0, 0, pane.indent)
	}
	line.Children(func() {
		s.drawLabelArea(c, row.name, row.description, row.aboutLines, pane)
		// The control area is 260 points at the end of the row, so the controls of every row start at the same x and end at its end. A
		// disabled row takes no press in its control area. The reset marks of the project scope wrap inside it, so each mark stays inside
		// the window.
		area := ui.Row(c).Width(pane.controlW).Shrink(0).Gap(pane.rowGap).AlignItems(ui.Center).Justify(ui.End).Disabled(row.disabled)
		if marked {
			area.Wrap()
		}
		area.Children(func() {
			for _, control := range row.controls {
				s.drawControl(c, control, pane)
			}
		})
	})
}

// drawLabelArea draws the label area of a row, which takes the width that the control area leaves: the name, and under it the
// description of the row (docs/spec/settings.md#rows). A row without a label keeps the area empty.
func (s *Shell) drawLabelArea(c *ui.Context, name, description string, aboutLines bool, pane settingsPane) {
	if name == "" && description == "" {
		ui.Box(c).Grow(1).Basis(0)
		return
	}
	ui.Column(c).Grow(1).Basis(0).Gap(pane.nameGap).Children(func() {
		if name != "" {
			// .set-row__name: one line that ends with an ellipsis, so a long label does not grow the row.
			ui.Text(c, name).SingleLine().Ellipsis("…").MinWidth(0).FontSize(s.textControl()).TextColor(s.palette.Muted)
		}
		if aboutLines {
			// Each line is a named element; the item is the line number, so the lines of one plugin page stay apart.
			for index, line := range strings.Split(description, "\n") {
				if line == "" {
					continue
				}
				ui.Text(s.binder.Name(c, "core.settings-tab.plugins.about", fmt.Sprint(index)), line).Wrap().FontSize(s.textSmall()).TextColor(s.palette.Muted)
			}
		} else if description != "" {
			ui.Text(c, description).Wrap().FontSize(s.textSmall()).TextColor(s.palette.Muted)
		}
	})
}

func (s *Shell) drawControl(c *ui.Context, control *SettingsControl, pane settingsPane) {
	switch control.kind {
	case controlButton:
		s.drawButton(c, control, pane)
	case controlSwatch:
		s.drawSwatch(c, control, pane)
	case controlSwitch:
		s.drawSwitch(c, control, pane)
	case controlSelect:
		s.drawSelect(c, control, pane, 0)
	case controlSegment:
		s.drawSegment(c, control, pane)
	case controlSlider:
		s.drawSlider(c, control, pane)
	case controlStepper:
		s.drawStepper(c, control, pane)
	case controlText:
		s.drawTextControl(c, control)
	case controlCaption:
		// A caption without an element name is a plain box: the spec names no element for it (docs/spec/settings.md#controls).
		box := ui.Box(c)
		if control.Name != "" {
			box = s.exposedBox(c, control.Name, "", control.item())
		}
		box.Grow(1).Basis(0).Role(ui.RoleGroup).Label(control.Label).Children(func() {
			ui.Text(c, control.Label).Wrap().FontSize(s.textSmall()).TextColor(s.palette.Muted)
		})
	case controlSetup:
		s.drawSetupRow(c, control, pane)
	case controlAccount:
		s.drawAccountRow(c, control, pane)
	case controlChip:
		// The chip of a section: its name in a box of the card edge (docs/spec/settings.md#pages). A section of a plugin that is
		// not loaded has a dashed edge in the muted tone and its name struck through, with the tooltip that names the plugin.
		chip := s.exposedBox(c, control.Name, "", control.item()).Shrink(0).Padding(0, pane.fieldPadX).BorderWidth(s.palette.BorderWidth).BorderColor(s.palette.Edge).
			Radius(s.radiusSmall()).Role(ui.RoleGroup).Label(control.Label)
		if control.missingTip != "" {
			chip.BorderColor(s.palette.Muted).BorderStyle(ui.BorderDashed).Tooltip(control.missingTip)
		}
		chip.Children(func() {
			name := ui.Text(c, control.Label).NoWrap().FontSize(s.textCaption()).TextColor(s.palette.Fg)
			if control.missingTip != "" {
				name.Strikethrough().TextColor(s.palette.Muted)
			}
		})
	case controlBadge:
		// A badge of a row: ok and acc take the rail token, warn the focus token, err the no token and neutral the muted token (docs/spec/settings.md#controls).
		color := s.badgeColor(control.tone)
		s.exposedBox(c, control.Name, "", control.item()).Shrink(0).Role(ui.RoleGroup).Label(control.Label).Children(func() {
			if control.Icon == "" {
				ui.Text(c, control.Label).NoWrap().FontSize(s.textCaption()).TextColor(color)
				return
			}
			// The badge icon is 16 of the 11 points of the caption, and the gap 4 of them, as the badges of the design (docs/spec/settings.md#controls).
			paint := `fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"`
			ui.Row(c).AlignItems(ui.Center).Gap(s.textCaption() * 4 / 11).Children(func() {
				ui.Icon(c, s.declaredIcon("0 0 16 16", paint, s.options.Declared.Icons[control.Icon])).Size(s.textCaption()*16/11, s.textCaption()*16/11).Shrink(0).TextColor(color)
				ui.Text(c, control.Label).NoWrap().FontSize(s.textCaption()).TextColor(color)
			})
		})
	case controlMark:
		// The mark that the project value applies, the .set-applied of packages/workbench/app.css (docs/spec/settings.md#scope-of-a-control).
		s.exposedBox(c, control.Name, "", control.item()).Shrink(0).Role(ui.RoleGroup).Label(control.Label).Children(func() {
			ui.Text(c, control.Label).NoWrap().FontSize(s.textCaption()).TextColor(s.palette.Focus)
		})
	}
}

// drawButton draws a button, the .ui-button of packages/workbench/app.css. A button that is on has the fill of a chosen chip.
func (s *Shell) drawButton(c *ui.Context, control *SettingsControl, pane settingsPane) {
	on := control.On != nil && *control.On
	button := s.binder.Press(c, control.Name, control.Command.Name, control.item(), control.Command.Params)
	edge := s.palette.Edge
	if button.Hovered() {
		edge = s.palette.Rail
	}
	fill := s.palette.Bg
	if on {
		fill = faded(s.palette.Fg, s.metrics.chipSelMix)
	}
	if control.Primary {
		edge = s.palette.Rail
		fill = faded(s.palette.Rail, s.metrics.chipOnMix)
	}
	button.Padding(pane.fieldPadY, pane.buttonPadX).Border(s.palette.BorderWidth, edge).Radius(s.radiusSmall()).Background(fill).AlignItems(ui.Center)
	// A button with an icon holds its label in a row, so its text is the name the frame reads and the name of the button is not set twice.
	if control.Icon == "" {
		button.Label(control.Label)
	}
	if control.small {
		button.Height(pane.buttonSmH)
	}
	if control.title != "" {
		// The title of the button shows as its tip, as the title attribute of the button does (docs/spec/settings.md#pages).
		button.Tooltip(control.title)
	}
	button.Children(func() {
		if control.Icon == "" {
			ui.Text(c, control.Label).FontSize(s.textControl()).TextColor(s.palette.Fg)
			return
		}
		// The button icon is the icon of the set menu size, drawn before the label with the gap of the button (docs/spec/settings.md#controls).
		paint := `fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"`
		ui.Row(c).AlignItems(ui.Center).Gap(pane.btnGap).Children(func() {
			ui.Icon(c, s.declaredIcon("0 0 16 16", paint, s.options.Declared.Icons[control.Icon])).Size(pane.menuIcon, pane.menuIcon).Shrink(0).TextColor(s.palette.Fg)
			ui.Text(c, control.Label).FontSize(s.textControl()).TextColor(s.palette.Fg)
		})
	})
}

// drawSwatch draws a theme with its own values, the .th of packages/workbench/app.css: its background, rail, focus, and two cards with the
// passage and the radius of the theme.
func (s *Shell) drawSwatch(c *ui.Context, control *SettingsControl, pane settingsPane) {
	theme := control.theme
	colors := theme.Dark
	if s.value("mode") == "light" {
		colors = theme.Light
	}
	shape := func(name string) float64 {
		value, err := strconv.ParseFloat(strings.TrimSuffix(theme.Shape[name], "px"), 64)
		if err != nil {
			panic(fmt.Sprintf("the shape value %s of the theme %s is %q, not a number of px", name, theme.Name, theme.Shape[name]))
		}
		return value
	}
	// The box is small, so the gap is quartered, and a theme without a gap keeps the line that its cards share.
	gap := shape("gap")
	slit, between := float32(max(2, math.Round(gap/4))), ui.Hex(colors["bg"])
	if gap == 0 {
		slit, between = 1, ui.Hex(colors["rule"])
	}
	radius := float32(min(shape("r")/2, 5))
	on := control.On != nil && *control.On
	button := s.binder.Press(c, control.Name, control.Command.Name, control.item(), control.Command.Params)
	name, frame := s.palette.Muted, ui.Transparent
	if button.Hovered() {
		name = s.palette.Fg
	}
	if on {
		name, frame = s.palette.Fg, s.palette.Focus
	}
	card := func(children func()) {
		ui.Box(c).Grow(1).FillHeight().Background(ui.Hex(colors["card"])).Border(pane.boxBorder, ui.Hex(colors["edge"])).Radius(radius).Children(children)
	}
	button.Column().Gap(pane.swatchGap).Padding(pane.swatchPad).Border(s.palette.BorderWidth, frame).Radius(s.radiusSmall()).Label(control.Label).Children(func() {
		ui.Box(c).FillWidth().Height(pane.boxH).Background(ui.Hex(colors["bg"])).Border(pane.boxBorder, ui.Hex(colors["edge"])).Radius(s.radiusSmall()).Clip().Children(func() {
			ui.Box(c).Absolute().Left(0).Top(0).Bottom(0).Width(pane.railW).Background(ui.Hex(colors["rail"]))
			ui.Row(c).Absolute().Left(pane.pairLeft).Top(pane.pairInset).Right(pane.pairInset).Bottom(pane.pairInset).Gap(slit).Background(between).Children(func() {
				card(func() {
					ui.Box(c).Absolute().Right(pane.dotInset).Bottom(pane.dotInset).Size(pane.dot, pane.dot).Radius(pane.dot / 2).Background(ui.Hex(colors["focus"]))
				})
				card(func() {})
			})
		})
		ui.Text(c, control.Label).FontSize(s.textCaption()).TextColor(name).AlignSelf(ui.Center)
	})
}

// drawSwitch draws an on and off value as the Toggle of the component set, the .set-toggle of packages/workbench/settings.css: the track
// in edge and the knob in fg at the start while off, the track in rail and the knob in acc-fg at the end while on.
func (s *Shell) drawSwitch(c *ui.Context, control *SettingsControl, pane settingsPane) {
	on := control.On != nil && *control.On
	run := s.binder.Control(c, control.Name, control.Command.Name, control.item())
	body := s.binder.Bound(ui.SwitchBase(c, &on), control.Name).Size(pane.toggleW, pane.toggleH).Label(control.Label)
	if body.Changed() {
		params := make(map[string]any, len(control.Command.Params)+1)
		for key, param := range control.Command.Params {
			params[key] = param
		}
		params[control.param] = on
		run(params)
	}
	track, knob, left := s.palette.Edge, s.palette.Fg, pane.knobInset
	if on {
		track, knob, left = s.palette.Rail, s.palette.AccFg, pane.toggleW-pane.knob-pane.knobInset
	}
	// The outline of a focused control lies inside its edge (outline-offset of minus the outline width in app.css).
	body.FocusRingOffset(-pane.focusOutline)
	body.Radius(pane.toggleH / 2).Background(track).Children(func() {
		ui.Box(c).Absolute().Left(left).Top(pane.knobInset).Size(pane.knob, pane.knob).Radius(pane.knob / 2).Background(knob)
	})
}

func (s *Shell) drawSelect(c *ui.Context, control *SettingsControl, pane settingsPane, width float32) {
	// A select of a plugin setting has no value while nothing is chosen, and then it shows no option.
	value := ""
	if control.Value != nil {
		value = *control.Value
	}
	s.binder.Control(c, control.Name, control.Command.Name, control.item())
	selector := ui.SelectBase(c, &value)
	s.binder.Bound(selector.Trigger, control.Name)
	edge := s.palette.Edge
	if selector.Trigger.Hovered() {
		edge = s.palette.Rail
	}
	if selector.Trigger.Focused() {
		edge = s.palette.Focus
	}
	// .select-field select:focus-visible: the focus color on the border, without an outline. The select has the width of its column
	// and no minimum (min-width:0), so the label of a long choice is cut at its end and does not widen it.
	trigger := selector.Trigger.FocusRing(false).Clip().Row().Height(pane.fieldH).Padding(pane.fieldPadY, pane.arrowInset, pane.fieldPadY, pane.fieldPadX).Radius(s.radiusSmall()).Border(s.palette.BorderWidth, edge).Background(s.palette.Bg).AlignItems(ui.Center).Label(control.Label)
	// A side select has the width of its widest option; the select of a setting fills its column and cuts a long label at its end.
	if width > 0 {
		trigger.Width(width).Shrink(0)
	} else {
		trigger.Grow(1).Shrink(1).MinWidth(0)
	}
	trigger.Children(func() {
		ui.Text(c, control.labels[value]).FontSize(s.textControl()).TextColor(s.palette.Fg).NoWrap().Grow(1).Shrink(1).MinWidth(0)
		ui.Text(c, "▾").FontSize(s.textCaption()).TextColor(s.palette.Muted)
	})
	selector.Popup(func(panel ui.Element) {
		panel.Padding(pane.nameGap).Background(s.palette.Card).Border(s.palette.BorderWidth, s.palette.Edge).Radius(s.radiusSmall())
		option := func(id string) {
			item := selector.Item(id).Padding(pane.fieldPadY, pane.fieldPadX).AlignItems(ui.Center)
			if item.Highlighted() {
				item.Background(s.palette.Rule)
			}
			item.Children(func() {
				ui.Text(c, control.labels[id]).FontSize(s.textControl())
				if hint, ok := control.hints[id]; ok {
					// The hint stands at the end of the option, after a gap of the design's .set-opt__hint (docs/spec/settings.md#sidebar-sets).
					ui.Spacer(c).Grow(1)
					ui.Text(c, hint).Padding(0, 0, 0, pane.optHintGap).FontSize(s.textCaption()).TextColor(s.palette.Muted)
				}
			})
		}
		if control.Groups == nil {
			for _, id := range control.Options {
				option(id)
			}
			return
		}
		for _, group := range control.Groups {
			ui.Text(c, group.Label).FontSize(s.textSmall()).TextColor(s.palette.Muted)
			for _, id := range group.Values {
				option(id)
			}
		}
	})
	if selector.Trigger.Changed() {
		s.runControl(control, value)
	}
}
