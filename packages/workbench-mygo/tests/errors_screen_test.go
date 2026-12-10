package workbench_test

import (
	"encoding/json"
	"errors"
	"fmt"
	"slices"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

func TestWorkbenchErrorsWithTheSameTextKeepTheirOrigins(t *testing.T) {
	var lines []string
	errors := workbench.NewShownErrors(func(line string) { lines = append(lines, line) })
	errors.ShowFrom("workbench", "placement", "failed", " @ placement")
	errors.ShowFrom("workbench", "activity tab-a", "failed", " @ activity")
	errors.ShowFrom("workbench", "placement", "failed", " @ placement")
	want := []string{"workbench: failed @ placement", "workbench: failed @ activity"}
	if !slices.Equal(lines, want) {
		t.Errorf("records are %q, want %q", lines, want)
	}
	// Two origins that report one title are one notice whose count is 2 (notices.js merges by kind and title).
	if got := errors.Toasts(); !slices.Equal(got, []string{"failed ×2"}) {
		t.Fatalf("toasts for the two origins are %q", got)
	}
	if errors.HideFrom("workbench", "activity tab-b") {
		t.Error("a source that never showed an error withdrew an occurrence")
	}
	if !errors.HideFrom("workbench", "placement") {
		t.Error("the placement source did not withdraw its occurrence")
	}
	// The count stays at the occurrences that merged (docs/spec/notifications.md#notices): withdrawing one origin leaves the notice with the other.
	if got := errors.Toasts(); !slices.Equal(got, []string{"failed ×2"}) {
		t.Fatalf("withdrawing the placement removed the activity toast: %q", got)
	}
	if !errors.HideFrom("workbench", "activity tab-a") {
		t.Error("the activity source did not withdraw its occurrence")
	}
	if got := errors.Toasts(); len(got) != 0 {
		t.Fatalf("withdrawing both sources left toasts %q", got)
	}
}

// The errors that name a closed tab are withdrawn with it; the errors of another tab and of the workbench stay
// (docs/spec/exposure.md#error-presentation).
func TestWithdrawingATabRemovesOnlyTheErrorsThatNameIt(t *testing.T) {
	errors := workbench.NewShownErrors(func(string) {})
	errors.Show("restored tab tab-a", "session s-1 is not open", "")
	errors.Show("tab error tab-a", "save failed", "")
	errors.Show("surface status card-1 tab-a", "표면 오류 · stopped", "")
	errors.ShowFrom("workbench", "program tab-a", "program failed", "")
	errors.ShowFrom("workbench", "activity tab-a", "activity failed", "")
	errors.ShowFrom("workbench", "background activity tab-a", "background activity failed", "")
	errors.Show("restored tab tab-ab", "session s-2 is not open", "")
	errors.Show("workbench", "layout failed", "")
	errors.WithdrawTab("tab-a")
	// The two session titles differ only in a digit run, so they are one entry of count 2 (docs/spec/notifications.md#notices);
	// withdrawing tab-a takes its origin and leaves the entry shown for tab-ab with the merged count.
	if got, want := errors.Toasts(), []string{"session s-2 is not open ×2", "layout failed"}; !slices.Equal(got, want) {
		t.Fatalf("toasts after the tab closed are %q, want %q", got, want)
	}
}

func TestWorkbenchRecoveryKeepsOtherOrigins(t *testing.T) {
	errors := workbench.NewShownErrors(func(string) {})
	errors.ShowFrom("workbench", "placement", "layout failed", "")
	errors.ShowFrom("workbench", "activity tab-a", "activity failed", "")
	if !errors.ShownFrom("workbench", "placement") || !errors.HideFrom("workbench", "placement") {
		t.Error("the activity error replaced the outstanding placement occurrence")
	}
	if got := errors.Toasts(); !slices.Equal(got, []string{"activity failed"}) {
		t.Errorf("placement recovery left toasts %q", got)
	}
	errors.Show("workbench", "activity failed", "")
	if !errors.HideFrom("workbench", "activity tab-a") {
		t.Error("the generic error replaced the outstanding activity occurrence")
	}
	if got := errors.Toasts(); !slices.Equal(got, []string{"activity failed ×2"}) {
		// The generic occurrence merged into the activity notice, so its count is 2 and the notice keeps it after the activity recovers.
		t.Errorf("activity recovery left toasts %q", got)
	}
}

func TestDismissedWorkbenchErrorReopensOnlyForANewOccurrence(t *testing.T) {
	var lines []string
	errors := workbench.NewShownErrors(func(line string) { lines = append(lines, line) })
	errors.ShowFrom("workbench", "placement", "failed", " @ placement")
	errors.ShowFrom("workbench", "activity tab-a", "failed", " @ activity")
	if !dismissNotice(t, errors, "failed") {
		t.Fatal("the grouped toast did not close")
	}
	errors.ShowFrom("workbench", "placement", "failed", " @ placement")
	errors.ShowFrom("workbench", "activity tab-a", "failed", " @ activity")
	if got := errors.Toasts(); len(got) != 0 {
		t.Fatalf("repeating the dismissed occurrences opened toasts %q", got)
	}
	if !errors.HideFrom("workbench", "placement") {
		t.Error("dismissing the toast lost the active placement occurrence")
	}
	errors.ShowFrom("workbench", "placement", "failed", " @ placement")
	// The occurrence after recovery shows the entry again and counts on from its two merged occurrences
	// (docs/spec/notifications.md#notices, as error-occurrences.test.mjs).
	if got := errors.Toasts(); !slices.Equal(got, []string{"failed ×3"}) {
		t.Errorf("a new placement failure opened toasts %q", got)
	}
	want := []string{"workbench: failed @ placement", "workbench: failed @ activity", "workbench: failed @ placement"}
	if !slices.Equal(lines, want) {
		t.Errorf("records are %q, want %q", lines, want)
	}
}

func TestAnErrorIsWrittenWhenTheErrorOfItsPlaceChanges(t *testing.T) {
	var lines []string
	errors := workbench.NewShownErrors(func(line string) { lines = append(lines, line) })
	errors.Show("workbench", "layout failed", " @ grid.go:1")
	errors.Show("workbench", "layout failed", " @ grid.go:1")
	errors.Show("workbench", "another failure", "")
	errors.Show("debug", "layout failed", "")
	want := []string{"workbench: layout failed @ grid.go:1", "workbench: another failure", "debug: layout failed"}
	if !slices.Equal(lines, want) {
		t.Fatalf("written lines %q, want %q", lines, want)
	}
}

func TestAWithdrawnErrorIsWrittenAgainWhenItIsShownAgain(t *testing.T) {
	var lines []string
	errors := workbench.NewShownErrors(func(line string) { lines = append(lines, line) })
	errors.Show("debug", "no file", "")
	errors.Hide("debug")
	if text, shown := errors.Text("debug"); shown {
		t.Fatalf("a withdrawn error still shows %q", text)
	}
	errors.Show("debug", "no file", "")
	if len(lines) != 2 {
		t.Fatalf("written lines %q, want the error twice", lines)
	}
}

func TestTheErrorToastShowsAndDismissesThroughTheWorkbench(t *testing.T) {
	f := noSidebarShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	const failure = "the first screen failed"
	f.shell.StartFailed(errors.New(failure))
	want := []shownRecord{{"workbench", failure}}
	if got := f.shownRecords(); !slices.Equal(got, want) {
		t.Fatalf("the workbench recorded %q, want %q", got, want)
	}
	if !hasStatusLabel(f.tester.ElementTree(), failure) {
		t.Fatalf("the toast has no status label for %q", failure)
	}
	close := element(t, f.tester, "core.notices.close", f.noticeFor(failure))
	if close.Inert || close.Actions&ui.ActionPress == 0 {
		t.Fatalf("the toast close control cannot be pressed: %+v", close)
	}
	press(t, f.tester, "core.notices.close", f.noticeFor(failure))
	f.settle()
	if f.tester.HasText(failure) || f.workbenchError() != "null" {
		t.Fatalf("the closed toast is still visible or reported")
	}
}

func hasStatusLabel(nodes []ui.ElementNode, label string) bool {
	for _, node := range nodes {
		if node.Role == ui.RoleStatus && node.Label == label || hasStatusLabel(node.Children, label) {
			return true
		}
	}
	return false
}

func TestApplicationToastMovesIntoTheActiveNativeModal(t *testing.T) {
	for _, modal := range []struct {
		name, open, close, scrim string
	}{
		{"debug", "core.debug.open", "core.debug.close", "core.debug.scrim"},
	} {
		t.Run(modal.name, func(t *testing.T) {
			f, _ := surfaceShellWithoutSidebars(t)
			const failure = "the application could not finish the operation"
			f.shell.StartFailed(errors.New(failure))
			want := []shownRecord{{"workbench", failure}}
			if got := f.shownRecords(); !slices.Equal(got, want) {
				t.Fatalf("the application recorded %q, want %q", got, want)
			}
			assertOnlyToastClose(t, f, failure)

			f.do(modal.open, nil)
			scrim := element(t, f.tester, modal.scrim, "")
			close := assertOnlyToastClose(t, f, failure)
			if child, ok := keyed(scrim.Children, "core.notices.close", f.noticeFor(failure)); !ok || child.ID != close.ID {
				t.Fatalf("the toast close control is outside the %s focus scope", modal.name)
			}

			f.do(modal.close, nil)
			assertOnlyToastClose(t, f, failure)

			f.do(modal.open, nil)
			press(t, f.tester, "core.notices.close", f.noticeFor(failure))
			f.settle()
			if got := f.workbenchError(); got != "null" {
				t.Fatalf("clicking the modal toast close left the error %s", got)
			}
			element(t, f.tester, modal.scrim, "")
			f.do(modal.close, nil)
			if _, shown := keyed(f.tester.ElementTree(), "core.notices.close", f.noticeFor(failure)); shown {
				t.Fatal("the dismissed error returned outside the modal")
			}
		})
	}
}

func assertOnlyToastClose(t *testing.T, f noticeSource, text string) ui.ElementNode {
	t.Helper()
	var controls []ui.ElementNode
	id := f.noticeFor(text)
	var collect func([]ui.ElementNode)
	collect = func(nodes []ui.ElementNode) {
		for _, node := range nodes {
			if key, ok := node.Key.(workbench.Exposed); ok && key.Name == "core.notices.close" && key.Item == id {
				controls = append(controls, node)
			}
			collect(node.Children)
		}
	}
	collect(f.elementTree())
	if len(controls) != 1 {
		t.Fatalf("the frame has %d toast close controls for %q", len(controls), text)
	}
	close := controls[0]
	if close.Inert || close.Actions&ui.ActionPress == 0 || close.Bounds.W <= 0 || close.Bounds.H <= 0 {
		t.Fatalf("the toast close control is outside the active focus scope: %+v", close)
	}
	return close
}

func TestAnErrorToastExpiresWithoutRestartingForModalOrRepaint(t *testing.T) {
	f := noSidebarShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	f.shellFixture.run("core.settings.set", map[string]any{"scope": "common", "patch": map[string]any{
		"autoDismissProblemToasts": true, "problemToastDismissSeconds": 4,
	}})
	const failure = "the operation could not finish"
	f.shellFixture.run("core.focus.set", map[string]string{"name": "core.chrome.settings"})
	workbenchFocus := f.status("core.focus")
	if workbenchFocus == "null" {
		t.Fatal("the workbench settings button has no focus")
	}

	f.shell.StartFailed(errors.New(failure))
	want := []shownRecord{{"workbench", failure}}
	if got := f.shownRecords(); !slices.Equal(got, want) {
		t.Fatalf("the workbench recorded %q, want %q", got, want)
	}
	if got := f.status("core.focus"); got != workbenchFocus {
		t.Fatalf("opening the toast moved focus from %s to %s", workbenchFocus, got)
	}
	assertOnlyToastClose(t, f, failure)

	f.timers.tick(2000)
	f.do("core.settings.open", nil)
	f.shellFixture.run("core.focus.set", map[string]string{"name": "core.settings-tab.close"})
	modalFocus := f.status("core.focus")
	if modalFocus == "null" || modalFocus == workbenchFocus {
		t.Fatalf("the settings close button did not take focus: %s", modalFocus)
	}
	f.timers.tick(1999)
	f.tester.Frame()
	f.tester.Frame()
	assertOnlyToastClose(t, f, failure)
	f.timers.tick(1)
	f.settle()
	if got := f.workbenchError(); got != "null" {
		t.Fatalf("the toast is still open after its original 4000ms: %s", got)
	}
	if _, shown := keyed(f.tester.ElementTree(), "core.notices.close", f.noticeFor(failure)); shown {
		t.Fatal("the expired toast still has a close control")
	}
	if got := f.status("core.focus"); got != modalFocus {
		t.Fatalf("expiring the toast moved focus from %s to %s", modalFocus, got)
	}
}

func TestAClosedToastDeadlineDoesNotExpireANewerEqualToast(t *testing.T) {
	f := noSidebarShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	f.shellFixture.run("core.settings.set", map[string]any{"scope": "common", "patch": map[string]any{
		"autoDismissProblemToasts": true, "problemToastDismissSeconds": 4,
	}})
	const failure = "the operation could not finish"
	f.shell.StartFailed(errors.New(failure))
	f.shownRecords()
	f.timers.tick(1000)
	press(t, f.tester, "core.notices.close", f.noticeFor(failure))
	f.settle()
	// The pointer leaves the closed toast: a toast under the pointer holds its deadline (docs/spec/notifications.md#places).
	f.tester.Move(0, 0)
	f.settle()

	// A different workbench occurrence allows the failed operation to open a new toast with the same text.
	f.shell.StartFailed(errors.New("another operation failed"))
	f.shell.StartFailed(errors.New(failure))
	f.shownRecords()
	f.timers.tick(3000)
	f.settle()
	assertOnlyToastClose(t, f, failure)

	f.timers.tick(1000)
	f.settle()
	if got := f.workbenchError(); got != "null" {
		t.Fatalf("the newer toast did not expire at its own deadline: %s", got)
	}
}

func TestErrorToastDismissalDefaultsToManualAndClosesOnlyTheSelectedToast(t *testing.T) {
	f := noSidebarShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	const first, second = "the first operation did not finish", "the second operation did not finish"
	f.shell.StartFailed(errors.New(first))
	f.shell.StartFailed(errors.New(second))
	f.shownRecords()
	f.timers.tick(10000)
	f.settle()
	firstClose := assertOnlyToastClose(t, f, first)
	secondClose := assertOnlyToastClose(t, f, second)
	// The newest notice is the lowest of the stack, which grows upward from the status bar (docs/spec/notifications.md#toasts).
	if secondClose.Bounds.Y <= firstClose.Bounds.Y {
		t.Fatalf("the toasts did not stack newest lowest: %v and %v", firstClose.Bounds, secondClose.Bounds)
	}
	press(t, f.tester, "core.notices.close", f.noticeFor(first))
	f.settle()
	if _, shown := keyed(f.tester.ElementTree(), "core.notices.close", f.noticeFor(first)); shown {
		t.Fatal("the chosen toast did not close")
	}
	assertOnlyToastClose(t, f, second)
}

func TestErrorToastSettingsApplyNewDeadlinesAndCancelOpenToasts(t *testing.T) {
	f := noSidebarShell(t, oneCard(tab("tab-aaaaaa", "plain")))
	change := func(key string, value any) {
		t.Helper()
		f.shellFixture.run("core.settings.change", map[string]any{"key": key, "scope": "common", "value": value})
	}
	const first, second, third = "the first operation did not finish", "the second operation did not finish", "the third operation did not finish"
	f.shell.StartFailed(errors.New(first))
	f.shownRecords()

	f.timers.tick(400)
	change("autoDismissProblemToasts", true)
	f.timers.tick(4999)
	f.settle()
	assertOnlyToastClose(t, f, first)
	f.timers.tick(1)
	f.settle()
	if got := f.workbenchError(); got != "null" {
		t.Fatalf("the toast did not close five seconds after enabling: %s", got)
	}

	f.shell.StartFailed(errors.New(second))
	f.shownRecords()
	f.timers.tick(200)
	change("problemToastDismissSeconds", 2)
	f.timers.tick(1999)
	f.settle()
	assertOnlyToastClose(t, f, second)
	f.timers.tick(1)
	f.settle()
	if got := f.workbenchError(); got != "null" {
		t.Fatalf("the toast did not close two seconds after changing the delay: %s", got)
	}

	f.shell.StartFailed(errors.New(third))
	f.shownRecords()
	f.timers.tick(1000)
	change("autoDismissProblemToasts", false)
	f.timers.tick(10000)
	f.settle()
	assertOnlyToastClose(t, f, third)
}

// The automatic dismissal that the common settings file holds applies from the start of the window, before any settings
// change (docs/spec/settings.md).
func TestStoredErrorToastDismissalAppliesFromTheStart(t *testing.T) {
	f := newTabShell(t, &storedHost{installed: layoutPlugins, environment: []byte(noSidebarsEnvironment), projects: []map[string]any{gridProject(oneCard(tab("tab-aaaaaa", "plain")))},
		common: map[string]any{"autoDismissProblemToasts": true, "problemToastDismissSeconds": 3}})
	f.open(t)
	const failure = "the operation could not finish"
	f.shell.StartFailed(errors.New(failure))
	f.shownRecords()
	f.timers.tick(2999)
	f.settle()
	assertOnlyToastClose(t, f, failure)
	f.timers.tick(1)
	f.settle()
	if got := f.workbenchError(); got != "null" {
		t.Fatalf("the stored setting did not close the toast after three seconds: %s", got)
	}
}

// dismissNotice closes the shown notice whose title starts with title, as the core.notices.close command does, and reports whether
// one was closed.
func dismissNotice(t *testing.T, errors *workbench.ShownErrors, title string) bool {
	t.Helper()
	for _, status := range errors.ToastStatuses() {
		if strings.HasPrefix(status.Title, title) {
			return errors.CloseNotice(status.ID)
		}
	}
	return false
}

// toasts returns the status core.toasts, newest first.
func (f *shellFixture) toasts() []workbench.ToastStatus {
	f.t.Helper()
	var state workbench.ToastState
	if err := json.Unmarshal([]byte(f.status("core.toasts")), &state); err != nil {
		f.t.Fatalf("core.toasts is %s: %v", f.status("core.toasts"), err)
	}
	return state.Toasts
}

// workbenchError returns the title of the newest shown notice as a JSON string, or null when no notice is shown.
func (f *shellFixture) workbenchError() string {
	toasts := f.toasts()
	if len(toasts) == 0 {
		return "null"
	}
	raw, err := json.Marshal(toasts[0].Title)
	if err != nil {
		f.t.Fatal(err)
	}
	return string(raw)
}

// noticeParts returns the title and the text of a notice of an error line without control characters: the text before the first ": " when
// it has 1 to 120 characters, else the words of the line that fit in 120 characters, or its first 120 characters when its first word is
// longer, and the rest after the title and its separator (docs/spec/notifications.md#notices).
func noticeParts(line string) (title, text string) {
	runes := []rune(line)
	if colon := strings.Index(line, ": "); colon > 0 && len([]rune(line[:colon])) <= 120 {
		return line[:colon], line[colon+2:]
	}
	if len(runes) <= 120 {
		return line, ""
	}
	for space := 120; space > 0; space-- {
		if runes[space] == ' ' {
			return string(runes[:space]), string(runes[space+1:])
		}
	}
	return string(runes[:120]), string(runes[120:])
}

// showsError reports whether the window shows the error line as a notice: an element holds its title, with or without the count of
// its merges, and an element holds its text when it has one (noticeParts).
func showsError(tester interface{ Texts() []string }, line string) bool {
	title, text := noticeParts(line)
	texts := tester.Texts()
	return slices.ContainsFunc(texts, func(shown string) bool { return shown == title || strings.HasPrefix(shown, title+" ×") }) &&
		(text == "" || slices.Contains(texts, text))
}

// newestNotice returns the title and the text of the newest entry of the status core.notices, or two empty strings when it has none.
func (f *shellFixture) newestNotice() (title, text string) {
	f.t.Helper()
	var state struct {
		Entries []struct {
			Title string `json:"title"`
			Text  string `json:"text"`
		} `json:"entries"`
	}
	if err := json.Unmarshal([]byte(f.status("core.notices")), &state); err != nil {
		f.t.Fatalf("core.notices is %s: %v", f.status("core.notices"), err)
	}
	if len(state.Entries) == 0 {
		return "", ""
	}
	return state.Entries[0].Title, state.Entries[0].Text
}

// noticeFor returns the id of the shown notice of the error text, or "" when none is shown.
func (f *shellFixture) noticeFor(text string) string {
	title, _ := noticeParts(text)
	for _, toast := range f.toasts() {
		if toast.Title == title || strings.HasPrefix(toast.Title, title+" ×") {
			return toast.ID
		}
	}
	return ""
}

// readWorkbenchErrorStatus returns the status core.toasts as the value that the former workbench error status held: a *string
// of the newest title, or a nil *string when no notice is shown.
func readWorkbenchErrorStatus(registry *workbench.Registry) (any, error) {
	value, err := registry.Read("core.toasts")
	if err != nil {
		return nil, err
	}
	state, ok := value.(workbench.ToastState)
	if !ok {
		return nil, fmt.Errorf("core.toasts is %T", value)
	}
	statuses := state.Toasts
	if len(statuses) == 0 {
		return (*string)(nil), nil
	}
	title := statuses[0].Title
	return &title, nil
}

// noticeSource is a fixture whose shown notices are read by title and whose element tree is drawn.
type noticeSource interface {
	noticeFor(title string) string
	elementTree() []ui.ElementNode
}

func (f *shellFixture) elementTree() []ui.ElementNode {
	return f.tester.ElementTree()
}
