// The bar components of the mygo workbench (F1290): the status bar and its items. The draw functions of statusbar.go compose them, and
// each component draws its object with the builder chain of the draw function that it replaced, so the look does not change.
package workbench

import (
	"strconv"

	"github.com/egoist/mygo/ui"
)

// generated:begin statusBar by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// statusBar draws the status bar of a window as the element name, which is also its label: a row of the size width by height whose top line
// has the width topLine, and children draws its items.
func (s *Shell) statusBar(c *ui.Context, name string, width, height, topLine float32, children func()) {
	sizeAxes(ui.Row(s.binder.Name(c, name, "")), width, height).Shrink(0).Padding(0, s.metrics.statusbarPad, 0, s.metrics.statusbarPad).AlignItems(ui.Center).Gap(s.metrics.statusbarGap).Background(s.palette.Bg2).BorderWidth(topLine, 0, 0, 0).BorderColor(s.palette.Line).Role(ui.RoleGroup).Label(name).Children(children)
}

// workStatusBarValues are the values that the status bar of the work screen shows.
type workStatusBarValues struct {
	project     string
	cards       int
	theme       string
	mode        string
	settingsKey string
	layers      []workStatusBarLayersItem
	folds       []workStatusBarFoldsItem
	rooms       []workStatusBarRoomsItem
}

// workStatusBarLayersItem is an item of the list layers of workStatusBarValues.
type workStatusBarLayersItem struct {
	tab      string
	plugin   string
	title    string
	icon     string
	activity string
	shown    bool
	form     string
}

// workStatusBarFoldsItem is an item of the list folds of workStatusBarValues.
type workStatusBarFoldsItem struct {
	kind      string
	label     string
	attention bool
}

// workStatusBarRoomsItem is an item of the list rooms of workStatusBarValues.
type workStatusBarRoomsItem struct {
	room  string
	count int
}

// workStatusBar draws the status bar of the work screen as the element core.statusbar, its slots in the order of the spec: the status bar
// of a window of the size width by height whose top line has the width topLine.
func (s *Shell) workStatusBar(c *ui.Context, width, height, topLine float32, values workStatusBarValues) {
	s.statusBar(c, "core.statusbar", width, height, topLine, func() {
		s.statusButton(c, "core.statusbar.home", "core.home.show", "홈", nil, s.palette.Fg2)
		if values.project != "" {
			s.statusText(c, "core.statusbar.project", values.project, s.palette.Fg3)
		}
		s.statusText(c, "core.statusbar.cards", "카드 "+strconv.Itoa(values.cards), s.palette.Fg3)
		s.statusText(c, "core.statusbar.theme", values.theme+" · "+values.mode, s.palette.Fg3)
		for _, entry := range values.layers {
			if entry.activity != "" {
				s.drawActivity(c, "core.activity.layer", entry.tab, entry.activity, s.metrics.statusbarText)
			}
			label := entry.title
			if label == "" {
				label = entry.plugin
			}
			activity := entry.activity
			if activity == "" {
				activity = "idle"
			}
			form := entry.form
			if form == "" {
				form = "title"
			}
			command := "core.layer.show"
			if entry.shown {
				command = "core.layer.hide"
			}
			s.statusLayerIcon(c, "core.statusbar.layer", command, label, entry.icon, "0 0 16 16", entry.tab, activity, map[string]string{"tab": entry.tab}, entry.shown, form)
		}
		for _, entry := range values.folds {
			s.anchored("core.statusbar.fold/"+entry.kind, s.statusFold(c, "core.statusbar.fold", "core.layers.folded", entry.label, entry.kind, map[string]string{"kind": entry.kind}, entry.attention))
		}
		for _, entry := range values.rooms {
			s.anchored("core.statusbar.waiting/"+entry.room, s.statusWaiting(c, "core.statusbar.waiting", "core.layers.waiting", "대기 "+strconv.Itoa(entry.count), entry.room, map[string]any{"room": optionalText(entry.room)}))
		}
		statusSpacer(c)
		if values.settingsKey != "" {
			s.statusText(c, "", values.settingsKey+" 설정", s.palette.Fg3)
		}
	})
}

