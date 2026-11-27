package workbench

import (
	"fmt"
	"slices"
	"strconv"
	"time"

	"github.com/egoist/mygo/ui"
)

// The debug view (docs/spec/debug.md): a dialog that lists the files of the logs folder and shows a file, a state file or the
// timeline of the event files. It draws the values of `core.debug`, and the shell runs its commands.

const (
	debugName        = "디버그"
	debugErrorPlace  = "debug"
	selectionWarning = "저장한 파일에는 입력한 글자가 들어 있을 수 있다."
	debugMonoFont    = "monospace"
)

// DebugShown is the file that the view shows. Kind is `text` or `image`, and Image is set for an image.
type DebugShown struct {
	Path      string
	Size      int64
	Truncated bool
	Kind      string
	Text      string
	Image     ui.ImageSource
}

// DebugStateView is the state file that the view shows: its tree lines, the state file it is compared with or empty, the
// differences, and the state files of the list that it can be compared with.
type DebugStateView struct {
	Path        string
	Lines       []string
	With        string
	Differences []DebugDifference
	Compare     []string
}

// DebugFilter is the filter of the timeline, whose members are the parameters of `core.debug.timeline.filter`.
type DebugFilter struct {
	Channel     string `json:"channel"`
	Level       string `json:"level"`
	Layer       string `json:"layer"`
	Text        string `json:"text"`
	Class       string `json:"class"`
	Event       string `json:"event"`
	EventPrefix string `json:"event_prefix"`
	Surface     string `json:"surface"`
	Session     string `json:"session"`
	Cid         string `json:"cid"`
	Run         string `json:"run"`
	From        string `json:"from"`
	To          string `json:"to"`
}

// DebugRow is a row of the timeline: its text line, with two spaces before a row that is only context.
type DebugRow struct {
	Line     string
	Context  bool
	Selected bool
}

// DebugTimeline is the shown timeline. Drafts holds the text of a filter field that has not been submitted, by its filter
// member, and lives across builds, so the shell keeps it with the timeline.
type DebugTimeline struct {
	Filter    DebugFilter
	Rows      []DebugRow
	Older     bool
	Following bool
	Omitted   int
	Drafts    map[string]string
}

// DebugOperation is the running or last operation. Writing is set with Written and Total for a save of the logs folder.
type DebugOperation struct {
	Action  string
	Path    string
	State   string
	Written int64
	Total   int64
	Writing bool
}

// DebugView is what the debug view draws. At most one of Viewing, Timeline and State is set, and without one the view shows
// the list.
type DebugView struct {
	// CardWidth is the chrome metric `dbg-card-w` of workbench.json, and CardMaxHeight is `set-card-max-h` of the window height.
	CardWidth     float32
	CardMaxHeight float32
	Entries       []DebugEntry
	Viewing       *DebugShown
	// TextTail asks the actual text element to reveal its end in this frame only.
	TextTail  bool
	Timeline  *DebugTimeline
	State     *DebugStateView
	Operation *DebugOperation
	Failure   *string
	// Scroll receives the scroll position of the shown content.
	Scroll *ui.ScrollState
	Style  DebugStyle
}

// DebugStyle is the look of the card: the colors of the theme, the chrome metrics of workbench.json that .set-card and .dbg-card of
// packages/workbench/app.css name, and the drawing of the close switch.
type DebugStyle struct {
	Card, Background, Edge, Rail, Fg, Muted, Scrim               ui.Color
	Border, Radius, ButtonRadius, Top                            float32
	HeadH, HeadGap, HeadPadStart, HeadPadEnd                     float32
	ShadowY, ShadowBlur, ShadowAlpha                             float32
	PanePadX, PaneTop, PaneBottom                                float32
	RowGap, RowH, ActW, BarGap, CaptionGap                       float32
	ActionsGap, ActionsMargin, FieldPadY, Space1, Space2, Space3 float32
	LineHeight, TextControl, TextSmall                           float32
	Plain                                                        PlainControls
	Close                                                        func(c *ui.Context, button ui.Element, title string)
}

