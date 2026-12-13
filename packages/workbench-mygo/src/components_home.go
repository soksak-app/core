package workbench

import (
	"fmt"
	"strings"
	"time"

	"github.com/egoist/mygo/ui"
)

// generated:begin homeBrand by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeBrand draws the brand line of the launcher: the soksak logo and the question where to start: a row of no element name, and items
// draws its items.
func (s *Shell) homeBrand(c *ui.Context, items func()) {
	ui.Row(c).Margin(0, 0, s.metrics.homeBrandBelow, 0).AlignItems(ui.Center).Gap(s.metrics.homeBrandGap).Children(items)
}

// generated:end homeBrand

// generated:begin homeLogo by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeLogo draws the soksak logo of the title bar, an image named by its label in the brand text color of the mode, home-brand-mark high,
// drawing the declared image icon icon in the chrome color brand-text of the mode, and returns it.
func (s *Shell) homeLogo(c *ui.Context, icon, label string) ui.Element {
	return ui.Box(c).Shrink(0).Role(ui.RoleImage).Label(label).Children(func() {
		s.drawImageIcon(c, icon, s.modeValue("brand-text"), s.metrics.homeBrandMark)
	})
}

// generated:end homeLogo

// generated:begin homeQuestion by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeQuestion draws the question of the launcher, where to start, muted at set-text, showing text in the color muted. It is no element.
func (s *Shell) homeQuestion(c *ui.Context, text string) {
	ui.Text(c, text).Font(s.fontToken("font")).FontSize(s.metrics.setText).FixedLineHeight(lineBox(s.metrics.setText, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end homeQuestion

// drawHomeSearch draws the search field, which takes the focus when the home is shown. Each change runs core.home.search. The parts are the
// components homeSearchBox, homeSearchIcon and homeSearchField of docs/spec/components/home.json and the key hint controlsSearchKey with
// its text of docs/spec/components/controls.json; drawHomeSearch only composes them and runs the query (F1987-7.88).
func (s *Shell) drawHomeSearch(c *ui.Context) {
	query := s.home.query
	s.homeSearchBox(c, "core.home.search-box", func() {
		s.homeSearchIcon(c)
		run := s.binder.Control(c, "core.home.search", "core.home.search", "")
		field := s.homeSearchField(c, "core.home.search", &query, "프로젝트 찾기 또는 폴더 경로 붙여넣기", "프로젝트 찾기").OnTextKey(func(k ui.TextKey) bool {
			// Cmd+Backspace asks the removal of the selected row in the field too, as the design's launcher input does, and the field
			// keeps its text (docs/spec/projects.md#project-home). The window shortcut of the row does not run here, because the field edits with it.
			if k.Key != ui.KeyBackspace || k.Mods&ui.Cmd == 0 {
				return false
			}
			if err := s.askRemoval(); err != nil {
				s.fail(err)
			}
			return true
		})
		if field.Changed() {
			run(map[string]string{"query": query})
		}
		// The hint is the key of core.home.search.focus in the key text of the platform, and no hint while that key is empty
		// (docs/spec/projects.md#project-home).
		if key := s.hintKeys["core.home.search.focus"]; key != "" {
			s.controlsSearchKey(c, func() { s.controlsSearchKeyText(c, key) })
		}
	}, "프로젝트 찾기")
}

// drawHomeButtons draws the primary button core.home.add, the button core.home.open-folder and the button core.home.import (docs/spec/projects.md#project-home).
func (s *Shell) drawHomeButtons(c *ui.Context) {
	s.homeActions(c, func() {
		s.homeActionButton(c, "core.home.add", "core.home.add", "새 프로젝트", "plus", nil, true)
		s.homeActionButton(c, "core.home.open-folder", "core.home.open-folder", "폴더 열기", "folder", nil, false)
		s.homeActionButton(c, "core.home.import", "core.home.import", "git 저장소 가져오기", "refresh", nil, false)
	})
}

// generated:begin homeActions by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeActions draws the row of the launcher buttons, which starts a new line when they do not fit: a row of no element name, and buttons
// draws its items.
func (s *Shell) homeActions(c *ui.Context, buttons func()) {
	ui.Row(c).Wrap().AlignContent(ui.Stretch).AlignItems(ui.Stretch).Gap(s.metrics.homeActsGap).Children(buttons)
}

// generated:end homeActions

// generated:begin homeActionButton by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeActionButton draws a button of the launcher actions: the button of the component set, home-acts-h high, with its icon before its
// label, primary when it is the first action, showing label in the color fg. It presses the command command with params under the element
// name name.
func (s *Shell) homeActionButton(c *ui.Context, name, command, label, icon string, params any, primary bool) ui.Element {
	color, background, edge := s.palette.Fg, s.palette.Card, s.palette.Edge
	if primary {
		color, background, edge = s.palette.AccFg, s.palette.Rail, s.palette.Rail
	}
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).Shrink(0).AlignItems(ui.Center).Gap(s.step("u-3")).Padding(0, s.metrics.setBtnPad, 0, s.metrics.setBtnPad).Radius(s.metrics.setR)
	s.partFocus(button, button.FocusVisible(), s.metrics.setR)
	button.Height(s.metrics.homeActsH)
	// The hover draws the background in bg4 (docs/design/settings-projects-plugins.html:176 .c-btn:hover:not(:disabled)).
	hovered := button.Hovered()
	if hovered {
		background = s.palette.Bg4
		if primary {
			background = s.palette.Rail
		}
	}
	button.Background(background).Border(s.palette.BorderWidth, edge)
	button.Children(func() {
		ui.Icon(c, s.declaredIcon(icon, "home")).Size(s.metrics.actIcon, s.metrics.actIcon).TextColor(color)
		ui.Text(c, label).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setText).FixedLineHeight(lineBox(s.metrics.setText, s.metrics.lineHeight)).FontWeight(int(s.options.Declared.ChromeNumber("set-btn-weight", ""))).LetterSpacing(s.metrics.setText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
	})
	return button
}

// generated:end homeActionButton

// generated:begin homeList by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeList draws the project list of the home, a list box whose options are the project rows, with the group titles and the lines that
// stand in for the rows as the element name labelled by label: a row, and rows draws its items.
func (s *Shell) homeList(c *ui.Context, name, label string, rows func()) {
	ui.Column(s.binder.Name(c, name, "")).Background(s.palette.Card).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Rule).Radius(s.metrics.homeListR).Clip().Role(ui.RoleListBox).Label(label).Children(rows)
}

// generated:end homeList

// generated:begin homeGroupTitle by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeGroupTitle draws the title of a group of rows in the project list, Pinned or Recent, showing text in the color muted. It is no
// element.
func (s *Shell) homeGroupTitle(c *ui.Context, text string) {
	ui.Text(c, text).Padding(s.metrics.homeGroupPadTop, s.metrics.homeGroupPadX, s.metrics.homeGroupPadBottom, s.metrics.homeGroupPadX).Font(s.fontToken("font")).FontSize(s.metrics.setTextXs).FixedLineHeight(lineBox(s.metrics.setTextXs, s.metrics.lineHeight)).FontWeight(int(s.options.Declared.ChromeNumber("home-group-weight", ""))).LetterSpacing(s.metrics.setTextXs * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end homeGroupTitle

// drawHomeNoRows draws the path row for a query that starts with / or ~, and the line of no match for any other query.
func (s *Shell) drawHomeNoRows(c *ui.Context) {
	query := strings.TrimSpace(s.home.query)
	if query == "" {
		return
	}
	if !strings.HasPrefix(query, "/") && !strings.HasPrefix(query, "~") {
		if isGitAddress(query) {
			// The git address that matches no project, with the button that clones it (docs/spec/projects.md#project-folder).
			s.homeEntry(c, func() {
				s.homeEntryValue(c, query)
				s.controlsButton(c, "core.home.clone", "core.home.clone", "git 저장소 가져오기", query, "", "", map[string]any{"address": query}, false, false, false, "primary", "md")
			})
			return
		}
		s.homeNoResults(c, "core.home.no-results", fmt.Sprintf("“%s”와 맞는 프로젝트가 없다.", query))
		return
	}
	// The open button is the element core.home.path, as on the page and in gpuikit; the row is no element.
	s.homeEntry(c, func() {
		s.homeEntryHint(c, "이 경로를 프로젝트로 연다:")
		s.homeEntryValue(c, query)
		s.controlsButton(c, "core.home.path", "core.home.open-path", "열기", "", "", "", map[string]any{"path": query}, false, false, false, "primary", "md")
	})
}

// generated:begin homeEntry by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeEntry draws the row that stands in for the rows of a typed path or git address that matches no project: a hint, the path or the
// address and the button that opens or clones it: a row of no element name, and items draws its items.
func (s *Shell) homeEntry(c *ui.Context, items func()) {
	ui.Row(c).Padding(s.metrics.homeEmptyPadY, s.metrics.homeEmptyPadX, s.metrics.homeEmptyPadY, s.metrics.homeEmptyPadX).FillWidth().AlignItems(ui.Center).Gap(s.metrics.homeEmptyGap).Children(items)
}

// generated:end homeEntry

// generated:begin homeEntryHint by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeEntryHint draws the hint of the row of a typed path, on one line, showing text in the color fg2. It is no element.
func (s *Shell) homeEntryHint(c *ui.Context, text string) {
	ui.Text(c, text).Shrink(0).SingleLine().Font(s.fontToken("font")).FontSize(s.metrics.setText).FixedLineHeight(lineBox(s.metrics.setText, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg2)
}

// generated:end homeEntryHint

// generated:begin homeEntryValue by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeEntryValue draws the typed path or git address of the row that stands in for the rows, in the mono font, which wraps anywhere so the
// whole value stays readable, showing text in the color fg2. It is no element.
func (s *Shell) homeEntryValue(c *ui.Context, text string) {
	ui.Text(c, text).Wrap().MinWidth(0).Shrink(1).MaxWidthPercent(100).Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setText).FixedLineHeight(lineBox(s.metrics.setText, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg2)
}

// generated:end homeEntryValue

// generated:begin homeNoResults by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeNoResults draws the line that stands in for the rows of a query that matches no project, which wraps, showing text in the color fg2.
// A nonempty name exposes the item as the element of that name, whose text the commands read.
func (s *Shell) homeNoResults(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).Padding(s.metrics.homeEmptyPadY, s.metrics.homeEmptyPadX, s.metrics.homeEmptyPadY, s.metrics.homeEmptyPadX).FillWidth().Font(s.fontToken("font")).FontSize(s.metrics.setText).FixedLineHeight(lineBox(s.metrics.setText, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg2)
}

// generated:end homeNoResults

// generated:begin homeCloneProgress by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeCloneProgress draws the last output line of git while a clone of the home runs, in the mono font on one line that its row cuts with
// an ellipsis, showing text in the color fg2. A nonempty name exposes the item as the element of that name, whose text the commands read.
func (s *Shell) homeCloneProgress(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).Padding(s.metrics.homeEmptyPadY, s.metrics.homeEmptyPadX, s.metrics.homeEmptyPadY, s.metrics.homeEmptyPadX).FillWidth().SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setText).FixedLineHeight(lineBox(s.metrics.setText, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg2)
}

// generated:end homeCloneProgress

// hexOf is the color as a hex string of its red, green and blue channels, the form a declared icon takes for its color.
func hexOf(color ui.Color) string {
	return fmt.Sprintf("#%02x%02x%02x", color.R, color.G, color.B)
}

// isGitAddress tells whether a query is a git address: it starts with https://, http://, ssh:// or git@, or it ends with .git
// (docs/spec/projects.md#project-folder).
func isGitAddress(query string) bool {
	return strings.HasPrefix(query, "https://") || strings.HasPrefix(query, "http://") || strings.HasPrefix(query, "ssh://") ||
		strings.HasPrefix(query, "git@") || strings.HasSuffix(query, ".git")
}

// drawHomeRow draws one row: the confirm state of a removal, or the letter square, the name, the badge, the path, the space count, the day, and
// the pin and remove buttons, which show while the row is selected or pinned or under the pointer.
func (s *Shell) drawHomeRow(c *ui.Context, project projectRecord, selected, separated bool) {
	if s.home.confirm == project.ID {
		// The row asks its removal: the question and the answer buttons, homeRowConfirm of the spec.
		s.homeRowConfirm(c, func() {
			s.homeRowQuestion(c, project.Title+" — 목록에서 뺄까? 폴더는 그대로 둔다.")
			s.homeRowConfirmButtons(c, func() {
				s.controlsButton(c, "core.home.confirm", "core.home.confirm", "취소", project.ID, "", "", confirmParam{project.ID, "no"}, false, false, false, "secondary", "md")
				s.controlsButton(c, "core.home.confirm", "core.home.confirm", "빼기", project.ID+":yes", "", "", confirmParam{project.ID, "yes"}, false, false, false, "danger", "md")
			})
		}, separated)
		return
	}
	// The open button and the pin and remove buttons are siblings: a button element keeps no child in the element tree, so a
	// button nested in the open button would not be found by its element name. The row, homeRow of the spec, is the design's .ln-row:
	// on acc-soft while selected, on bg4 under the pointer, and with the rule line on its top edge after another row (.ln-row+.ln-row).
	s.homeRow(c, func(hovered bool) {
		// The mark is outside the open button, which holds the name only, as the design's .ln-name button does (docs/design/settings-projects-plugins.html).
		s.drawMark(c, project.ID, project.Title)
		s.homeRowMain(c, func() {
			// The name button opens the project; the badge of an open project follows the name (homeRowName).
			s.homeRowName(c, "core.home.open", "core.home.open", project.Title, project.ID, projectParam{project.ID}, func() {
				if s.isOpen(project.ID) {
					// The badge box is keyed by its project, so the tree holds it as the element of the open project.
					s.controlsBadge(c.Key("home-open-"+project.ID), "", "", "열림", "", "acc", "", false)
				}
			})
			// The path is its own element beside the open button, as the design's .ln-path is beside .ln-name. The element tree holds
			// the text of a button as one text, so the path is outside it.
			s.homeRowPath(c, "core.home.row-path", project.Root)
			// A folder that the host cannot read and a stored layout that fails mark the row under its path; their reasons go through
			// the error display (.home-row__missing, docs/spec/projects.md#persistence).
			if _, failed := s.home.folderErrors[project.Root]; failed {
				s.homeRowMissing(c, "", "폴더를 열 수 없음")
			}
			if _, failed := s.home.layoutErrors[project.Root]; failed {
				s.homeRowMissing(c, "", "레이아웃을 열 수 없음")
			}
		})
		// The meta holds the space count and, for a project that was opened, the day of its last opening.
		s.homeRowMeta(c, func() {
			s.homeRowMetaLine(c, fmt.Sprintf("스페이스 %d", len(project.Spaces)))
			if project.LastOpened > 0 {
				s.homeRowMetaLine(c, s.homeDay(time.UnixMilli(int64(project.LastOpened))))
			}
		})
		// The buttons keep their place while they are hidden and show while the row is selected or pinned or under the pointer
		// (homeRowActions), so a hover or a selection moves nothing in the row.
		// The name and the tooltip of a row button are the project and the action (homeRowPin, homeRowRemove); the pin presses
		// core.home.pin and the remove asks by core.home.confirm with the answer ask, which removes nothing.
		s.homeRowActions(c, func() {
			pin, icon := "위에 고정", "pin"
			if project.Pinned {
				pin, icon = "고정 풀기", "pinOn"
			}
			s.homeRowPin(c, "core.home.pin", "core.home.pin", project.Title+" "+pin, icon, project.ID, projectParam{project.ID}, project.Pinned)
			s.homeRowRemove(c, "core.home.remove-ask", "core.home.confirm", project.Title+" 목록에서 빼기", "row-close", project.ID, confirmParam{project.ID, "ask"})
		}, selected, project.Pinned, hovered)
	}, project.Title, selected, separated)
}

// generated:begin homeRowMissing by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeRowMissing draws the note under the path of a project row whose folder cannot be read or whose stored layout fails, which wraps,
// showing text in the color muted. A nonempty name exposes the item as the element of that name, whose text the commands read.
func (s *Shell) homeRowMissing(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).Wrap().Font(s.fontToken("font")).FontSize(s.step("size-caption")).FixedLineHeight(s.step("line-caption")).FontWeight(s.weight("weight-regular")).LetterSpacing(s.step("size-caption") * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end homeRowMissing

// generated:begin homeRow by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeRow draws one project row of the launcher: the mark, the name and path column, the meta and the row buttons, on bg4 under the
// pointer, on acc-soft while selected, with the rule line on its top edge while it follows another row: a row of no element name, and
// children draws its items.
func (s *Shell) homeRow(c *ui.Context, children func(hovered bool), label string, selected, separated bool) {
	row := ui.Grid(c).ColumnTracks(ui.Fixed(float32(s.options.Declared.ChromeNumber("mark", "px"))), ui.Fr(1), ui.FitContent(), ui.FitContent()).MinHeight(s.metrics.homeRowMinH).Cursor(ui.CursorPointer).Padding(s.metrics.homeRowPadY, s.step("u-4"), s.metrics.homeRowPadY, s.step("u-6")).AlignItems(ui.Center).Gap(s.step("u-6")).Role(ui.RoleGroup).Label(label)
	if selected {
		row.Background(s.palette.AccSoft)
	}
	if separated {
		row.BorderColor(s.palette.Rule).BorderWidth(s.palette.BorderWidth, 0, 0, 0)
	}
	if row.Hovered() && !(selected) {
		row.Background(s.palette.Bg4)
	}
	row.Children(func() {
		children(row.Hovered())
	})
}

// generated:end homeRow

// generated:begin homeRowMain by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeRowMain draws the column of a project row that holds its name, its path and the notes of a folder or a layout that fails: a row of no
// element name, and children draws its items.
func (s *Shell) homeRowMain(c *ui.Context, children func()) {
	ui.Column(c).MinWidth(0).Children(children)
}

// generated:end homeRowMain

// generated:begin homeRowName by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeRowName draws the name button of a project row, which opens the project, in the home name text, bold, with the Open badge of an open
// project after it, showing label in the color fg. It presses the command command with params under the element name name.
func (s *Shell) homeRowName(c *ui.Context, name, command, label, item string, params any, badge func()) ui.Element {
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).ShowChildren().AlignItems(ui.Center).Gap(float32(s.options.Declared.ChromeNumber("home-name-gap", "px"))).AlignSelf(ui.Start)
	s.partFocus(button, button.FocusVisible(), 0)
	button.Children(func() {
		ui.Text(c, label).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.fontToken("font")).FontSize(s.metrics.homeNameText).FixedLineHeight(lineBox(s.metrics.homeNameText, s.metrics.lineHeight)).FontWeight(s.weight("weight-strong")).LetterSpacing(s.metrics.homeNameText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
		ui.Row(c).Margin(0, 0, 0, ui.Auto).AlignItems(ui.Center).Children(badge)
	})
	return button
}

// generated:end homeRowName

// generated:begin homeRowConfirm by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeRowConfirm draws a project row in its removal question: the question and the answer buttons on the faded error fill, with the rule
// line on its top edge while it follows another row: a row of no element name, and children draws its items.
func (s *Shell) homeRowConfirm(c *ui.Context, children func(), separated bool) {
	row := ui.Row(c).MinHeight(s.metrics.homeRowMinH).Padding(s.metrics.homeRowPadY, s.step("u-4"), s.metrics.homeRowPadY, s.step("u-6")).AlignItems(ui.Center).Gap(s.step("u-6")).Background(faded(s.palette.No, s.chromePercent("home-confirm-mix")))
	if separated {
		row.BorderColor(s.palette.Rule).BorderWidth(s.palette.BorderWidth, 0, 0, 0)
	}
	row.Children(children)
}

// generated:end homeRowConfirm

// generated:begin homeRowQuestion by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeRowQuestion draws the removal question of a project row: its name and that the folder stays, in fg on one line cut with an ellipsis,
// showing text in the color fg. It is no element.
func (s *Shell) homeRowQuestion(c *ui.Context, text string) {
	ui.Text(c, text).Grow(1).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.fontToken("font")).FontSize(s.textControl()).FixedLineHeight(lineBox(s.textControl(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textControl() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
}

// generated:end homeRowQuestion

// generated:begin homeRowConfirmButtons by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeRowConfirmButtons draws the answer buttons of the removal question of a project row, Cancel and Remove: a row of no element name, and
// buttons draws its items.
func (s *Shell) homeRowConfirmButtons(c *ui.Context, buttons func()) {
	ui.Row(c).Shrink(0).AlignItems(ui.Stretch).Gap(s.step("u-3")).Children(buttons)
}

// generated:end homeRowConfirmButtons

// generated:begin homeRowPath by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeRowPath draws the path of a project row in the mono font on one line that its row cuts with an ellipsis, whose whole text is its
// tooltip, showing text in the color fg3. It is the element name.
func (s *Shell) homeRowPath(c *ui.Context, name, text string) {
	ui.Text(s.binder.Name(c, name, ""), text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setTextXs).FixedLineHeight(lineBox(s.metrics.setTextXs, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextXs * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg3).Tooltip(text)
}

// generated:end homeRowPath

// generated:begin homeRowMeta by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeRowMeta draws the meta of a project row, a column of its lines that stand at its end and neither grow nor shrink: a row of no element
// name, and lines draws its items.
func (s *Shell) homeRowMeta(c *ui.Context, lines func()) {
	ui.Column(c).Shrink(0).AlignItems(ui.End).Children(lines)
}

// generated:end homeRowMeta

// generated:begin homeRowMetaLine by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeRowMetaLine draws a line of the meta of a project row, the space count or the day of the last opening, on one line, showing text in
// the color fg3. It is no element.
func (s *Shell) homeRowMetaLine(c *ui.Context, text string) {
	ui.Text(c, text).Shrink(0).SingleLine().Font(s.fontToken("font")).FontSize(s.metrics.setTextHelp).FixedLineHeight(lineBox(s.metrics.setTextHelp, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextHelp * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg3)
}

// generated:end homeRowMetaLine

// generated:begin homeRowActions by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// hovered is the hover of the part homeRow, which the caller passes; the row shows while it holds.
// homeRowActions draws the pin and remove buttons of a project row, kept in their place and shown while the row is selected, pinned or
// under the pointer: a row of no element name, and buttons draws its items.
func (s *Shell) homeRowActions(c *ui.Context, buttons func(), selected, pinned, hovered bool) {
	row := ui.Row(c).Shrink(0).AlignItems(ui.Stretch).Gap(s.metrics.homeRaGap)
	if !(selected || pinned || hovered) {
		row.Opacity(0)
	}
	row.Children(buttons)
}

// generated:end homeRowActions

// generated:begin homeRowPin by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeRowPin draws the pin button of a project row, pressed while the project is pinned: the declared icon icon at the named stroke home in
// the color fg2, and label is its name and its tooltip. It presses the command command with params under the element name name.
func (s *Shell) homeRowPin(c *ui.Context, name, command, label, icon, item string, params any, pressed bool) ui.Element {
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Tooltip(label).Cursor(ui.CursorPointer).Checked(pressed)
	s.partFocus(button, button.FocusVisible(), s.step("r-2"))
	button.Size(s.metrics.actW, s.metrics.buttonSmH).Shrink(0).Center().Radius(s.step("r-2"))
	color := s.palette.Fg2
	if pressed {
		color = s.palette.Warn
	}
	// The hover draws the icon in the token fg and the background in inset (docs/design/settings-projects-plugins.html,
	// .c-btn.ghost:hover:not(:disabled)).
	if button.Hovered() {
		color = s.palette.Fg
		button.Background(faded(s.palette.Fg, s.metrics.insetMix))
	}
	button.Children(func() {
		size := s.metrics.actIcon
		ui.Icon(c, s.declaredIcon(icon, "home")).Size(size, size).TextColor(color)
	})
	return button
}

// generated:end homeRowPin

// generated:begin homeRowRemove by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeRowRemove draws the remove button of a project row, which asks before the project leaves the list: the declared icon icon at the
// named stroke home in the color fg2, and label is its name and its tooltip. It presses the command command with params under the element
// name name.
func (s *Shell) homeRowRemove(c *ui.Context, name, command, label, icon, item string, params any) ui.Element {
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Tooltip(label).Cursor(ui.CursorPointer)
	s.partFocus(button, button.FocusVisible(), s.step("r-2"))
	button.Size(s.metrics.actW, s.metrics.buttonSmH).Shrink(0).Center().Radius(s.step("r-2"))
	color := s.palette.Fg2
	// The hover draws the icon in the token fg and the background in inset (docs/design/settings-projects-plugins.html,
	// .c-btn.ghost:hover:not(:disabled)).
	if button.Hovered() {
		color = s.palette.Fg
		button.Background(faded(s.palette.Fg, s.metrics.insetMix))
	}
	button.Children(func() {
		size := s.metrics.actIcon
		ui.Icon(c, s.declaredIcon(icon, "home")).Size(size, size).TextColor(color)
	})
	return button
}

// generated:end homeRowRemove

// drawMark draws the mark of a project or a plugin, the design .p-ic: the component projectMark of the capital first letter of the name on
// the hue of the id (projects.md#mark).
func (s *Shell) drawMark(c *ui.Context, id, name string) {
	s.projectMark(c, markInitial(name), id)
}

// markInitial is the capital first letter of a name, the text of its mark; an empty name has none.
func markInitial(name string) string {
	for _, r := range name {
		return strings.ToUpper(string(r))
	}
	return ""
}

// generated:begin homeFoot by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeFoot draws the key hints of the home footer, each a key cap and its label, which start a new line when they do not fit: a row of no
// element name, and pairs draws its items.
func (s *Shell) homeFoot(c *ui.Context, pairs func()) {
	ui.Row(c).Wrap().AlignContent(ui.Stretch).Padding(s.metrics.homeFootPadY, s.metrics.homeFootPadX, s.metrics.homeFootPadY, s.metrics.homeFootPadX).AlignItems(ui.Center).Gap(s.metrics.homeFootGap).Children(pairs)
}

// generated:end homeFoot

// generated:begin homeFootKey by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeFootKey draws a key hint of the home footer, its key cap and then its label: a row of no element name, and items draws its items.
func (s *Shell) homeFootKey(c *ui.Context, items func()) {
	ui.Row(c).AlignItems(ui.Center).Gap(s.metrics.homeKbdGap).Children(items)
}

// generated:end homeFootKey

// generated:begin homeFootCap by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeFootCap draws the key cap of a key hint of the home footer, in the mono font in a box of the edge line, showing text in the color
// fg2. It is no element.
func (s *Shell) homeFootCap(c *ui.Context, text string) {
	pad := [4]float32{0, s.metrics.homeKbdPadX, 0, s.metrics.homeKbdPadX}
	ui.Box(c).Shrink(0).Padding(pad[0], pad[1], pad[2], pad[3]).Radius(s.metrics.homeKbdR).Border(s.palette.BorderWidth, s.palette.Edge).Children(func() {
		ui.Text(c, text).SingleLine().Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setTextKbd).FixedLineHeight(lineBox(s.metrics.setTextKbd, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextKbd * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg2)
	})
}

// generated:end homeFootCap

// generated:begin homeFootLabel by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeFootLabel draws the label of a key hint of the home footer, on one line, showing text in the color muted. It is no element.
func (s *Shell) homeFootLabel(c *ui.Context, text string) {
	ui.Text(c, text).Shrink(0).SingleLine().Font(s.fontToken("font")).FontSize(s.metrics.setTextXs).FixedLineHeight(lineBox(s.metrics.setTextXs, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextXs * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end homeFootLabel

// homeRoom draws the room of the project home, width by height below the title bar, which holds the screen of the home: a column of
// that size, and items draws its items.
func (s *Shell) homeRoom(c *ui.Context, width, height float32, items func()) {
	ui.Column(c).Size(width, height).Children(items)
}

// generated:begin homeScreen by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeScreen draws the screen of the project home on bg1, which scrolls the launcher: a row of no element name, and items draws its items.
func (s *Shell) homeScreen(c *ui.Context, items func(), inbodyscreenworkspace bool) {
	row := ui.Scroll(c).Grow(1).Shrink(1).MinWidth(0).MinHeight(0).Background(s.palette.Bg1)
	if inbodyscreenworkspace {
		row.Hidden(true)
	}
	row.Children(items)
}

// generated:end homeScreen

// generated:begin homePad by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homePad draws the column that centres the launcher inside the home padding: a row of no element name, and items draws its items.
func (s *Shell) homePad(c *ui.Context, items func()) {
	ui.Column(c).Padding(s.metrics.homePadTop, s.metrics.homePadX, s.metrics.homePadBottom, s.metrics.homePadX).FillWidth().AlignItems(ui.Center).Children(items)
}

// generated:end homePad

// generated:begin homePanel by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homePanel draws the launcher column of the home width, whose parts stand u-6 apart: a row of no element name, and items draws its items.
func (s *Shell) homePanel(c *ui.Context, items func()) {
	ui.Column(c).FillWidth().MaxWidth(s.metrics.homeW).Gap(s.step("u-6")).Children(items)
}

// generated:end homePanel

// generated:begin homeSearchBox by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeSearchBox draws the box of the project home search: the search icon, the field and the key hint in one frame of the launcher as the
// element name labelled by label: a row, and children draws its items.
func (s *Shell) homeSearchBox(c *ui.Context, name string, children func(), label string) {
	row := ui.Row(s.binder.Name(c, name, "")).Height(s.metrics.homeSearchH).Padding(0, s.metrics.homeSearchPadEnd, 0, s.metrics.homeSearchPadStart).FillWidth().AlignItems(ui.Center).Gap(s.metrics.homeSearchGap).Background(s.palette.Bg).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.metrics.homeSearchR).Role(ui.RoleGroup).Label(label)
	if row.FocusWithin() {
		row.BorderColor(s.palette.Rail)
	}
	s.edgeFocus(row, row.FocusWithin(), s.metrics.homeSearchR, s.palette.AccSoft).Children(children)
}

// generated:end homeSearchBox

// generated:begin homeSearchIcon by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeSearchIcon draws the search icon at the start of the project home search, and returns it.
func (s *Shell) homeSearchIcon(c *ui.Context) ui.Element {
	return ui.Icon(c, s.declaredIcon("search", "home")).Size(s.metrics.homeSearchIcon, s.metrics.homeSearchIcon).Shrink(0).TextColor(s.palette.Muted)
}

// generated:end homeSearchIcon

// generated:begin homeSearchField by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// homeSearchField draws the text of the project home search, bare in its box between the icon and the key hint, a text input of now in the
// color fg. It is the element name; the caller keeps now and reads the field that it returns.
func (s *Shell) homeSearchField(c *ui.Context, name string, now *string, placeholder, label string) ui.Element {
	field := s.binder.Bound(ui.TextInputBase(c, now), name)
	if label != "" {
		field.Label(label)
	}
	field.FillWidth().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.homeSearchText).TextColor(s.palette.Fg).PlaceholderColor(s.palette.Muted).Placeholder(placeholder).FocusRing(false)
	return field
}

// generated:end homeSearchField
// generated:begin setupStatus by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// setupStatus draws the agent setup group (Integration status): the list of setup part rows and its summary/actions line: a row of no
// element name, and children draws its items.
func (s *Shell) setupStatus(c *ui.Context, children func()) {
	ui.Column(c).Children(children)
}

// generated:end setupStatus
// generated:begin setupSummary by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// setupSummary draws the summary line of the agent setup: count badge (All installed / n of m differ), Check again, Install all: a row of
// no element name, and children draws its items.
func (s *Shell) setupSummary(c *ui.Context, children func()) {
	ui.Row(c).Wrap().AlignContent(ui.Stretch).Margin(0, 0, s.metrics.setActionsMargin, 0).AlignItems(ui.Center).Gap(s.step("u-2")).Children(children)
}

// generated:end setupSummary

// generated:begin projectMark by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// projectMark draws the mark of a project or a plugin: the first letter of its name in mark-fg on the hue of its id, showing text in the
// color the chrome color mark-fg. It is no element.
func (s *Shell) projectMark(c *ui.Context, text, id string) {
	height := float32(s.options.Declared.ChromeNumber("mark", "px"))
	pad := [4]float32{0, 0, 0, 0}
	ui.Box(c).Padding(pad[0], pad[1], pad[2], pad[3]).Radius(float32(s.options.Declared.ChromeNumber("mark-r", "px"))).Background(hueColor(id, s.chromePercent("mark-saturation"), s.chromePercent("mark-lightness"))).Height(height).Width(float32(s.options.Declared.ChromeNumber("mark", "px"))).Center().Children(func() {
		ui.Text(c, text).Font(s.fontToken("font")).FontSize(s.metrics.setTextSm).FixedLineHeight(height).FontWeight(int(s.options.Declared.ChromeNumber("mark-weight", ""))).LetterSpacing(s.metrics.setTextSm * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(ui.Hex(s.options.Declared.ChromeValue("mark-fg")))
	})
}

// generated:end projectMark

// generated:begin projectColumn by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// projectColumn draws the column of the project tabs at the left or the right side of the work area, with its line on the inner edge as the
// element name labelled by label: a row, and children draws its items.
func (s *Shell) projectColumn(c *ui.Context, name string, children func(), label, place string) {
	place = s.choiceOr("projectColumn", "place", place, "left", "left", "right")
	row := ui.Column(s.binder.Name(c, name, "")).Shrink(0).Padding(s.frameLength(s.metrics.projectColumnPad), s.frameLength(s.metrics.projectColumnPad), s.frameLength(s.metrics.projectColumnPad), s.frameLength(s.metrics.projectColumnPad)).Width(s.frameLength(s.metrics.projectColumnW)).Gap(s.frameLength(s.metrics.projectColumnGap)).Background(s.palette.Card).BorderWidth(0, s.palette.BorderWidth, 0, 0).BorderColor(s.palette.Edge).Clip().Role(ui.RoleGroup).Label(label)
	if place == "right" {
		row.BorderWidth(0, 0, 0, s.palette.BorderWidth)
	}
	row.Children(children)
}

// generated:end projectColumn

// generated:begin projectRow by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// projectRow draws the row of the project tabs under the work area, with its line on the top edge, as high as its padding, a tab and the
// line: a row of no element name, and children draws its items.
func (s *Shell) projectRow(c *ui.Context, children func(), label string) {
	ui.Row(c).Shrink(0).Padding(s.frameLength(s.metrics.projectColumnPad), s.frameLength(s.metrics.projectColumnPad), s.frameLength(s.metrics.projectColumnPad), s.frameLength(s.metrics.projectColumnPad)).AlignItems(ui.Center).Gap(s.frameLength(s.metrics.tabsGap)).Background(s.palette.Card).BorderWidth(s.palette.BorderWidth, 0, 0, 0).BorderColor(s.palette.Edge).Clip().Role(ui.RoleGroup).Label(label).Children(children)
}

// generated:end projectRow

// generated:begin projectTab by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// projectTab draws a project tab chip of the title bar or of the row under the work area: its activity icon, its title and its close
// control, in front on the color of its project: the chip of the key key whose button pick makes, project-chip-h high with the padding
// project-chip-pad and the radius bar-tab-radius, the title in one line cut with an ellipsis and at most bar-tab-max-w wide, in fg3 on
// nothing, in fg on [object Object] while on, and on the hover fill while the pointer stands on it. decorate adds the gestures of its
// caller to the chip; activity draws the icon of the activity before the title, and close makes the close button that projectTabClose draws
// over the room that the chip keeps for it after the title.
func (s *Shell) projectTab(c *ui.Context, key, title string, on bool, tint ui.Color, pick func() ui.Element, decorate func(ui.Element), activity func(text float32), close func() ui.Element) {
	size := s.frameFont(s.textControl())
	pad := s.frameLength(s.metrics.projectChipPad)
	high := s.frameLength(s.metrics.projectChipH)
	radius := s.metrics.barTabRadius
	holder := ui.Box(c.Key(key)).Shrink(0)
	color, fill := s.palette.Fg3, ui.Transparent
	switch {
	case on:
		color, fill = s.palette.Fg, colorOr(tint, faded(tint, s.chromePercent("project-tab-mix")), s.alpha(s.palette.Rail, "alpha-3"))
	case holder.Hovered():
		fill = faded(s.palette.Fg, s.metrics.chipHoverMix)
	}
	holder.Children(func() {
		// The whole chip is the button, so a press above its title picks it. A control does not hold a control, so the close button
		// stands over the room that the chip keeps for it.
		chip := pick().Height(high).AlignItems(ui.Center).Radius(radius, radius, radius, radius).Label(title).Tooltip(title).Background(fill)
		decorate(chip)
		room := pad
		if close != nil {
			mark := spanWidth(c, ui.Span{Text: "✕", Size: size, Font: s.fontFamily()})
			room = s.frameLength(s.metrics.barTabGap) + mark + 2*s.frameLength(float32(s.options.Declared.ChromeNumber("bar-tab-x-pad", "px"))) + pad
		}
		icon, gap := s.activityMark(size)
		start := pad
		if activity != nil {
			start += icon + gap
		}
		chip.Children(func() {
			ui.Row(c).Padding(0, room, 0, start).Children(func() {
				ui.Text(c, title).SingleLine().Ellipsis("…").FontSize(s.frameFont(s.barTabText())).Font(s.metrics.barTabFont).MaxWidth(s.frameLength(s.metrics.barTabMaxW)).TextColor(color)
			})
		})
		if activity != nil {
			ui.Box(c).Absolute().Left(pad).Top((high - icon) / 2).Children(func() { activity(size) })
		}
		if close != nil {
			s.projectTabClose(c, close(), color, size, high, pad)
		}
	})
}

// generated:end projectTab

// generated:begin projectTabClose by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// projectTabClose draws the close control of a project tab: the button closing at the end of its chip, high high with the padding pad, its
// mark in color at the text size size, centered on the line of that size, with the padding bar-tab-x-pad on each side and the opacity
// bar-tab-x-opacity until the pointer stands on it.
func (s *Shell) projectTabClose(c *ui.Context, closing ui.Element, color ui.Color, size, high, pad float32) {
	line := lineBox(size, s.metrics.lineHeight)
	closing.Absolute().Top((high - line) / 2).Right(pad).Height(line).PaddingX(s.frameLength(float32(s.options.Declared.ChromeNumber("bar-tab-x-pad", "px")))).AlignItems(ui.Center).Label("닫기").Tooltip("닫기")
	if !closing.Hovered() {
		closing.Opacity(float32(s.options.Declared.ChromeNumber("bar-tab-x-opacity", "")))
	}
	closing.Children(func() {
		ui.Text(c, "✕").SingleLine().FontSize(size).TextColor(color)
	})
}

// generated:end projectTabClose

// generated:begin projectColumnTab by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// projectColumnTab draws a project tab of the column of the project tabs, as wide as the column with its title in the middle and its close
// control over its top right corner, in front on the color of its project: the chip of the key key whose button pick makes, as wide as
// width and project-tab-h high with the padding project-tab-pad and the radius bar-tab-radius, the title in the middle in one line cut with
// an ellipsis, in fg3 on nothing, in fg on [object Object] while on, and on the hover fill while the pointer stands on it. decorate adds
// the gestures of its caller to the button; activity draws the icon of the activity before the title, and close makes the close button that
// projectColumnTabClose draws over the top right corner of the chip.
func (s *Shell) projectColumnTab(c *ui.Context, key, title string, on bool, tint ui.Color, width float32, pick func() ui.Element, decorate func(ui.Element), activity func(text float32), close func() ui.Element) {
	size := s.frameFont(s.barTabText())
	pad := s.frameLength(s.metrics.projectTabPad)
	high := s.frameLength(s.metrics.projectTabH)
	radius := s.metrics.barTabRadius
	inset := s.frameLength(s.metrics.projectTabXInset)
	chip := ui.Box(c.Key(key)).FillWidth().Height(high).Shrink(0).Radius(radius, radius, radius, radius)
	color, fill := s.palette.Fg3, ui.Transparent
	switch {
	case on:
		color, fill = s.palette.Fg, colorOr(tint, faded(tint, s.chromePercent("project-tab-mix")), s.alpha(s.palette.Rail, "alpha-3"))
	case chip.Hovered():
		fill = faded(s.palette.Fg, s.metrics.chipHoverMix)
	}
	chip.Background(fill).Children(func() {
		// The button fills the chip, so a press anywhere on the chip picks it; the close button stands over its corner.
		name := pick()
		decorate(name)
		icon, gap := s.activityMark(size)
		lead := float32(0)
		if activity != nil {
			lead = icon + gap
		}
		name.Fill().Padding(0, pad, 0, pad+lead).Center().Label(title).Tooltip(title).Children(func() {
			ui.Text(c, title).SingleLine().Ellipsis("…").FontSize(size).Font(s.metrics.barTabFont).TextColor(color)
		})
		if activity != nil {
			// The icon and the title stand in the middle together: the title is in the middle of the room after the icon and its gap.
			text := min(spanWidth(c, ui.Span{Text: title, Size: size, Font: s.metrics.barTabFont}), width-2*pad-lead)
			ui.Box(c).Absolute().Left((width - lead - text) / 2).Top((high - icon) / 2).Children(func() { activity(size) })
		}
		if close != nil {
			s.projectColumnTabClose(c, close(), color, size, inset, chip.Hovered())
		}
	})
}

// generated:end projectColumnTab

// generated:begin projectColumnTabClose by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// projectColumnTabClose draws the close control of a project tab of the column, shown while the pointer or the keyboard focus is on its
// tab: the button closing over the top right corner of its chip at the inset inset, its mark in color at the text size size, with the
// padding bar-tab-x-pad on each side, at no opacity until its chip is shown or the keyboard focus is on it.
func (s *Shell) projectColumnTabClose(c *ui.Context, closing ui.Element, color ui.Color, size, inset float32, shown bool) {
	closing.Absolute().Top(inset).Right(inset).PaddingX(s.frameLength(float32(s.options.Declared.ChromeNumber("bar-tab-x-pad", "px")))).AlignItems(ui.Center).Label("닫기").Tooltip("닫기")
	if !shown && !closing.FocusVisible() {
		closing.Opacity(0)
	}
	closing.Children(func() {
		ui.Text(c, "✕").SingleLine().FontSize(size).TextColor(color)
	})
}

// generated:end projectColumnTabClose

// generated:begin setupControl by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// setupControl draws the control of a setup row: the state badge of the part over its file, set-caption-gap apart: a row of no element
// name, and items draws its items.
func (s *Shell) setupControl(c *ui.Context, items func()) {
	ui.Column(c).Grow(1).Basis(0).MinWidth(0).MinHeight(0).Padding(s.step("u-4"), 0, s.step("u-4"), 0).AlignItems(ui.Start).Gap(float32(s.options.Declared.ChromeNumber("set-caption-gap", "px"))).Children(items)
}

// generated:end setupControl

// generated:begin setupFile by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block

// setupFile draws the file of a setup part under its state, muted at the small text, which wraps anywhere, showing text in the color muted.
// It is no element.
func (s *Shell) setupFile(c *ui.Context, text string) {
	ui.Text(c, text).Wrap().MinWidth(0).Shrink(1).MaxWidthPercent(100).Font(s.fontToken("font")).FontSize(s.textSmall()).FixedLineHeight(lineBox(s.textSmall(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textSmall() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end setupFile