// homeStatusBarValues are the values that the status line of the project home shows.
type homeStatusBarValues struct {
	projects    int
	open        int
	enabled     int
	installed   int
	pluginsRead bool
	canReturn   bool
}

// homeStatusBar draws the status line of the project home as the element core.home.status, its slots in the order of the spec: the status
// bar of a window of the size width by height whose top line has the width topLine.
func (s *Shell) homeStatusBar(c *ui.Context, width, height, topLine float32, values homeStatusBarValues) {
	s.statusBar(c, "core.home.status", width, height, topLine, func() {
		s.statusText(c, "core.home.status.projects", "프로젝트 "+strconv.Itoa(values.projects), s.palette.Fg3)
		s.statusText(c, "", "·", s.palette.Fg3)
		s.statusText(c, "core.home.status.open", "열림 "+strconv.Itoa(values.open), s.palette.Fg3)
		if values.pluginsRead {
			s.statusText(c, "core.home.status.plugins", "플러그인 "+strconv.Itoa(values.enabled)+"/"+strconv.Itoa(values.installed), s.palette.Fg3)
		}
		if values.canReturn {
			s.statusButton(c, "core.home.status.back", "core.home.back", "← 작업 화면으로", nil, s.palette.Fg2)
		}
		statusSpacer(c)
		s.statusButton(c, "core.home.status.new", "core.window.new", "+ 새 창", nil, s.palette.Fg2)
	})
}

// generated:end statusBar