// mono draws the text of a file or a row, the .dbg-card__text and .dbg-card__rows of packages/workbench/app.css.
func (st DebugStyle) mono(text ui.Element) ui.Element {
	return text.Wrap().Selectable().Font(debugMonoFont).FontSize(st.TextSmall).LineHeight(st.LineHeight)
}

func sizeText(size int64) string {
	switch {
	case size < 1024:
		return fmt.Sprintf("%d B", size)
	case size < 1024*1024:
		return fmt.Sprintf("%.1f KB", float64(size)/1024)
	}
	return fmt.Sprintf("%.1f MB", float64(size)/1024/1024)
}

// TimeText is a modification time in milliseconds since the epoch as local text in the language of the locale, written as a page writes
// a date: Korean has its own form and any other language has the form of English.
func TimeText(modified int64, locale string) string {
	moment := time.UnixMilli(modified)
	if firstPart(locale, "-") == "ko" {
		noon := "오전"
		if moment.Hour() >= 12 {
			noon = "오후"
		}
		return moment.Format("2006. 1. 2. ") + noon + moment.Format(" 3:04:05")
	}
	return moment.Format("1/2/2006, 3:04:05 PM")
}

func megabytes(size int64) string { return fmt.Sprintf("%.1f", float64(size)/1024/1024) }

// DrawDebugView draws the view and returns its scrim, which owns the modal focus scope.
func DrawDebugView(c *ui.Context, binder *Binder, view DebugView, shown *ShownErrors) ui.Element {
	st := view.Style
	return drawDebugScrim(c, binder, st, func() {
		drawDebugCard(c, binder, view, func() {
			drawDebugHead(c, st, func() {
				drawDebugTitle(c, st)
				st.Close(c, binder.Press(c, "core.debug.close", "core.debug.close", "", nil), "닫는다")
			})
			drawDebugScroll(c, view, func() {
				drawDebugBody(c, st, func() { drawDebugPane(c, binder, view, shown) })
			})
		})
	})
}

func drawDebugPane(c *ui.Context, binder *Binder, view DebugView, shown *ShownErrors) {
	st := view.Style
	drawDebugCaption(c, st, "애플리케이션의 모든 진단 파일이다. 결함을 알릴 때 모두 저장한 파일을 함께 보낸다.")
	drawDebugActions(c, binder, view)
	if view.Failure != nil {
		shown.Show(debugErrorPlace, *view.Failure, "")
	} else {
		shown.Hide(debugErrorPlace)
	}
	switch {
	case view.Viewing != nil:
		drawDebugFile(c, binder, st, *view.Viewing, view.TextTail)
	case view.Timeline != nil:
		drawDebugTimeline(c, binder, st, *view.Timeline)
	case view.State != nil:
		drawDebugState(c, binder, st, *view.State)
	default:
		drawDebugList(c, binder, st, view.Entries)
	}
}

func drawDebugActions(c *ui.Context, binder *Binder, view DebugView) {
	st := view.Style
	operation := view.Operation
	saving := operation != nil && operation.Action == "save-all" && operation.State == "running"
	drawDebugActionRow(c, st, func() {
		drawDebugButton(c, binder, st, "core.debug.save-all", "core.debug.save-all", "", "모두 저장", nil).Disabled(saving)
		drawDebugButton(c, binder, st, "core.debug.timeline", "core.debug.timeline", "", "타임라인", nil)
	})
	if saving && operation.Writing {
		drawDebugProgress(c, binder, st, operation)
	}
}

func drawDebugList(c *ui.Context, binder *Binder, st DebugStyle, entries []DebugEntry) {
	states := DebugStateFiles(entries)
	for _, file := range entries {
		drawDebugFileRow(c, binder, st, file, slices.Contains(states, file.Path))
	}
}

func drawDebugFile(c *ui.Context, binder *Binder, st DebugStyle, file DebugShown, textTail bool) {
	drawDebugBar(c, st, func() {
		drawDebugButton(c, binder, st, "core.debug.list", "core.debug.list", "", "목록", nil)
		drawDebugPath(c, st, file.Path+" · "+sizeText(file.Size))
		if file.Truncated {
			drawDebugNote(c, st, "앞부분 생략")
		}
	})
	if file.Kind == "image" {
		drawDebugImage(c, binder, st, file)
		return
	}
	drawDebugFileText(c, binder, st, file, textTail)
}

