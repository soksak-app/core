package workbench

import (
	"os"
	"regexp"
	"strings"
	"testing"
)

// The look preview draws its box, its cards, their heads, their bodies and the spans of the sample lines with the parts generated from
// settings.json (settingsPreview, settingsPreviewCard, settingsPreviewHead, settingsPreviewBody, settingsPreviewSpan), and sets no look of
// its own, as the page does (docs/spec/settings.md#look, F1987-61.06).
func TestThePreviewDrawsTheGeneratedPreviewParts(t *testing.T) {
	src, err := os.ReadFile("components_settings.go")
	if err != nil {
		t.Fatal(err)
	}
	body := regexp.MustCompile(`(?s)\nfunc \(s \*Shell\) drawPreview\(c \*ui\.Context, label string\) \{\n(.*?)\n\}\n`).FindSubmatch(src)
	if body == nil {
		t.Fatal("components_settings.go has no drawPreview")
	}
	drawn := string(body[1])
	for _, part := range []string{"s.settingsPreview(c, ", "s.settingsPreviewCard(c, ", "s.settingsPreviewHead(c, ", "s.cardHeadDot(c)", "s.settingsPreviewBody(c, ", "s.settingsPreviewSpan(c, "} {
		if !strings.Contains(drawn, part) {
			t.Errorf("drawPreview does not call %s", part)
		}
	}
	for _, setter := range []string{".Background(", ".Border(", ".BorderWidth(", ".Radius(", ".Padding(", ".Gap(", ".Font(", ".FontSize(", ".TextColor(", ".Height("} {
		if strings.Contains(drawn, setter) {
			t.Errorf("drawPreview sets the look %s itself", setter)
		}
	}
}
