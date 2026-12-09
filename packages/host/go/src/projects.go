// Project folder check, folder selection, project creation, and project opening.

package host

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"syscall"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
)

type ProjectFolder struct {
	Root     string `json:"root"`
	Identity string `json:"identity"`
}

// ProjectFolder returns the real path and the directory identifier of root.
func (h *Host) ProjectFolder(rootJSON json.RawMessage) (ProjectFolder, error) {
	root, err := argument[string]("root", rootJSON)
	if err != nil {
		return ProjectFolder{}, err
	}
	return ResolveProjectFolder(root)
}

// ResolveProjectFolder replaces ~ with the home directory and returns the real path and the directory identifier of the directory root
// after following symbolic links. It fails when root is not a directory.
func ResolveProjectFolder(root string) (ProjectFolder, error) {
	if strings.TrimSpace(root) == "" {
		return ProjectFolder{}, fmt.Errorf("project directory is empty")
	}
	if root == "~" || strings.HasPrefix(root, "~/") || strings.HasPrefix(root, "~\\") {
		home, err := os.UserHomeDir()
		if err != nil {
			return ProjectFolder{}, err
		}
		root = filepath.Join(home, strings.TrimLeft(root[1:], "/\\"))
	}
	path, err := filepath.Abs(root)
	if err != nil {
		return ProjectFolder{}, err
	}
	requested := path
	path, err = filepath.EvalSymlinks(path)
	if err != nil {
		return ProjectFolder{}, folderError(requested, err)
	}
	info, err := os.Stat(path)
	if err != nil {
		return ProjectFolder{}, folderError(requested, err)
	}
	if !info.IsDir() {
		return ProjectFolder{}, fmt.Errorf("not a project directory: %s", path)
	}
	current, err := platform.Current()
	if err != nil {
		return ProjectFolder{}, err
	}
	identity, err := current.DirectoryIdentity(path, info)
	return ProjectFolder{Root: path, Identity: identity}, err
}

// folderError converts the error of a folder that could not be checked to the contract sentence that carries the one requested path. Both hosts produce the same sentence
// (workspace.folder.messages of docs/spec/host-contract.md).
func folderError(path string, err error) error {
	switch {
	case errors.Is(err, fs.ErrNotExist), errors.Is(err, syscall.ENOTDIR):
		return fmt.Errorf("project directory does not exist: %s", path)
	case errors.Is(err, fs.ErrPermission):
		return fmt.Errorf("project directory is not readable: %s", path)
	}
	var errno syscall.Errno
	if errors.As(err, &errno) {
		return fmt.Errorf("project directory cannot be resolved: %s (errno %d)", path, int(errno))
	}
	return fmt.Errorf("project directory cannot be resolved: %s: %w", path, err)
}

type ProjectOpen struct {
	ID       string          `json:"id"`
	Root     string          `json:"root"`
	Separate bool            `json:"separate"`
	Geometry *WindowGeometry `json:"geometry"`
}

// RecordProjectFront stores the event host.project.front of the project that a window shows in front, after the window is shown
// (docs/spec/logging.md#entrances). key tells whether the window is the key window. appActive tells whether the
// application is active, and is nil when that state could not be read.
func RecordProjectFront(window, project string, key bool, appActive *bool) {
	EmitHost(LevelInfo, "host.project.front", map[string]any{"window": window, "project": project, "key": key, "app_active": appActive})
}

// recordProjectFront reads the key state of the owner window and the active state of the application after the owner is
// shown, and stores them with RecordProjectFront. A failed read of the application state is reported and stored as nil.
func recordProjectFront(window, project string, front windowFront) {
	key := front.IsFocused()
	active, err := projectFrontActive()
	if err != nil {
		LogError("project front", err)
		RecordProjectFront(window, project, key, nil)
		return
	}
	RecordProjectFront(window, project, key, &active)
}

// projectFrontActive reads whether the application is the active application, on the UI thread. A test of ProjectOpen replaces
// it, because a test has no running application.
var projectFrontActive = func() (bool, error) {
	system, err := platform.Current()
	if err != nil {
		return false, err
	}
	return mainThreadResult(system.ApplicationActive)
}

type ProjectOpened struct {
	Local  bool `json:"local"`
	Staged bool `json:"staged"`
}

