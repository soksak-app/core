//go:build windows

package system

// Checks the mygo framework adapter on Windows with the system: a drop of files through the OLE drop target of a window, and the
// application run from an application folder (docs/spec/installation.md#application-forms).

import (
	"bufio"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/url"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"
	"sync"
	"syscall"
	"testing"
	"unsafe"

	"github.com/egoist/mygo"
	"github.com/fsnotify/fsnotify"
	sys "golang.org/x/sys/windows"

	host "github.com/soksak-app/core/packages/host/go/src"
	adapter "github.com/soksak-app/core/packages/host/mygo/src"
	"github.com/soksak-app/core/packages/host/mygo/tests/support"
	sok "github.com/soksak-app/core/packages/sok/go/src"
	sokplatform "github.com/soksak-app/core/packages/sok/go/tests/support/platform"
)

// systemHelper names the child process that runs the application with a workbench that acts on its window as the step of
// systemStep says; its value is the configuration directory.
const systemHelper = "SOKSAK_MYGO_SYSTEM_HELPER"

// systemStep names the step of the child process of systemHelper.
const systemStep = "SOKSAK_MYGO_SYSTEM_STEP"

// updateFolder is the environment variable of the child process that names the staged application folder of the update step.
const updateFolder = "SOKSAK_MYGO_UPDATE_FOLDER"

// steps holds what the workbench of the child process does with its first window, by the value of systemStep.
var steps = map[string]func(w *systemWorkbench, window host.Frontend){
	"notifications": func(w *systemWorkbench, window host.Frontend) {
		w.windowReady(window)
		// The event of the notification service for a click on the notification of a surface of the window.
		host.HandleNotificationEvent(w.host, `{"type":"activated","identifier":"[\"main\",\"surface\"]"}`)
	},
	"update": func(w *systemWorkbench, window host.Frontend) {
		w.windowReady(window)
		// The application takes a quit once it published its endpoint, which fsnotify reports as an entry of the configuration
		// directory.
		if err := awaitEndpoint(os.Getenv(systemHelper)); err != nil {
			fmt.Println("the endpoint did not appear:", err)
			return
		}
		context := host.WithFrontend(context.Background(), window)
		state, err := w.host.AppUpdateState(context)
		if err != nil || state.Available == nil {
			fmt.Println("no candidate:", state, err)
			return
		}
		fmt.Println("candidate", state.Available.Version)
		request, err := json.Marshal(host.AppUpdateApplyRequest{Bundle: os.Getenv(updateFolder)})
		if err == nil {
			err = w.host.AppUpdateApply(context, request)
		}
		if err != nil {
			fmt.Println("the update failed:", err)
		}
	},
}

// runSystemHelper runs the application of the framework adapter with the workbench of the step.
func runSystemHelper() {
	assets := support.FixtureFrontend()
	mygo.App.SetActivationPolicy(mygo.ActivationPolicyProhibited)
	workbench := &systemWorkbench{step: steps[os.Getenv(systemStep)]}
	if err := adapter.Run(assets, host.Options{ConfigDir: os.Getenv(systemHelper)}, workbench); err != nil {
		fmt.Fprintln(os.Stderr, "the application failed:", err)
		os.Exit(1)
	}
}

// systemWorkbench is the fixture workbench of the child process: it runs its step once and writes each event it receives to the
// standard output.
type systemWorkbench struct {
	support.SceneWorkbench
	host    *host.Host
	step    func(w *systemWorkbench, window host.Frontend)
	stepped sync.Once
}

func (w *systemWorkbench) Prepared(h *host.Host) { w.host = h }

func (w *systemWorkbench) Shown(window host.Frontend) {
	w.stepped.Do(func() { go w.step(w, window) })
}

func (w *systemWorkbench) Emit(window host.Frontend, name string, data ...any) {
	text, err := json.Marshal(data)
	if err != nil {
		text = []byte(err.Error())
	}
	fmt.Println("event", window.Name(), name, string(text))
	// A ready workbench closes its window on the close request, and the quit waits for that.
	if name == "project-close-request" {
		go w.host.WindowClose(host.WithFrontend(context.Background(), window))
	}
}

