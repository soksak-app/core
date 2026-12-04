//go:build windows

package windows

import (
	"errors"
	"testing"

	"golang.org/x/sys/windows/registry"
)

// contract: platform.windows.appearance.apps-light-theme-decides-dark
func TestTheLightThemeSettingDecidesTheDarkFlag(t *testing.T) {
	for _, c := range []struct {
		value uint64
		dark  bool
	}{
		{0, true},
		{1, false},
	} {
		dark, err := darkOfLightTheme(c.value, nil)
		if err != nil || dark != c.dark {
			t.Fatalf("AppsUseLightTheme %d: dark %v, error %v, want %v", c.value, dark, err, c.dark)
		}
	}
	if dark, err := darkOfLightTheme(0, registry.ErrNotExist); err != nil || dark {
		t.Fatalf("no setting: dark %v, error %v, want the light mode", dark, err)
	}
	if _, err := darkOfLightTheme(2, nil); err == nil || err.Error() != `application appearance: AppsUseLightTheme of HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize holds 2, not 0 or 1` {
		t.Fatalf("value 2: error %v", err)
	}
	failure := errors.New("access denied")
	if _, err := darkOfLightTheme(0, failure); !errors.Is(err, failure) {
		t.Fatalf("a failed read: error %v", err)
	}
}

// contract: platform.windows.appearance.apps-light-theme-decides-dark
func TestTheApplicationAppearanceReadsThePersonalizationOfTheUser(t *testing.T) {
	key, err := registry.OpenKey(registry.CURRENT_USER, personalizeKey, registry.QUERY_VALUE)
	if err != nil {
		t.Fatal(err)
	}
	value, _, readErr := key.GetIntegerValue("AppsUseLightTheme")
	key.Close()
	want, err := darkOfLightTheme(value, readErr)
	if err != nil {
		t.Fatal(err)
	}
	dark, err := implementation{}.ApplicationAppearanceDark()
	if err != nil || dark != want {
		t.Fatalf("dark %v, error %v, want %v", dark, err, want)
	}
}

// contract: platform.windows.appearance.watch-reports-each-change
func TestTheAppearanceWatchReportsOnlyAChangeOfTheFlag(t *testing.T) {
	var reported []bool
	watch := appearanceWatch{dark: false, changed: func(dark bool) { reported = append(reported, dark) }}
	for _, dark := range []bool{false, true, true, false} {
		watch.read(dark)
	}
	if len(reported) != 2 || !reported[0] || reported[1] {
		t.Fatalf("reported %v, want [true false]", reported)
	}
}

// contract: platform.windows.appearance.watch-reports-each-change
func TestASecondAppearanceWatchIsRefused(t *testing.T) {
	appearance.mu.Lock()
	watched := appearance.watched
	appearance.watched = true
	appearance.mu.Unlock()
	defer func() {
		appearance.mu.Lock()
		appearance.watched = watched
		appearance.mu.Unlock()
	}()
	if err := (implementation{}).WatchAppearance(func(bool) {}); err == nil || err.Error() != "the application appearance is already watched" {
		t.Fatalf("second watch: %v", err)
	}
}
