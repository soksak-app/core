package workbench_test

import (
	"encoding/json"
	"testing"
)

// notificationControl is a control of core.settings-tab that the Notifications group test reads.
type notificationControl struct {
	Name     string   `json:"name"`
	Key      *string  `json:"key"`
	On       *bool    `json:"on"`
	Value    *string  `json:"value"`
	Options  []string `json:"options"`
	Disabled bool     `json:"disabled"`
}

// notificationControls reads the controls of the shown settings tab by key: the first control of each key, which the parts of its component
// follow in the status (docs/spec/settings.md#controls).
func notificationControls(f *shellFixture) map[string]*notificationControl {
	f.t.Helper()
	controls := map[string]*notificationControl{}
	list := notificationControlList(f)
	for i := range list {
		if key := list[i].Key; key != nil && controls[*key] == nil {
			controls[*key] = &list[i]
		}
	}
	return controls
}

// notificationControlList reads every control of the shown settings tab in its status order.
func notificationControlList(f *shellFixture) []notificationControl {
	f.t.Helper()
	value, err := f.shell.Registry().Read("core.settings-tab")
	if err != nil {
		f.t.Fatal(err)
	}
	text, err := json.Marshal(value)
	if err != nil {
		f.t.Fatal(err)
	}
	var status struct {
		Controls []notificationControl `json:"controls"`
	}
	if err := json.Unmarshal(text, &status); err != nil {
		f.t.Fatal(err)
	}
	return status.Controls
}

// The group Notifications of the behavior page draws the rows of the workbench declaration as the web draws them: each label, description,
// control, default and dependency, in the declared order (docs/spec/notifications.md#settings).
func TestTheNotificationGroupDrawsItsDeclaredRows(t *testing.T) {
	f := opened(t)
	f.run("core.settings-tab.nav", map[string]any{"page": "behavior"})
	f.tester.SetSize(1200, 3200)
	f.settle()

	for _, text := range []string{
		"알림은 세 곳에 나온다: 카드 상태줄(그 카드의 알림), 토스트(앱 알림), 알림 센터(전부).",
		"토스트 모양", "앱 알림과, 보고 있지 않은 카드의 오류·경고가 뜨는 모양. 창 아래, 상태줄 위에 나타난다.", "카드", "한 줄", "덱",
		"알림 센터", "제목줄 종을 누르면 여는 모양.", "팝오버", "서랍",
		"조용히", "켜면 오류만 토스트로 띄우고 나머지는 알림 센터에만 쌓는다.",
		"오류·경고 자동 닫힘", "끄면 오류·경고 토스트는 ×로만 닫힌다. 성공·정보는 4초 뒤 늘 닫힌다.",
		"닫힐 때까지", "초",
	} {
		if !f.tester.HasText(text) {
			t.Errorf("the group 알림 draws no %q; the texts are %q", text, f.tester.Texts())
		}
	}

	// The label of noticeCenterStyle also names the bell of the title bar, so the row is found by its count: the bell and the row both show it.
	rows := 0
	for _, text := range f.tester.Texts() {
		if text == "알림 센터" {
			rows++
		}
	}
	if rows < 2 {
		t.Errorf("the group 알림 draws no row labeled 알림 센터 (it shows the label %d times, the bell included)", rows)
	}

	previous := float32(-1)
	for _, label := range []string{"토스트 모양", "조용히", "오류·경고 자동 닫힘", "닫힐 때까지"} {
		rect, ok := f.tester.Find(label)
		if !ok {
			t.Fatalf("no label %s in %q", label, f.tester.Texts())
		}
		if rect.Y <= previous {
			t.Errorf("the row %s is not drawn below the row before it", label)
		}
		previous = rect.Y
	}

	controls := notificationControls(f)
	// A Segmented is its box, core.settings-tab.segmented, followed by one choice entry per segment in order (docs/spec/settings.md#controls).
	choice := func(key string, options []string, value string) {
		t.Helper()
		var box *notificationControl
		var entries []notificationControl
		for _, entry := range notificationControlList(f) {
			if entry.Key == nil || *entry.Key != key {
				continue
			}
			switch entry.Name {
			case "core.settings-tab.segmented":
				box = &entry
			case "core.settings-tab.choice":
				entries = append(entries, entry)
			}
		}
		if box == nil {
			t.Fatalf("the group 알림 has no segmented box for %s", key)
		}
		if len(entries) != len(options) {
			t.Fatalf("the control %s has %d choice entries, want %d", key, len(entries), len(options))
		}
		for i, want := range options {
			entry := entries[i]
			if entry.Value == nil || *entry.Value != want || entry.On == nil || *entry.On != (want == value) {
				t.Errorf("the choice entry %d of %s is %v on %v, want %s on %v", i, key, entry.Value, entry.On, want, want == value)
			}
		}
	}
	choice("toastStyle", []string{"card", "line", "deck"}, "card")
	choice("noticeCenterStyle", []string{"popover", "drawer"}, "popover")
	for _, key := range []string{"quietToasts", "autoDismissProblemToasts"} {
		control, ok := controls[key]
		if !ok || control.Name != "core.settings-tab.set" || control.On == nil || *control.On {
			t.Errorf("the control %s is not a switch that is off by default: %+v", key, control)
		}
	}
	seconds, ok := controls["problemToastDismissSeconds"]
	if !ok || seconds.Name != "core.settings-tab.step" || seconds.Value == nil || *seconds.Value != "5" {
		t.Fatalf("the control problemToastDismissSeconds is %+v, want a stepper of 5", seconds)
	}
	if !seconds.Disabled {
		t.Error("problemToastDismissSeconds is enabled while autoDismissProblemToasts is off")
	}
	f.click("core.settings-tab.set", "autoDismissProblemToasts")
	if notificationControls(f)["problemToastDismissSeconds"].Disabled {
		t.Error("problemToastDismissSeconds stays disabled after autoDismissProblemToasts is switched on")
	}
	f.click("core.settings-tab.set", "quietToasts")
	if on := notificationControls(f)["quietToasts"].On; on == nil || !*on {
		t.Error("quietToasts is not on after its switch was pressed")
	}
}
