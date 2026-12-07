package main

// Checks that the mygo application links the translation of MyGo's own strings, those of its controls, dialogs and menus, for each
// language that the application is written in: MyGo shows its own strings in English in a language whose translation package the
// application does not import, and writes that to the standard error at its start.

import (
	"go/parser"
	"go/token"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// translationsPath is the import path of the translation packages of MyGo, one for each language it translates its own strings to.
const translationsPath = "github.com/egoist/mygo/locales/"

// primary is the primary language subtag of a language tag.
func primary(tag string) string {
	language, _, _ := strings.Cut(tag, "-")
	return strings.ToLower(language)
}

// Each language of the application that MyGo translates its own strings to has a translation package of MyGo that main.go imports.
func TestTheApplicationLinksMyGoTranslationsOfItsLanguages(t *testing.T) {
	catalog, err := workbench.ReadSettingsCatalog()
	if err != nil {
		t.Fatal(err)
	}
	output, err := exec.Command("go", "list", "-m", "-f", "{{.Dir}}", "github.com/egoist/mygo").Output()
	if err != nil {
		t.Fatalf("the folder of the mygo module: %v", err)
	}
	entries, err := os.ReadDir(filepath.Join(strings.TrimSpace(string(output)), "locales"))
	if err != nil {
		t.Fatal(err)
	}
	var translated []string
	for _, entry := range entries {
		if entry.IsDir() {
			translated = append(translated, entry.Name())
		}
	}
	file, err := parser.ParseFile(token.NewFileSet(), "main.go", nil, parser.ImportsOnly)
	if err != nil {
		t.Fatal(err)
	}
	var linked []string
	for _, spec := range file.Imports {
		path, err := strconv.Unquote(spec.Path.Value)
		if err != nil {
			t.Fatal(err)
		}
		if language, ok := strings.CutPrefix(path, translationsPath); ok {
			linked = append(linked, language)
		}
	}
	for _, language := range catalog.AppLanguages() {
		suits := func(translation string) bool { return primary(translation) == primary(language) }
		if slices.ContainsFunc(translated, suits) && !slices.ContainsFunc(linked, suits) {
			t.Errorf("the application is written in %s, which MyGo translates its own strings to, and main.go imports no package of %s for it (it imports %v)",
				language, translationsPath, linked)
		}
	}
}
