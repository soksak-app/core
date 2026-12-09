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

// DrawDebugView draws the view in the look of the shell and returns its scrim, which owns the modal focus scope. Its parts are the
// components of the shell, so a test draws the view of a shell as the window draws it.
func (s *Shell) DrawDebugView(c *ui.Context, view DebugView, shown *ShownErrors) ui.Element {
	st := s.debugStyle()
	return s.drawDebugScrim(c, st, func() {
		s.drawDebugCard(c, st, view, func() {
			s.debugHead(c, func() {
				s.debugTitle(c, debugName)
				st.Close(c, s.binder.Press(c, "core.debug.close", "core.debug.close", "", nil), "닫는다")
			})
			s.drawDebugScroll(c, view, func() {
				s.drawDebugBody(c, st, func() { s.drawDebugPane(c, st, view, shown) })
			})
		})
	})
}

func (s *Shell) drawDebugPane(c *ui.Context, st DebugStyle, view DebugView, shown *ShownErrors) {
	s.debugCaption(c, "애플리케이션의 모든 진단 파일이다. 결함을 알릴 때 모두 저장한 파일을 함께 보낸다.")
	s.drawDebugActions(c, st, view)
	if view.Failure != nil {
		shown.Show(debugErrorPlace, *view.Failure, "")
	} else {
		shown.Hide(debugErrorPlace)
	}
	switch {
	case view.Viewing != nil:
		s.drawDebugFile(c, st, *view.Viewing, view.TextTail)
	case view.Timeline != nil:
		s.drawDebugTimeline(c, st, *view.Timeline)
	case view.State != nil:
		s.drawDebugState(c, st, *view.State)
	default:
		s.drawDebugList(c, st, view.Entries)
	}
}

func (s *Shell) drawDebugActions(c *ui.Context, st DebugStyle, view DebugView) {
	operation := view.Operation
	saving := operation != nil && operation.Action == "save-all" && operation.State == "running"
	s.debugActions(c, func() {
		s.drawDebugButton(c, st, "core.debug.save-all", "core.debug.save-all", "", "모두 저장", "", nil, saving, 0)
		s.drawDebugButton(c, st, "core.debug.timeline", "core.debug.timeline", "", "타임라인", "", nil, false, 0)
	})
	if saving && operation.Writing {
		s.drawDebugProgress(c, st, operation)
	}
}

func (s *Shell) drawDebugList(c *ui.Context, st DebugStyle, entries []DebugEntry) {
	states := DebugStateFiles(entries)
	for _, file := range entries {
		s.drawDebugFileRow(c, st, file, slices.Contains(states, file.Path))
	}
}

func (s *Shell) drawDebugFile(c *ui.Context, st DebugStyle, file DebugShown, textTail bool) {
	s.debugBar(c, func() {
		s.drawDebugButton(c, st, "core.debug.list", "core.debug.list", "", "목록", "", nil, false, 0)
		s.debugPath(c, file.Path+" · "+sizeText(file.Size))
		if file.Truncated {
			s.debugNote(c, "", "앞부분 생략")
		}
	})
	if file.Kind == "image" {
		s.debugImage(c, "core.debug.image", file.Path, file.Image)
		return
	}
	text := s.debugFileText(c, "core.debug.text", file.Text)
	if textTail {
		// The framework resolves the semantic end against this frame's actual
		// layout. No estimated height or synthetic scroll offset is published.
		text.ScrollIntoView(ui.ScrollIntoViewOptions{Block: ui.ScrollEnd})
	}
}