func drawDebugState(c *ui.Context, binder *Binder, st DebugStyle, state DebugStateView) {
	drawDebugBar(c, st, func() {
		drawDebugButton(c, binder, st, "core.debug.state.list", "core.debug.list", "", "목록", nil)
		drawDebugPath(c, st, state.Path)
	})
	with := state.With
	if with == "" {
		with = debugWithout
	}
	drawDebugCompare(c, binder, st, &with, state.Compare)
	drawDebugGroup(binder.Name(c, "core.debug.state.differences", ""), "차이", func() {
		for i, difference := range state.Differences {
			binder.Name(c, "core.debug.state.difference", strconv.Itoa(i))
			drawDebugLineText(c, st, differenceLine(difference))
		}
	})
	drawDebugGroup(binder.Name(c, "core.debug.state.tree", ""), "상태", func() {
		for i, line := range state.Lines {
			binder.Name(c, "core.debug.state.line", strconv.Itoa(i))
			drawDebugLineText(c, st, line)
		}
	})
}

func differenceLine(difference DebugDifference) string {
	value := func(text *string) string {
		if text == nil {
			return "(없음)"
		}
		return *text
	}
	return fmt.Sprintf("%s: %s -> %s", difference.Path, value(difference.A), value(difference.B))
}

func drawDebugTimeline(c *ui.Context, binder *Binder, st DebugStyle, timeline DebugTimeline) {
	drawDebugBar(c, st, func() {
		drawDebugButton(c, binder, st, "core.debug.timeline.list", "core.debug.list", "", "목록", nil)
		label := "따라가기 다시 시작"
		if timeline.Following {
			label = "따라가기 멈춤"
		}
		drawDebugButton(c, binder, st, "core.debug.timeline.follow", "core.debug.timeline.follow", "", label, map[string]any{"on": !timeline.Following})
		if timeline.Older {
			drawDebugButton(c, binder, st, "core.debug.timeline.older", "core.debug.timeline.older", "", "이전 행", nil)
		}
		if timeline.Omitted > 0 {
			line := fmt.Sprintf("앞쪽 %d행은 보관하지 않음", timeline.Omitted)
			drawDebugNamedNote(binder.Name(c, "core.debug.timeline.omitted", ""), st, line)
		}
	})
	drawTimelineFilters(c, binder, st, timeline)
	drawDebugSaveRow(c, binder, st)
	drawDebugGroup(binder.Name(c, "core.debug.timeline.rows", ""), "타임라인", func() {
		for index, row := range timeline.Rows {
			drawDebugTimelineRow(c, binder, st, index, row)
		}
	})
}

func drawTimelineFilters(c *ui.Context, binder *Binder, st DebugStyle, timeline DebugTimeline) {
	filter := timeline.Filter
	drawDebugFilterRow(c, st, func() {
		drawDebugFilterSelect(c, binder, st, "channel", "channel", "channel", filter.Channel, []string{"other", "debug", "all"})
		drawDebugFilterSelect(c, binder, st, "level", "level", "가장 낮은 level", filter.Level, []string{"error", "warn", "info", "debug", "trace"})
		drawDebugFilterSelect(c, binder, st, "layer", "layer", "layer", filter.Layer,
			[]string{"all", "native", "host", "workbench", "page", "plugin", "sidecar", "sok"})
		for _, field := range []struct{ member, name, label, value string }{
			{"text", "text", "찾을 글자", filter.Text},
			{"class", "class", "class", filter.Class},
			{"event", "event", "event 이름", filter.Event},
			{"event_prefix", "event-prefix", "event 이름의 앞부분", filter.EventPrefix},
			{"surface", "surface", "surface", filter.Surface},
			{"session", "session", "session", filter.Session},
			{"cid", "cid", "correlation identifier", filter.Cid},
			{"run", "run", "run 식별자", filter.Run},
			{"from", "from", "시작 시각 (UTC)", filter.From},
			{"to", "to", "끝 시각 (UTC)", filter.To},
		} {
			drawDebugFilterField(c, binder, st, timeline, field.member, field.name, field.label, field.value)
		}
	})
}