func (h *Host) ProjectOpen(ctx context.Context, reqJSON json.RawMessage) (ProjectOpened, error) {
	req, err := argument[ProjectOpen]("request", reqJSON)
	if err != nil {
		return ProjectOpened{}, err
	}
	current, err := h.surface(ctx)
	if err != nil {
		return ProjectOpened{}, err
	}
	if !validProjectID(req.ID) {
		return ProjectOpened{}, fmt.Errorf("invalid project id")
	}
	folder, err := ResolveProjectFolder(req.Root)
	if err != nil {
		return ProjectOpened{}, err
	}
	h.opening.Lock()
	defer h.opening.Unlock()
	h.mu.Lock()
	owner := h.owners[req.ID]
	if owner != nil {
		local := owner == current
		owner.projects[req.ID] = folder.Root
		staged := owner.pendingProjects[req.ID]
		h.mu.Unlock()
		if !local {
			owner.windowEvent("project-activate", req.ID)
			// The window comes in front of the other windows of the application as the key window; it does not activate the
			// application, whose activation the system may refuse (docs/spec/projects.md).
			owner.fronts.Show()
			order.fronted(owner)
			recordProjectFront(owner.name, req.ID, owner.fronts)
		}
		return ProjectOpened{Local: local, Staged: staged}, nil
	}
	separate := req.Separate && len(current.projects) > 0
	h.mu.Unlock()
	owner = current
	if separate {
		owner = h.newWindow("project-"+req.ID, "/?project="+req.ID)
	}
	h.mu.Lock()
	owner.projects[req.ID] = folder.Root
	if owner.pendingProjects == nil {
		owner.pendingProjects = make(map[string]bool)
	}
	owner.pendingProjects[req.ID] = true
	h.owners[req.ID] = owner
	h.mu.Unlock()
	if req.Geometry != nil && req.Geometry.Width > 0 && req.Geometry.Height > 0 {
		mainThreadStep(func() {
			owner.window.SetSize(req.Geometry.Width, req.Geometry.Height)
			owner.window.SetPosition(float64(req.Geometry.X), float64(req.Geometry.Y))
			prepareWindow(owner.window)
		})
	}
	h.notifyWorkspace()
	return ProjectOpened{Local: owner == current, Staged: true}, nil
}

type ProjectShown struct {
	Project json.RawMessage `json:"project,omitempty"`
}

type ShownProject struct {
	ID    string `json:"id"`
	Root  string `json:"root"`
	Title string `json:"title"`
}

// ProjectShown commits the project displayed by a page after its project data is ready.
func (h *Host) ProjectShown(ctx context.Context, reqJSON json.RawMessage) error {
	req, err := argument[ProjectShown]("request", reqJSON)
	if err != nil {
		return err
	}
	if len(req.Project) == 0 {
		return fmt.Errorf("argument request.project is missing")
	}
	current, err := h.surface(ctx)
	if err != nil {
		return err
	}
	h.opening.Lock()
	defer h.opening.Unlock()
	if string(req.Project) == "null" {
		current.mu.Lock()
		current.shown, current.root = "", ""
		current.mu.Unlock()
		current.setTitle(windowTitle())
		return nil
	}
	project, err := argument[ShownProject]("request.project", req.Project)
	if err != nil {
		return err
	}
	if !validProjectID(project.ID) {
		return fmt.Errorf("invalid project id")
	}
	folder, err := ResolveProjectFolder(project.Root)
	if err != nil {
		return err
	}
	h.mu.Lock()
	owner := h.owners[project.ID]
	if owner != current {
		h.mu.Unlock()
		return fmt.Errorf("project %s is not owned by this window", project.ID)
	}
	root, ok := current.projects[project.ID]
	if !ok || root != folder.Root {
		h.mu.Unlock()
		return fmt.Errorf("project %s root does not match its owned folder", project.ID)
	}
	current.mu.Lock()
	current.shown, current.root = project.ID, folder.Root
	current.mu.Unlock()
	delete(current.pendingProjects, project.ID)
	h.mu.Unlock()
	current.setTitle(project.Title + titleSuffix())
	return nil
}

func validProjectID(id string) bool {
	if id == "" {
		return false
	}
	for _, c := range id {
		if !(c >= 'a' && c <= 'z' || c >= '0' && c <= '9' || c == '-') {
			return false
		}
	}
	return true
}