func (s *Shell) drawDebugState(c *ui.Context, st DebugStyle, state DebugStateView) {
	s.debugBar(c, func() {
		s.drawDebugButton(c, st, "core.debug.state.list", "core.debug.list", "", "목록", "", nil, false, 0)
		s.debugPath(c, state.Path)
	})
	// The choice of the compared state file is the select of the component set; 비교 안 함 is the empty value, which ends the comparison.
	options := []RadioChoice{{Value: "", Text: "비교 안 함"}}
	for _, file := range state.Compare {
		options = append(options, RadioChoice{Value: file, Text: file})
	}
	with := state.With
	s.debugChoiceRow(c, func() {
		s.controlsSelect(c, "core.debug.state.with", "core.debug.option", "core.settings-tab.select-value", "비교할 상태 파일", "", options, &with, false,
			"core.debug.state.compare", func(value string) map[string]any { return map[string]any{"with": value} }).FillWidth()
	})
	s.debugRows(c, "core.debug.state.differences", "차이", func() {
		for i, difference := range state.Differences {
			s.binder.Name(c, "core.debug.state.difference", strconv.Itoa(i))
			s.drawDebugLineText(c, st, differenceLine(difference))
		}
	})
	s.debugRows(c, "core.debug.state.tree", "상태", func() {
		for i, line := range state.Lines {
			s.binder.Name(c, "core.debug.state.line", strconv.Itoa(i))
			s.drawDebugLineText(c, st, line)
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

func (s *Shell) drawDebugTimeline(c *ui.Context, st DebugStyle, timeline DebugTimeline) {
	s.debugBar(c, func() {
		s.drawDebugButton(c, st, "core.debug.timeline.list", "core.debug.list", "", "목록", "", nil, false, 0)
		label := "따라가기 다시 시작"
		if timeline.Following {
			label = "따라가기 멈춤"
		}
		s.drawDebugButton(c, st, "core.debug.timeline.follow", "core.debug.timeline.follow", "", label, "", map[string]any{"on": !timeline.Following}, false, 0)
		if timeline.Older {
			s.drawDebugButton(c, st, "core.debug.timeline.older", "core.debug.timeline.older", "", "이전 행", "", nil, false, 0)
		}
		if timeline.Omitted > 0 {
			line := fmt.Sprintf("앞쪽 %d행은 보관하지 않음", timeline.Omitted)
			s.debugNote(c, "core.debug.timeline.omitted", line)
		}
		// The text field of the rows sits in the bar after its buttons and fills the rest of the bar (docs/spec/debug.md).
		s.drawDebugFilterField(c, st, timeline, "text", "text", "찾을 글자", timeline.Filter.Text)
	})
	s.drawTimelineFilters(c, st, timeline)
	s.debugSaveRow(c, func() {
		s.drawDebugButton(c, st, "core.debug.timeline.save", "core.debug.timeline.save", "", "선택한 행 저장", "", nil, false, 0)
		s.debugNote(c, "core.debug.timeline.warning", selectionWarning)
	})
	s.debugRows(c, "core.debug.timeline.rows", "타임라인", func() {
		for index, row := range timeline.Rows {
			s.drawDebugTimelineRow(c, st, index, row)
		}
	})
}

func (s *Shell) drawTimelineFilters(c *ui.Context, st DebugStyle, timeline DebugTimeline) {
	filter := timeline.Filter
	// Each control of the filter is an item of debugFilterRow, which starts at its basis and shares a line with the others.
	items := []func(){}
	// Each select of the filter is the select of the component set, filling its item, and sets its member of the filter.
	for _, choice := range []struct {
		member, label, now string
		values             []string
	}{
		{"channel", "channel", filter.Channel, []string{"other", "debug", "all"}},
		{"level", "가장 낮은 level", filter.Level, []string{"error", "warn", "info", "debug", "trace"}},
		{"layer", "layer", filter.Layer, []string{"all", "native", "host", "workbench", "page", "plugin", "sidecar", "sok"}},
	} {
		options := make([]RadioChoice, 0, len(choice.values))
		for _, value := range choice.values {
			options = append(options, RadioChoice{Value: value, Text: value})
		}
		member, now, label := choice.member, choice.now, choice.label
		items = append(items, func() {
			s.controlsSelect(c, "core.debug.timeline."+member, "core.debug.option", "core.settings-tab.select-value", label, "", options, &now, false,
				"core.debug.timeline.filter", func(value string) map[string]any { return map[string]any{member: value} }).FillWidth()
		})
	}
	for _, field := range []struct{ member, name, label, value string }{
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
		items = append(items, func() { s.drawDebugFilterField(c, st, timeline, field.member, field.name, field.label, field.value) })
	}
	s.debugFilterRow(c, items...)
}