// windowReady says that the workbench of window declared its commands.
func (w *systemWorkbench) windowReady(window host.Frontend) {
	if err := w.host.WindowReady(host.WithFrontend(context.Background(), window)); err != nil {
		fmt.Println("the window is not ready:", err)
	}
}

// awaitEndpoint returns once endpoint.json is an entry of the configuration directory config. fsnotify reports each change of an
// entry of the directory, and the watch starts before the first look, so no change between the look and the wait is lost.
func awaitEndpoint(config string) error {
	watcher, err := fsnotify.NewWatcher()
	if err != nil {
		return err
	}
	defer watcher.Close()
	if err := watcher.Add(config); err != nil {
		return err
	}
	endpoint := filepath.Join(config, "endpoint.json")
	for {
		if _, err := os.Stat(endpoint); err == nil {
			return nil
		} else if !errors.Is(err, os.ErrNotExist) {
			return err
		}
		select {
		case _, open := <-watcher.Events:
			if !open {
				return fmt.Errorf("the watch of %s ended", config)
			}
		case err := <-watcher.Errors:
			return err
		}
	}
}

// applicationFolder returns the executable of an application folder `soksak` that holds a copy of this test binary as
// `sok-mygo.exe`, the file `version` and the sok of the setup, and the HOME entry of the environment of the child application, a
// folder of the test without an agent folder (support.InstallSetupSok).
func applicationFolder(t *testing.T) (executable, home string) {
	t.Helper()
	binary, err := os.Executable()
	if err != nil {
		t.Fatal(err)
	}
	system, err := sokplatform.Current()
	if err != nil {
		t.Fatal(err)
	}
	folder := filepath.Join(t.TempDir(), "soksak")
	if err := os.Mkdir(folder, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(folder, "version"), []byte("0.0.0\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	executable = system.ExecutablePath(filepath.Join(folder, "sok-mygo"))
	if err := support.CopyExecutable(binary, executable); err != nil {
		t.Fatal(err)
	}
	home = t.TempDir()
	if err := support.InstallSetupSok(folder, home); err != nil {
		t.Fatal(err)
	}
	return executable, "HOME=" + home
}

// running is a child process of systemHelper and the lines of its standard output.
type running struct {
	child  *exec.Cmd
	config string
	lines  chan string
	seen   []string
	ended  chan error
}

// startStep starts executable, the executable of an application folder of applicationFolder, with the workbench of step, the
// configuration directory config, the HOME entry home and the environment of env.
func startStep(t *testing.T, step, config, executable, home string, env ...string) *running {
	t.Helper()
	child := exec.Command(executable)
	// The child leads a process group of its own, so the break event of quit reaches only it.
	child.SysProcAttr = &syscall.SysProcAttr{CreationFlags: sys.CREATE_NEW_PROCESS_GROUP}
	child.Env = append(append(os.Environ(), systemHelper+"="+config, systemStep+"="+step, home), append(support.ChildTemporary(t), env...)...)
	child.Stderr = os.Stderr
	output, err := child.StdoutPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err := child.Start(); err != nil {
		t.Fatal(err)
	}
	run := &running{child: child, config: config, lines: make(chan string, 64), ended: make(chan error, 1)}
	go func() {
		for scanner := bufio.NewScanner(output); scanner.Scan(); {
			run.lines <- scanner.Text()
		}
		run.ended <- child.Wait()
		close(run.lines)
	}()
	t.Cleanup(func() { child.Process.Kill() })
	return run
}

// expect returns the first line of the standard output that holds text. The lines arrive in the order of the goroutines of the
// host, so a line that an earlier expect passed still counts.
func (r *running) expect(t *testing.T, text string) string {
	t.Helper()
	if index := slices.IndexFunc(r.seen, func(line string) bool { return strings.Contains(line, text) }); index >= 0 {
		return r.seen[index]
	}
	// An application that neither writes the line nor ends leaves the check to the limit of its runner.
	for line := range r.lines {
		r.seen = append(r.seen, line)
		if strings.Contains(line, text) {
			return line
		}
	}
	t.Fatalf("the application ended before it wrote %q, after %q\n%s", text, r.seen, support.Logged(r.config))
	return ""
}

// finished waits for the end of an application that quits by itself and returns its event log.
func (r *running) finished(t *testing.T) string {
	t.Helper()
	// An application that does not end leaves the check to the limit of its runner.
	for line := range r.lines {
		r.seen = append(r.seen, line)
	}
	if failure := <-r.ended; failure != nil {
		t.Fatalf("the application ended with %v, after %q\n%s", failure, r.seen, support.Logged(r.config))
	}
	return r.events(t)
}

// quit ends the application with the break event of the console, which the host takes as a termination request, and returns its
// event log. Windows has no signal that a process sends another; the break event reaches the process group of the child.
func (r *running) quit(t *testing.T) string {
	t.Helper()
	// The application takes a quit once it published its endpoint.
	support.Wait(t, "endpoint.json", func() bool {
		_, err := os.Stat(filepath.Join(r.config, "endpoint.json"))
		return err == nil
	}, support.Changes(t, r.config))
	if err := sys.GenerateConsoleCtrlEvent(sys.CTRL_BREAK_EVENT, uint32(r.child.Process.Pid)); err != nil {
		t.Fatal(err)
	}
	return r.finished(t)
}

// events returns the event log of the application.
func (r *running) events(t *testing.T) string {
	t.Helper()
	records, err := filepath.Glob(filepath.Join(r.config, "logs", "host-*.jsonl"))
	if err != nil || len(records) == 0 {
		t.Fatalf("the application log has no event file: %v, %v", records, err)
	}
	var log strings.Builder
	for _, file := range records {
		data, err := os.ReadFile(file)
		if err != nil {
			t.Fatal(err)
		}
		log.Write(data)
	}
	return log.String()
}

// The functions and values of the OLE drop of a test.
var (
	user32                 = sys.NewLazySystemDLL("user32.dll")
	procGetPropW           = user32.NewProc("GetPropW")
	procEnumChildWindows   = user32.NewProc("EnumChildWindows")
	procClientToScreen     = user32.NewProc("ClientToScreen")
	procGetDpiForWindow    = user32.NewProc("GetDpiForWindow")
	procSHCreateDataObject = sys.NewLazySystemDLL("shell32.dll").NewProc("SHCreateDataObject")
	procGlobalAlloc        = sys.NewLazySystemDLL("kernel32.dll").NewProc("GlobalAlloc")
	procGlobalLock         = sys.NewLazySystemDLL("kernel32.dll").NewProc("GlobalLock")
	procGlobalUnlock       = sys.NewLazySystemDLL("kernel32.dll").NewProc("GlobalUnlock")

	// iidIDataObject is IID_IDataObject.
	iidIDataObject = sys.GUID{Data1: 0x0000010e, Data4: [8]byte{0xc0, 0, 0, 0, 0, 0, 0, 0x46}}
)

const (
	cfHDrop        = 15     // CF_HDROP
	gmemMoveable   = 0x0002 // GMEM_MOVEABLE
	tymedHGlobal   = 1      // TYMED_HGLOBAL
	dropEffectCopy = 1      // DROPEFFECT_COPY
	mkLButton      = 0x0001 // MK_LBUTTON
	// The slots of the methods of IDataObject and IDropTarget after the three of IUnknown.
	slotRelease   = 2
	slotSetData   = 7
	slotDragEnter = 3
	slotDragOver  = 4
	slotDragLeave = 5
	slotDrop      = 6
)

// formatEtc is FORMATETC and storageMedium STGMEDIUM.
type (
	formatEtc struct {
		format uint16
		device uintptr
		aspect uint32
		index  int32
		tymed  uint32
	}
	storageMedium struct {
		tymed            uint32
		handle, releaser uintptr
	}
)

// comMethod calls the method in slot of the COM object, which is the first argument.
func comMethod(object uintptr, slot int, arguments ...uintptr) uintptr {
	// The object is memory of COM, whose first word is the address of its table of methods.
	table := **(***uintptr)(unsafe.Pointer(&object))
	method := *(*uintptr)(unsafe.Add(unsafe.Pointer(table), slot*int(unsafe.Sizeof(uintptr(0)))))
	result, _, _ := syscall.SyscallN(method, append([]uintptr{object}, arguments...)...)
	return result
}

// dropTargetOf is the IDropTarget that RegisterDragDrop registered for window or a window under it: OLE keeps the registered
// target of a window as its property OleDropTargetInterface.
func dropTargetOf(window uintptr) uintptr {
	name, _ := sys.UTF16PtrFromString("OleDropTargetInterface")
	// default: GetPropW answers 0 for a window without the property and sets no error.
	if target, _, _ := procGetPropW.Call(window, uintptr(unsafe.Pointer(name))); target != 0 {
		return target
	}
	var found uintptr
	procEnumChildWindows.Call(window, syscall.NewCallback(func(child, _ uintptr) uintptr {
		if target, _, _ := procGetPropW.Call(child, uintptr(unsafe.Pointer(name))); target != 0 {
			found = target
			return 0
		}
		return 1
	}), 0)
	return found
}

// fileData is a data object of the shell that holds the paths as CF_HDROP, as the drag of Explorer gives them.
func fileData(paths []string) (uintptr, error) {
	var names []uint16
	for _, path := range paths {
		wide, err := sys.UTF16FromString(path)
		if err != nil {
			return 0, err
		}
		names = append(names, wide...)
	}
	names = append(names, 0)
	// DROPFILES: the offset of the names, the point, fNC and fWide, then the names.
	const header = 20
	memory, _, err := procGlobalAlloc.Call(gmemMoveable, uintptr(header+2*len(names)))
	if memory == 0 {
		return 0, fmt.Errorf("GlobalAlloc: %w", err)
	}
	locked, _, err := procGlobalLock.Call(memory)
	if locked == 0 {
		return 0, fmt.Errorf("GlobalLock: %w", err)
	}
	// The locked block is memory of the system, not of Go.
	block := unsafe.Slice(*(**byte)(unsafe.Pointer(&locked)), header+2*len(names))
	clear(block)
	*(*uint32)(unsafe.Pointer(&block[0])) = header
	*(*uint32)(unsafe.Pointer(&block[16])) = 1
	copy(unsafe.Slice((*uint16)(unsafe.Pointer(&block[header])), len(names)), names)
	// default: GlobalUnlock answers whether the block stays locked, which it does not after its one lock.
	procGlobalUnlock.Call(memory)
	var data uintptr
	if result, _, _ := procSHCreateDataObject.Call(0, 0, 0, 0, uintptr(unsafe.Pointer(&iidIDataObject)), uintptr(unsafe.Pointer(&data))); int32(result) < 0 {
		return 0, fmt.Errorf("SHCreateDataObject: %#x", uint32(result))
	}
	format := formatEtc{format: cfHDrop, aspect: 1, index: -1, tymed: tymedHGlobal} // DVASPECT_CONTENT
	medium := storageMedium{tymed: tymedHGlobal, handle: memory}
	if result := comMethod(data, slotSetData, uintptr(unsafe.Pointer(&format)), uintptr(unsafe.Pointer(&medium)), 1); int32(result) < 0 {
		comMethod(data, slotRelease)
		return 0, fmt.Errorf("IDataObject::SetData: %#x", uint32(result))
	}
	return data, nil
}

// dropFiles drags the paths to (x, y), in points from the top-left corner of the content of window, and drops them there as Explorer
// does: it gives the OLE drop target of the window a data object with the paths, as DoDragDrop gives it. It reports whether the
// target took the drag and the drop.
func dropFiles(t *testing.T, window *adapter.Frontend, x, y float64, paths ...string) (over, dropped bool) {
	t.Helper()
	var failure error
	mygo.RunOnMain(func() {
		native := uintptr(window.NativeWindow())
		target := dropTargetOf(native)
		if target == 0 {
			failure = errors.New("the window has no OLE drop target")
			return
		}
		data, err := fileData(paths)
		if err != nil {
			failure = err
			return
		}
		defer comMethod(data, slotRelease)
		dpi, _, _ := procGetDpiForWindow.Call(native)
		scale := float64(dpi) / 96
		point := [2]int32{int32(x * scale), int32(y * scale)}
		if converted, _, err := procClientToScreen.Call(native, uintptr(unsafe.Pointer(&point))); converted == 0 {
			failure = fmt.Errorf("ClientToScreen: %w", err)
			return
		}
		// A POINTL goes by value in one register on the 64-bit targets of Windows.
		at := uintptr(uint32(point[0])) | uintptr(uint32(point[1]))<<32
		effect := uint32(dropEffectCopy)
		comMethod(target, slotDragEnter, data, mkLButton, at, uintptr(unsafe.Pointer(&effect)))
		effect = dropEffectCopy
		comMethod(target, slotDragOver, mkLButton, at, uintptr(unsafe.Pointer(&effect)))
		over = effect != 0
		if !over {
			comMethod(target, slotDragLeave)
			return
		}
		comMethod(target, slotDrop, data, 0, at, uintptr(unsafe.Pointer(&effect)))
		dropped = effect != 0
	})
	if failure != nil {
		t.Fatal(failure)
	}
	return over, dropped
}

// contract: mygo.system.file-drop-reaches-the-workbench
func TestAFileDroppedOnAWindowReachesItsWorkbenchAsTheTextOfTheFileDropView(t *testing.T) {
	_, workbench, window := support.Open(t, "drop")
	window.Show()
	support.Wait(t, "the show", window.Window().IsVisible, window.Window().OnShow)
	// The drop finds the native UI of the window once the window shows its first screen.
	support.Wait(t, "the first screen", func() bool { return slices.Contains(workbench.Received(), "draw drop") }, workbench.OnRecord)
	folder, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	file := filepath.Join(folder, "a b.txt")
	if err := os.WriteFile(file, nil, 0o644); err != nil {
		t.Fatal(err)
	}
	inner := filepath.Join(folder, "inner")
	if err := os.Mkdir(inner, 0o755); err != nil {
		t.Fatal(err)
	}
	if over, dropped := dropFiles(t, window, 40, 30, file, inner); !over || !dropped {
		t.Fatalf("the window took the drag: %v, and the drop: %v", over, dropped)
	}
	const event = "event drop files-dropped "
	var received string
	support.Wait(t, "files-dropped", func() bool {
		index := slices.IndexFunc(workbench.Received(), func(record string) bool { return strings.HasPrefix(record, event) })
		if index >= 0 {
			received = workbench.Received()[index]
		}
		return index >= 0
	}, workbench.OnRecord)
	// The port delivers the JSON text of the drop as its one value, and the workbench parses it, as the page does.
	var drop struct {
		URLs []string `json:"urls"`
		X    float64  `json:"x"`
		Y    float64  `json:"y"`
	}
	text := strings.TrimSuffix(strings.TrimPrefix(received, event+"["), "]")
	if err := json.Unmarshal([]byte(text), &drop); err != nil {
		t.Fatalf("the event holds %s: %v", received, err)
	}
	// A file URL of Windows names the volume after an empty authority (file:///C:/...), and a folder ends with a slash.
	spaced := url.URL{Scheme: "file", Path: "/" + filepath.ToSlash(file)}
	directory := url.URL{Scheme: "file", Path: "/" + filepath.ToSlash(inner) + "/"}
	if !slices.Equal(drop.URLs, []string{spaced.String(), directory.String()}) || drop.X != 40 || drop.Y != 30 {
		t.Fatalf("the workbench received %s, want the URLs %q and %q at (40, 30)", text, spaced.String(), directory.String())
	}
	if !strings.Contains(text, "a%20b.txt") {
		t.Fatalf("the URL of the file is not encoded: %s", text)
	}
}

// contract: mygo.system.file-drop-reaches-the-workbench
func TestADropOfAPathThatNoLongerResolvesIsRefused(t *testing.T) {
	missing := filepath.Join(t.TempDir(), "missing")
	if text, err := adapter.FileDropText(&mygo.FileDropEvent{Paths: []string{missing}}); err == nil || !strings.Contains(err.Error(), missing) {
		t.Fatalf("the drop gave %q, %v", text, err)
	}
}

// contract: mygo.system.notification-events-reach-the-workbench
func TestTheEventsOfTheNotificationServiceReachTheWorkbench(t *testing.T) {
	executable, home := applicationFolder(t)
	run := startStep(t, "notifications", t.TempDir(), executable, home)
	run.expect(t, "event main notification-state")
	if activated := run.expect(t, "event main notification-activated"); !strings.Contains(activated, `"surface":"surface"`) {
		t.Fatalf("the workbench received %s", activated)
	}
	run.quit(t)
}

// stagedUpdate gives the registry of config a core release for the application of the mygo host and stages its application folder
// under config. It returns the staged folder.
func stagedUpdate(t *testing.T, config string) string {
	t.Helper()
	platform, err := sok.CurrentPlatform()
	if err != nil {
		t.Fatal(err)
	}
	folder := t.TempDir()
	index := filepath.Join(folder, "index.json")
	text := fmt.Sprintf(`{"format": 4, "plugins": [], "sidecars": [], "packs": [], "revoked": {"plugins": [], "sidecars": []}, "core": {"versions": [{"version": "99.0.0", "releases": {"%s-mygo": {"url": "file:///release.zip", "sha256": "%s"}}}]}}`,
		platform, strings.Repeat("0", 64))
	if err := os.WriteFile(index, []byte(text), 0o644); err != nil {
		t.Fatal(err)
	}
	if _, err := sok.UseRegistry(config, index, sok.DefaultFetcher); err != nil {
		t.Fatal(err)
	}
	staged := filepath.Join(config, "updates", "99.0.0", "soksak")
	if err := os.MkdirAll(staged, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(staged, "version"), []byte("99.0.0\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	return staged
}

// contract: mygo.system.update-replaces-the-bundle
func TestAnUpdateQuitsTheApplicationAndStartsTheCommandThatReplacesItsFolder(t *testing.T) {
	// The host holds the configuration directory and the folder with their symbolic links resolved.
	config, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	placed, home := applicationFolder(t)
	executable, err := filepath.EvalSymlinks(placed)
	if err != nil {
		t.Fatal(err)
	}
	staged := stagedUpdate(t, config)
	// The sok of the folder answers the setup of the start (applicationFolder). The update runs a copy of that sok in the updates folder
	// of the configuration directory, and that copy records the arguments of the command that replaces the folder beside it
	// (support.UpdateArguments).
	arguments := filepath.Join(config, "updates", support.UpdateArguments)
	run := startStep(t, "update", config, executable, home, updateFolder+"="+staged)
	run.expect(t, "candidate 99.0.0")
	log := run.finished(t)
	if !strings.Contains(log, `"cause":"update"`) {
		t.Fatalf("the application log holds no update:\n%s", log)
	}
	support.Wait(t, "the command of the update", func() bool {
		_, err := os.Stat(arguments)
		return err == nil
	}, support.Changes(t, filepath.Dir(arguments)))
	data, err := os.ReadFile(arguments)
	if err != nil {
		t.Fatal(err)
	}
	want := []string{"app", "update", "--wait", fmt.Sprint(run.child.Process.Pid), "--bundle", staged, "--target", filepath.Dir(executable)}
	if got := strings.Split(strings.TrimSuffix(string(data), "\n"), "\n"); !slices.Equal(got, want) {
		t.Fatalf("the command got %v, expected %v", got, want)
	}
}
