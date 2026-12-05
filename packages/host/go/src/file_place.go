package host

// The save place of a new document (docs/spec/plugins.md#pluginjson): the host shows the save panel in the project root of
// the window and answers the chosen file relative to that root.

import (
	"context"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

// FilePlaceRequest is the argument of the filePlace call: the file name that the save panel offers.
type FilePlaceRequest struct {
	Name string `json:"name"`
}

// FilePlaced is the answer of filePlace: the chosen file relative to the project root, or nil when the person cancelled.
type FilePlaced struct {
	Path *string `json:"path"`
}

// FilePlaceName refuses a name that is not a file name: empty, `.`, `..`, or holding a separator.
func FilePlaceName(name string) error {
	if name == "" || name == "." || name == ".." || strings.ContainsAny(name, `/\`) {
		return fmt.Errorf("file place: name %s is not a file name", name)
	}
	return nil
}

// FilePlaceRelative answers chosen relative to root with `/` between its parts, after the symbolic links of root and of the
// folder of chosen are resolved, and refuses a place that is not inside root.
func FilePlaceRelative(root, chosen string) (string, error) {
	outside := fmt.Errorf("file place: %s is outside the project %s", chosen, root)
	realRoot, err := filepath.EvalSymlinks(root)
	if err != nil {
		return "", fmt.Errorf("file place: %s: %w", root, err)
	}
	folder, err := filepath.EvalSymlinks(filepath.Dir(chosen))
	if err != nil {
		return "", fmt.Errorf("file place: %s: %w", chosen, err)
	}
	relative, err := filepath.Rel(realRoot, filepath.Join(folder, filepath.Base(chosen)))
	if err != nil || relative == "." || relative == ".." || strings.HasPrefix(relative, ".."+string(filepath.Separator)) {
		return "", outside
	}
	return filepath.ToSlash(relative), nil
}

// FilePlace is the page's filePlace call: it asks where to save the name in the project root of the window, through its save
// panel or the client that watches its host.dialog, and answers the chosen file relative to that root.
func (h *Host) FilePlace(ctx context.Context, requestJSON json.RawMessage) (FilePlaced, error) {
	request, err := argument[FilePlaceRequest]("request", requestJSON)
	if err != nil {
		return FilePlaced{}, err
	}
	if err := FilePlaceName(request.Name); err != nil {
		return FilePlaced{}, err
	}
	s, err := h.surface(ctx)
	if err != nil {
		return FilePlaced{}, err
	}
	root := s.ProjectRoot()
	if root == "" {
		return FilePlaced{}, fmt.Errorf("file place: the window shows no project")
	}
	chosen, err := h.savePath(ctx, s, request.Name, root)
	if err != nil {
		return FilePlaced{}, fmt.Errorf("file place: save panel: %w", err)
	}
	if chosen == "" {
		return FilePlaced{}, nil
	}
	relative, err := FilePlaceRelative(root, chosen)
	if err != nil {
		return FilePlaced{}, err
	}
	return FilePlaced{Path: &relative}, nil
}

// FolderSaveRequest is the argument of the folderSave call: the name of the new folder that the save panel offers.
type FolderSaveRequest struct {
	SuggestedName string `json:"suggestedName"`
}

// FolderSaveName refuses a suggested name that is not one path element: empty, `.`, `..`, or holding a separator or a NUL character.
func FolderSaveName(name string) error {
	if name == "" || name == "." || name == ".." || strings.ContainsAny(name, "/\\\x00") {
		return fmt.Errorf("folder save: name %s is not a file name", name)
	}
	return nil
}

// projectsFolder returns the base folder of new projects (docs/spec/projects.md#project-folder): the common setting projectsFolder
// of the configuration directory, or its declared default when the setting is absent, with a leading ~/ expanded to the home
// folder. It creates the folder when it does not exist, because the new project that the save panel names goes into it.
func (h *Host) projectsFolder() (string, error) {
	common, err := commonSettings(filepath.Join(h.workspace.directory, "settings.json"))
	if err != nil {
		return "", err
	}
	var declaration struct {
		Settings struct {
			Defaults Record `json:"defaults"`
		} `json:"settings"`
	}
	if err := json.Unmarshal(workbenchDeclaration, &declaration); err != nil {
		return "", fmt.Errorf("workbench.json: %w", err)
	}
	folder, err := storedSetting(common, declaration.Settings.Defaults, "projectsFolder")
	if err != nil {
		return "", err
	}
	if rest, ok := strings.CutPrefix(folder, "~/"); ok {
		home, err := os.UserHomeDir()
		if err != nil {
			return "", fmt.Errorf("projects folder %s: the home folder is unknown: %w", folder, err)
		}
		folder = filepath.Join(home, rest)
	}
	if err := os.MkdirAll(folder, 0o755); err != nil {
		return "", fmt.Errorf("projects folder: %w", err)
	}
	return folder, nil
}

// FolderSave is the page's folderSave call (docs/spec/native-host.md): it shows the save panel of the window in the projects folder
// with the suggested name and answers the absolute path that the person chose, or nil when the person cancelled. It creates no
// folder other than the projects folder.
func (h *Host) FolderSave(ctx context.Context, requestJSON json.RawMessage) (*string, error) {
	request, err := argument[FolderSaveRequest]("request", requestJSON)
	if err != nil {
		return nil, err
	}
	if err := FolderSaveName(request.SuggestedName); err != nil {
		return nil, err
	}
	s, err := h.surface(ctx)
	if err != nil {
		return nil, err
	}
	folder, err := h.projectsFolder()
	if err != nil {
		return nil, fmt.Errorf("folder save: %w", err)
	}
	chosen, err := h.savePath(ctx, s, request.SuggestedName, folder)
	if err != nil {
		return nil, fmt.Errorf("folder save: save panel: %w", err)
	}
	if chosen == "" {
		return nil, nil
	}
	if !filepath.IsAbs(chosen) {
		return nil, fmt.Errorf("folder save: the save panel answered %s, which is not an absolute path", chosen)
	}
	return &chosen, nil
}