// generated:begin statusText by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// statusText draws one text item of a status bar in one line of the size statusbar-text, showing text in the color color. A nonempty name
// exposes the item as the element of that name, whose text the commands read.
func (s *Shell) statusText(c *ui.Context, name, text string, color ui.Color) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).Shrink(0).SingleLine().Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.statusbarText).FixedLineHeight(lineBox(s.metrics.statusbarText, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.statusbarText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
}

// generated:end statusText

// generated:begin statusButton by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// statusButton draws a button item of a status bar: its label in one line of the size statusbar-text, showing label in the color color. It
// presses the command command with params under the element name name.
func (s *Shell) statusButton(c *ui.Context, name, command, label string, params any, color ui.Color) ui.Element {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).FontSize(s.metrics.statusbarText)
	s.partFocus(button, button.FocusVisible(), 0)
	// The hover draws the label in the token fg and underlines it (docs/design/settings-projects-plugins.html, .sbar button:hover).
	hovered := button.Hovered()
	if hovered {
		color = s.palette.Fg
	}
	button.Children(func() {
		text := ui.Text(c, label).SingleLine().Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.statusbarText).FixedLineHeight(lineBox(s.metrics.statusbarText, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.statusbarText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
		if hovered {
			text = text.Underline()
		}
	})
	return button
}

// generated:end statusButton

// generated:begin statusSpacer by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// statusSpacer draws the flexible space that moves the items after it to the end of a status bar.
func statusSpacer(c *ui.Context) {
	ui.Row(c).Grow(1).Children(func() {})
}

// generated:end statusSpacer

// generated:begin statusDot by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// statusDot draws the round run-state dot of a member or a work item, in the tone of state, and returns it.
func (s *Shell) statusDot(c *ui.Context, state string) ui.Element {
	fill := s.palette.Edge
	switch state {
	case "work":
		fill = s.palette.Rail
	case "wait":
		fill = s.palette.Warn
	}
	diameter := s.step("u-3")
	return ui.Box(c).Size(diameter, diameter).Radius(diameter / 2).Shrink(0).Background(fill)
}

// generated:end statusDot

// generated:begin statusLayerIcon by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// statusLayerIcon draws the button for one layer in the status bar, with its plugin icon, title and declared activity, showing label in the
// color muted. It presses the command command with params under the element name name.
func (s *Shell) statusLayerIcon(c *ui.Context, name, command, label, icon, bounds, item, activity string, params any, pressed bool, form string) ui.Element {
	form = s.choiceOr("statusLayerIcon", "form", form, "title", "title", "short", "icon")
	color, background, pad := s.palette.Muted, ui.Color{}, [4]float32{0, 0, 0, 0}
	if activity == "attention" {
		color = s.palette.Focus
	}
	if activity == "running" {
		color = s.palette.Rail
	}
	if activity == "failed" {
		color = s.palette.Fail
	}
	if form == "icon" {
		pad = [4]float32{0, 0, 0, 0}
	}
	if pressed {
		background = s.palette.Bg4
	}
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).Checked(pressed).Shrink(0).AlignItems(ui.Center).Gap(s.step("u-2")).Padding(pad[0], pad[1], pad[2], pad[3]).Radius(s.step("r-2"))
	if form == "icon" {
		button.Tooltip(label)
	}
	s.partFocus(button, button.FocusVisible(), s.step("r-2"))
	button.Height(s.metrics.buttonSmH)
	// The hover draws the background in bg4 (docs/design/settings-projects-plugins.html, status bar layer icon under the pointer).
	hovered := button.Hovered()
	if hovered {
		background = s.palette.Bg4
	}
	button.Background(background)
	button.Children(func() {
		ui.Box(c).Size(s.metrics.statusbarText, s.metrics.statusbarText).Center().Children(func() {
			if svg := s.svgIcon(icon, bounds, "icon"); svg != nil {
				ui.Icon(c, svg).Size(s.metrics.statusbarText, s.metrics.statusbarText).TextColor(color)
			}
		})
		if form != "icon" {
			labelText := ui.Text(c, label).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.fontToken("font")).FontSize(s.metrics.statusbarText).FixedLineHeight(lineBox(s.metrics.statusbarText, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.statusbarText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
			if form == "short" {
				labelText.MaxWidth(s.step("w-layer-short"))
			}
		}
	})
	return button
}

// generated:end statusLayerIcon

// generated:begin statusWaiting by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// statusWaiting draws the button of the idle layers of one room in the status bar, the waiting label and their count, whose press opens the
// list of them, showing label in the color fg3. It presses the command command with params under the element name name.
func (s *Shell) statusWaiting(c *ui.Context, name, command, label, item string, params any) ui.Element {
	color := s.palette.Fg3
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).FontSize(s.metrics.statusbarText)
	s.partFocus(button, button.FocusVisible(), 0)
	// The hover draws the label in the token fg and underlines it (docs/design/settings-projects-plugins.html, .sbar button:hover).
	hovered := button.Hovered()
	if hovered {
		color = s.palette.Fg
	}
	button.Children(func() {
		text := ui.Text(c, label).SingleLine().Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.statusbarText).FixedLineHeight(lineBox(s.metrics.statusbarText, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.statusbarText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
		if hovered {
			text = text.Underline()
		}
	})
	return button
}

// generated:end statusWaiting

// generated:begin statusFold by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// statusFold draws the button of the folded layer buttons in the status bar, the running fold or the attention and running lump keyed by
// its kind, whose press opens the list of them, with an outline in warn while it holds a layer that needs the person, showing label in the
// color fg2. It presses the command command with params under the element name name.
func (s *Shell) statusFold(c *ui.Context, name, command, label, item string, params any, attention bool) ui.Element {
	color, background, edge := s.palette.Fg2, s.palette.Bg2, s.palette.Rule
	if attention {
		edge = s.palette.Warn
	}
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).Shrink(0).AlignItems(ui.Center).Padding(0, s.step("u-4"), 0, s.step("u-4")).Radius(s.step("r-2"))
	s.partFocus(button, button.FocusVisible(), s.step("r-2"))
	button.Height(s.metrics.buttonSmH)
	// The hover draws the label in the token fg (docs/design/settings-projects-plugins.html, .sbar button:hover).
	hovered := button.Hovered()
	if hovered {
		color = s.palette.Fg
	}
	button.Background(background).Border(s.palette.BorderWidth, edge)
	button.Children(func() {
		ui.Text(c, label).SingleLine().Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.statusbarText).FixedLineHeight(lineBox(s.metrics.statusbarText, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.statusbarText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
	})
	return button
}

// generated:end statusFold

// generated:begin statusLayer by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// statusLayer draws a layer in the status bar: the icon of its tab, its activity and its count stand together: a row of no element name,
// and children draws its items.
func (s *Shell) statusLayer(c *ui.Context, children func()) {
	ui.Row(c).AlignItems(ui.Stretch).Children(children)
}

// generated:end statusLayer