func (h *Host) ProjectRelease(idJSON json.RawMessage) error {
	id, err := argument[string]("id", idJSON)
	if err != nil {
		return err
	}
	h.mu.Lock()
	owner := h.owners[id]
	if owner != nil {
		delete(owner.projects, id)
		delete(owner.pendingProjects, id)
	}
	delete(h.owners, id)
	empty := owner != nil && len(owner.projects) == 0
	released := h.activities.Release(id)
	h.mu.Unlock()
	if released {
		h.announceProjectActivity()
	}
	// A release of the shown project clears the shown root at once, even when another project is still held: the window shows no
	// project until the page shows one explicitly. A window with no project left shows
	// the library, so the title is cleared with it.
	if owner != nil {
		owner.mu.Lock()
		shownReleased := owner.shown == id
		if shownReleased {
			owner.shown, owner.root = "", ""
		}
		owner.mu.Unlock()
		if empty || shownReleased {
			owner.setTitle(windowTitle())
		}
	}
	h.notifyWorkspace()
	return nil
}

// ProjectActivityRequest is the publication of the activities of the spaces of a project (docs/spec/activity.md#activity-of-a-project).
type ProjectActivityRequest struct {
	ID     string                   `json:"id"`
	Spaces map[string]SpaceActivity `json:"spaces"`
}

// ProjectActivity records the activities of the spaces of a project that the calling window holds, and sends the record to every
// window when it changed.
func (h *Host) ProjectActivity(ctx context.Context, reqJSON json.RawMessage) error {
	req, err := argument[ProjectActivityRequest]("request", reqJSON)
	if err != nil {
		return err
	}
	current, err := h.surface(ctx)
	if err != nil {
		return err
	}
	h.mu.Lock()
	owner := ""
	if held := h.owners[req.ID]; held != nil {
		owner = held.name
	}
	changed, err := h.activities.Publish(current.name, owner, req.ID, req.Spaces)
	h.mu.Unlock()
	if err != nil {
		return err
	}
	if changed {
		h.announceProjectActivity()
	}
	return nil
}

// ProjectRemoveAsk asks the window that shows the project whether the project may be removed and returns its answer;
// it returns true at once when no other window shows the project (docs/spec/projects.md).
func (h *Host) ProjectRemoveAsk(ctx context.Context, idJSON json.RawMessage) (bool, error) {
	id, err := argument[string]("id", idJSON)
	if err != nil {
		return false, err
	}
	current, err := h.surface(ctx)
	if err != nil {
		return false, err
	}
	h.mu.Lock()
	owner := h.owners[id]
	h.mu.Unlock()
	if owner == nil || owner == current {
		return true, nil
	}
	asked, err := h.removals.Begin(id, owner.name)
	if err != nil {
		return false, err
	}
	owner.Emit("project-remove-request", id)
	return <-asked, nil
}

// ProjectRemoveAnswer answers the removal request that ProjectRemoveAsk sent to this window.
func (h *Host) ProjectRemoveAnswer(answerJSON json.RawMessage) error {
	answer, err := argument[struct {
		ID      string `json:"id"`
		Allowed bool   `json:"allowed"`
	}]("answer", answerJSON)
	if err != nil {
		return err
	}
	return h.removals.Answer(answer.ID, answer.Allowed)
}

func (h *Host) FolderChoose(ctx context.Context) (*string, error) {
	s, err := h.surface(ctx)
	if err != nil {
		return nil, err
	}
	// A cancelled dialog answers null, as on every host (docs/spec/host-calls.json).
	path, err := h.folderPath(ctx, s, "프로젝트 폴더 선택")
	if err != nil || path == "" {
		return nil, err
	}
	return &path, nil
}

type CreateProject struct {
	Parent string `json:"parent"`
	Name   string `json:"name"`
}

func (h *Host) ProjectCreate(reqJSON json.RawMessage) (ProjectFolder, error) {
	req, err := argument[CreateProject]("request", reqJSON)
	if err != nil {
		return ProjectFolder{}, err
	}
	parent, err := ResolveProjectFolder(req.Parent)
	if err != nil {
		return ProjectFolder{}, err
	}
	name := strings.TrimSpace(req.Name)
	if name == "" || name == "." || name == ".." || strings.ContainsAny(name, "/\\\x00") {
		return ProjectFolder{}, fmt.Errorf("invalid project folder name")
	}
	destination := filepath.Join(parent.Root, name)
	if err := os.Mkdir(destination, 0755); err != nil {
		return ProjectFolder{}, err
	}
	return ResolveProjectFolder(destination)
}

// CloneProject is the request of ProjectClone: the repository address and the target folder that the clone creates.
type CloneProject struct {
	Address string `json:"address"`
	Target  string `json:"target"`
}

// ProjectClone clones the address into the target folder, which must not exist, and returns the target folder. The clone runs the
// git program with the address after --, so an address that starts with - is read as an address and never as an option. A failed
// clone removes the target folder that it created, and the error carries the output of git.
func (h *Host) ProjectClone(ctx context.Context, reqJSON json.RawMessage) (ProjectFolder, error) {
	req, err := argument[CloneProject]("request", reqJSON)
	if err != nil {
		return ProjectFolder{}, err
	}
	address := strings.TrimSpace(req.Address)
	if address == "" {
		return ProjectFolder{}, fmt.Errorf("the address is empty")
	}
	if strings.HasPrefix(address, "-") {
		return ProjectFolder{}, fmt.Errorf("the address starts with -")
	}
	target := filepath.Clean(req.Target)
	if !filepath.IsAbs(target) {
		return ProjectFolder{}, fmt.Errorf("the target is not an absolute path: %s", req.Target)
	}
	if _, err := ResolveProjectFolder(filepath.Dir(target)); err != nil {
		return ProjectFolder{}, fmt.Errorf("%s is not a folder", filepath.Dir(target))
	}
	if _, err := os.Lstat(target); err == nil {
		return ProjectFolder{}, fmt.Errorf("%s already exists", target)
	} else if !errors.Is(err, fs.ErrNotExist) {
		return ProjectFolder{}, err
	}
	window, hasWindow := frontendOf(ctx)
	// The output of git is read through one pipe, so each line reaches the window in the order that git wrote it.
	reader, writer := io.Pipe()
	cmd := exec.Command("git", "clone", "--progress", "--", address, target)
	cmd.Stdout = writer
	cmd.Stderr = writer
	if err := cmd.Start(); err != nil {
		writer.Close()
		reader.Close()
		var notFound *exec.Error
		if errors.As(err, &notFound) {
			return ProjectFolder{}, fmt.Errorf("git is not installed or not on PATH")
		}
		return ProjectFolder{}, err
	}
	// The address is not stored in the events, because it can carry credentials (docs/spec/logging.md#entrances).
	EmitHost(LevelInfo, "host.clone.start", map[string]any{"target": target, "pid": cmd.Process.Pid})
	var output strings.Builder
	read := make(chan struct{})
	routine.Go("clone-output", func() {
		defer close(read)
		scanner := bufio.NewScanner(reader)
		scanner.Split(splitCloneLines)
		for scanner.Scan() {
			line := scanner.Text()
			if strings.TrimSpace(line) == "" {
				continue
			}
			output.WriteString(line + "\n")
			EmitHost(LevelInfo, "host.clone.line", map[string]any{"line": line})
			if hasWindow {
				window.Emit("project-clone", map[string]string{"line": line})
			}
		}
	})
	waitErr := cmd.Wait()
	writer.Close()
	<-read
	// cmd.ProcessState is set once Wait returns, so the exit code of git is known here; it is -1 when a signal ended git.
	EmitHost(LevelInfo, "host.clone.end", map[string]any{"target": target, "pid": cmd.Process.Pid, "status": cmd.ProcessState.ExitCode()})
	if waitErr != nil {
		if _, statErr := os.Lstat(target); statErr == nil {
			if removeErr := os.RemoveAll(target); removeErr != nil {
				return ProjectFolder{}, fmt.Errorf("%s remains after the failed clone: %w", target, removeErr)
			}
		}
		return ProjectFolder{}, fmt.Errorf("%s", strings.TrimSpace(output.String()))
	}
	return ResolveProjectFolder(target)
}

// splitCloneLines ends a line at a line feed or a carriage return, because git rewrites its progress line with carriage returns.
func splitCloneLines(data []byte, atEOF bool) (int, []byte, error) {
	if i := bytes.IndexAny(data, "\r\n"); i >= 0 {
		return i + 1, data[:i], nil
	}
	if atEOF && len(data) > 0 {
		return len(data), data, nil
	}
	return 0, nil, nil
}
