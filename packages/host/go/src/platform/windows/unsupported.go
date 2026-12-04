//go:build windows

package windows

import (
	"fmt"
	"net"
	"os"
	"os/exec"
	"time"
	"unsafe"

	"github.com/soksak-app/core/packages/host/go/src/platform"
)

// implementation is the platform.Platform of Windows.
type implementation struct{}

func init() { platform.Register(implementation{}) }

// unsupported returns the error for the operation name, which is not implemented on Windows.
func unsupported(name string) error {
	return fmt.Errorf("%s is not implemented on windows", name)
}

// unreachable fails in an operation that has no error result. On Windows, Run ends with the not implemented error before it opens a window,
// so this operation is not called. If it is called, that start contract is broken, so it stops with an error that names the operation.
func unreachable(name string) {
	panic(unsupported(name))
}

func (implementation) PrepareWindow(platform.Window) error {
	return unsupported("window preparation")
}

func (implementation) Fullscreen(platform.Window, bool, func(platform.FullscreenResult, string)) error {
	return unsupported("full screen")
}

func (implementation) ObserveResponder(platform.Window, func()) (unsafe.Pointer, error) {
	return nil, unsupported("first responder observation")
}

func (implementation) EndResponderObservation(unsafe.Pointer) {}

func (implementation) ObserveCursor(platform.Window, func()) (unsafe.Pointer, error) {
	return nil, unsupported("cursor observation")
}

func (implementation) EndCursorObservation(unsafe.Pointer) {}

func (implementation) ObserveSheet(platform.Window, func()) (unsafe.Pointer, error) {
	return nil, unsupported("sheet observation")
}

func (implementation) EndSheetObservation(unsafe.Pointer) {}

func (implementation) HoldDialogs(platform.Window, func(uint64, string)) (unsafe.Pointer, error) {
	return nil, unsupported("dialog hold")
}

func (implementation) ReleaseDialogs(unsafe.Pointer) {}

func (implementation) AnswerDialog(_ uint64, _ []string, _ bool, answered func(string)) {
	answered(unsupported("dialog answer").Error())
}

func (implementation) TitlebarHeight(platform.Window) (float64, error) {
	return 0, unsupported("window title bar")
}

func (implementation) SetTitlebarHeight(platform.Window, float64) error {
	return unsupported("window title bar")
}

func (implementation) WindowControls(platform.Window) (platform.Rect, error) {
	return platform.Rect{}, unsupported("window controls")
}

func (implementation) WindowFactsBegin(platform.Window) (platform.WindowFactsRead, error) {
	return platform.WindowFactsRead{}, unsupported("window state")
}
func (implementation) WindowFactsFinish(platform.WindowFactsRead) (string, error) {
	return "", unsupported("window state")
}
func (implementation) WindowOnScreen(platform.Window) (bool, error) {
	return false, unsupported("window on screen")
}
func (implementation) WindowRefreshRate(platform.Window) (*int, error) {
	return nil, unsupported("window refresh rate")
}
func (implementation) WindowContentSize(platform.Window) (float64, float64, error) {
	return 0, 0, unsupported("window content size")
}
func (implementation) WindowColorSpace(platform.Window) (string, error) {
	return "", unsupported("window color space")
}
func (implementation) ProcessFootprint(int) (platform.ProcessFootprint, error) {
	return platform.ProcessFootprint{}, unsupported("process footprint")
}
func (implementation) BundleOriginalPath(string) (string, error) {
	return "", unsupported("bundle original path")
}
func (implementation) ProcessorTime() (time.Duration, error) {
	return 0, unsupported("processor time")
}

func (implementation) LoginShell() (string, error) {
	return "", unsupported("login shell")
}
func (implementation) SecretSet(string, string, []byte) error {
	return unsupported("secret store")
}
func (implementation) SecretGet(string, string) ([]byte, bool, error) {
	return nil, false, unsupported("secret store")
}
func (implementation) SecretDelete(string, string) error {
	return unsupported("secret store")
}
func (implementation) ConfigureMainWindow(platform.Window, bool) error {
	return unsupported("main window configuration")
}
func (implementation) RevealAfterLoad(platform.Window) error {
	return unsupported("window reveal")
}
func (implementation) PlaceNewWindow(platform.Window) error {
	return unsupported("new window placement")
}
func (implementation) SetMainWebview(platform.Window) error {
	return unsupported("main webview identity")
}
func (implementation) FileDrop(unsafe.Pointer, func(string)) error {
	return unsupported("file drop")
}
func (implementation) MainWebview(platform.Window) (unsafe.Pointer, error) {
	return nil, unsupported("main webview identity")
}
func (implementation) SampleThreads(string) error {
	return unsupported("thread sampling")
}

func (implementation) StallHeartbeat() (uint64, uint64) {
	unreachable("stall heartbeat")
	return 0, 0
}

func (implementation) HoldConnectionActivity(bool) error {
	return unsupported("connection activity")
}

func (implementation) StallSchedule() (int32, uint64, error) {
	return 0, 0, unsupported("process schedule")
}

func (implementation) StallAwaitAwake() {
	unreachable("stall await awake")
}

func (implementation) CollectGarbage(unsafe.Pointer) error {
	return unsupported("JavaScript garbage collection")
}

func (implementation) ClipboardRead(string) (platform.ClipboardValue, error) {
	return platform.ClipboardValue{}, unsupported("clipboard read")
}
func (implementation) ClipboardWriteText(string) error { return unsupported("clipboard text write") }
func (implementation) OpenLink(string) error           { return unsupported("link open") }
func (implementation) DiagnosticReportsDirectory() (string, error) {
	return "", unsupported("crash reports")
}
func (implementation) StartNotifications(func(string)) error {
	return unsupported("system notifications")
}
func (implementation) PostNotification(string, string, string) error {
	return unsupported("system notifications")
}
func (implementation) RemoveNotification(string) error { return unsupported("system notifications") }

func (implementation) WindowHit(platform.Window, float64, float64) (string, error) {
	return "", unsupported("window hit testing")
}

func (implementation) MoveWindow(platform.Window, float64, float64) error {
	return unsupported("window placement")
}

func (implementation) RaiseWindow(platform.Window) error {
	return fmt.Errorf("host.window.raise is not implemented on this platform")
}

func (implementation) LowerWindow(platform.Window) error {
	return fmt.Errorf("host.window.lower is not implemented on this platform")
}

func (implementation) Screens() (string, error) {
	return "", unsupported("display list")
}

func (implementation) BlockAsyncSignals() error {
	return unsupported("the asynchronous signal mask")
}

func (implementation) OnTermination(func(os.Signal, int)) error {
	return unsupported("termination requests")
}

func (implementation) OnQuitRequest(func(int, string)) error {
	return unsupported("quit requests")
}

// QuitEventType has no current event: the application does not run on this platform.
func (implementation) QuitEventType() int { return -1 }

// AnswerQuitRequests has nothing to answer because no termination request was received. When OnQuitRequest fails, the application does not start.
func (implementation) AnswerQuitRequests() {}

// CancelQuitRequests has nothing to cancel because no termination request was received.
func (implementation) CancelQuitRequests() {}

func (implementation) OnMemoryPressure(func(string, uint64)) error {
	return unsupported("memory pressure reports")
}

func (implementation) InjectMemoryPressure(string) error {
	return unsupported("memory pressure reports")
}

func (implementation) RequireMainThread() error {
	return unsupported("main-thread functions")
}

// SelectDisplayBackend selects nothing: Windows has one window system, so there is no display backend to select.
func (implementation) SelectDisplayBackend() error { return nil }

// CheckDisplay checks nothing: Windows has one window system, so the display that the framework opened is the one that the host
// needs.
func (implementation) CheckDisplay() error { return nil }

func (implementation) InstantWindowResize() error {
	return unsupported("window resize animation")
}

func (implementation) PullNativeEvents([]byte) (int, error) {
	return 0, unsupported("native event pull")
}

func (implementation) NativeEventWake() (int, error) {
	return 0, unsupported("native event wake")
}

func (implementation) TakeNativeEventLoss(uint8) (uint64, uint64, error) {
	return 0, 0, unsupported("native event loss")
}

func (implementation) SetNativeEventPolicy([5]int8) error {
	return unsupported("native event policy")
}

func (implementation) MonotonicNanos() (uint64, error) {
	return 0, unsupported("monotonic clock")
}

func (implementation) SetEventBoot(string) error {
	return unsupported("event boot identifier")
}

func (implementation) FlushNativeObservers() error {
	return unsupported("native observer flush")
}

func (implementation) ObserveActivity() error {
	return unsupported("activity observers")
}

func (implementation) ReplaceStandardError(*os.File) error {
	return unsupported("standard error replacement")
}

func (implementation) DockItems() (string, error) {
	return "", unsupported("Dock menu")
}

func (implementation) MenuItems() (string, error) {
	return "", unsupported("application menu")
}

func (implementation) PreferredLanguage() (string, error) {
	return "", unsupported("preferred language")
}

func (implementation) OSVersion() (string, error) {
	return "", unsupported("operating system version")
}

func (implementation) ApplicationActive() (bool, error) {
	return false, unsupported("application activation state")
}

func (implementation) MenuSelect(platform.Window, string, string) error {
	return unsupported("application menu")
}

func (implementation) MainWindow() (platform.Window, error) {
	return 0, unsupported("main window")
}

func (implementation) DockSelect(string) error {
	return unsupported("Dock menu")
}

func (implementation) CreateWebview(platform.Window, platform.WebviewOptions) (unsafe.Pointer, error) {
	return nil, unsupported("native webview")
}

func (implementation) NavigateWebview(unsafe.Pointer, string) bool {
	unreachable("native webview navigation")
	return false
}

func (implementation) SetWebviewBounds(unsafe.Pointer, float64, float64, float64, float64) {
	unreachable("native webview bounds")
}

func (implementation) SetWebviewHidden(unsafe.Pointer, bool) {
	unreachable("native webview visibility")
}

func (implementation) SetWebviewBackground(unsafe.Pointer, bool) {
	unreachable("native webview background")
}

func (implementation) EvaluateScript(unsafe.Pointer, string) {
	unreachable("native webview script evaluation")
}

func (implementation) CreateDocument(unsafe.Pointer, platform.DocumentOptions, func(string)) (unsafe.Pointer, error) {
	return nil, unsupported("document view")
}

func (implementation) SetViewMessage(unsafe.Pointer, func(string)) error {
	return unsupported("view channel")
}

func (implementation) SetViewEnded(unsafe.Pointer, func()) error {
	return unsupported("view channel")
}

func (implementation) SetViewResponsiveness(unsafe.Pointer, func(bool)) error {
	return unsupported("view channel")
}

func (implementation) TakeDocumentBinary(unsafe.Pointer, string) ([]byte, error) {
	return nil, unsupported("document region")
}

func (implementation) PutDocumentBinary(unsafe.Pointer, []byte, string) (string, error) {
	return "", unsupported("document region")
}

func (implementation) AddDocumentScript(unsafe.Pointer, string) error {
	return unsupported("view channel")
}

func (implementation) SetDocumentEvent(unsafe.Pointer, func(string)) error {
	return unsupported("document events")
}

func (implementation) SetCoreRoot(platform.CoreRootResolver) error {
	return unsupported("core root")
}

// SetViewImportMap is not implemented on Windows.
func (implementation) SetViewImportMap(string) error {
	return unsupported("view import map")
}

func (implementation) SetDocumentMessage(unsafe.Pointer, func(string)) error {
	return unsupported("document messages")
}

func (implementation) SetDocumentStream(unsafe.Pointer, func(string)) error {
	return unsupported("document streams")
}

func (implementation) SetDocumentStreamOn(unsafe.Pointer, string, bool) bool {
	unreachable("document streams")
	return false
}

func (implementation) AckDocumentStream(unsafe.Pointer, uint64) bool {
	unreachable("document streams")
	return false
}

func (implementation) PostDocument(unsafe.Pointer, string) bool {
	unreachable("document messages")
	return false
}

func (implementation) LoadDocument(unsafe.Pointer, string) bool {
	unreachable("document navigation")
	return false
}

func (implementation) ZoomDocument(unsafe.Pointer, float64) bool {
	unreachable("document zoom")
	return false
}

func (implementation) GoDocument(unsafe.Pointer, int, int) bool {
	unreachable("document history")
	return false
}

func (implementation) QueryDocument(unsafe.Pointer, func(string)) {
	unreachable("document query")
}

func (implementation) BoxDocument(unsafe.Pointer, string, string, func(string)) {
	unreachable("document boxes")
}

func (implementation) CaptureDocument(unsafe.Pointer, string, string, func(string)) error {
	return unsupported("document capture")
}

func (implementation) DocumentInteractionState(unsafe.Pointer) (string, bool) {
	unreachable("document interaction state")
	return "", false
}

func (implementation) RestoreDocument(unsafe.Pointer, string) error {
	return unsupported("document restore")
}

func (implementation) PlaceDocument(unsafe.Pointer, float64, float64, float64, float64, bool) {
	unreachable("document placement")
}

func (implementation) SetDocumentBackground(unsafe.Pointer, bool) {
	unreachable("document background")
}

func (implementation) ApplicationAppearanceDark() (bool, error) {
	return false, unsupported("application appearance")
}

func (implementation) WatchAppearance(func(bool)) error {
	return unsupported("application appearance")
}

func (implementation) SetDocumentAppearance(unsafe.Pointer, bool) {
	unreachable("document appearance")
}

func (implementation) SetDocumentViewportMarker(unsafe.Pointer, bool) ([3]uint8, float64, error) {
	return [3]uint8{}, 0, unsupported("native document viewport marker")
}

func (implementation) DrawDocumentsCovered(unsafe.Pointer, bool) error {
	return unsupported("covered drawing of document regions")
}

func (implementation) CloseDocument(unsafe.Pointer) {
	unreachable("document removal")
}

func (implementation) CloseWebview(unsafe.Pointer) {
	unreachable("native webview close")
}

func (implementation) NativeView(platform.Window) unsafe.Pointer {
	unreachable("native view")
	return nil
}

func (implementation) RetainView(unsafe.Pointer) {
	unreachable("view retention")
}

func (implementation) ReleaseView(unsafe.Pointer) {
	unreachable("view retention")
}

func (implementation) CreateSurface(platform.Window) (unsafe.Pointer, error) {
	return nil, unsupported("surface host")
}

func (implementation) CloseSurface(unsafe.Pointer) {
	unreachable("surface host removal")
}

func (implementation) MarkDialogSurface(unsafe.Pointer) error {
	return unsupported("dialog surface host")
}

func (implementation) SetSurfaceBounds(unsafe.Pointer, float64, float64, float64, float64) {
	unreachable("surface host placement")
}

func (implementation) SurfaceFrame(unsafe.Pointer) platform.Rect {
	unreachable("surface host frame")
	return platform.Rect{}
}

func (implementation) SetSurfaceClip(unsafe.Pointer, bool, float64, float64, float64, float64) {
	unreachable("surface host clip")
}

func (implementation) SetSurfaceHiddenHandle(unsafe.Pointer, bool) {
	unreachable("surface visibility")
}

func (implementation) FocusSurface(unsafe.Pointer) {
	unreachable("surface keyboard")
}

func (implementation) FocusSurfaceForRegion(unsafe.Pointer) {
	unreachable("surface keyboard")
}

func (implementation) FocusWorkbench(platform.Window) {
	unreachable("workbench keyboard")
}

func (implementation) KeysDecided(platform.Window) {
	unreachable("workbench keyboard")
}

func (implementation) KeysPageEnded(platform.Window) {
	unreachable("workbench keyboard")
}

func (implementation) ModalHold(platform.Window) {
	unreachable("modal keyboard")
}

func (implementation) ModalHoldEnd(platform.Window) {
	unreachable("modal keyboard")
}

func (implementation) SetSurfaceAlphaHandle(unsafe.Pointer, float64) {
	unreachable("surface opacity")
}

func (implementation) SetWindowOverlays(unsafe.Pointer, []platform.WindowOverlay) error {
	return unsupported("window DOM overlays")
}

func (implementation) SetSurfaceOverlays(unsafe.Pointer, []platform.DOMOverlay) {
	unreachable("surface DOM overlays")
}

func (implementation) ConfigureModal(unsafe.Pointer, string, float64) {
	unreachable("modal configuration")
}

func (implementation) FocusModal(unsafe.Pointer, bool) {
	unreachable("modal focus")
}

func (implementation) AlignRect(platform.Window, platform.Rect) (platform.Rect, float64, error) {
	return platform.Rect{}, 0, unsupported("pixel alignment")
}

func (implementation) BeginLayout(platform.Window, uint64, func(bool)) error {
	return unsupported("surface layout")
}

func (implementation) CommitLayout(platform.Window, uint64) bool {
	unreachable("surface layout commit")
	return false
}

func (implementation) CancelLayout(platform.Window) error {
	return unsupported("surface layout cancel")
}

func (implementation) CancelLayoutTicket(platform.Window, uint64) error {
	return unsupported("surface layout ticket cancel")
}

func (implementation) JoinView(platform.Window, uint64, unsafe.Pointer, func(), func(string)) (func() error, bool, error) {
	return nil, false, unsupported("view presentation wait")
}

func (implementation) AfterViewPresentation(unsafe.Pointer, func()) bool {
	return false
}

func (implementation) StartPageTitlebar(platform.Window, uint64, float64, func(error)) error {
	return unsupported("start title bar")
}

func (implementation) MainPresentation(platform.Window) (unsafe.Pointer, error) {
	return nil, unsupported("native presentation")
}

func (implementation) AfterSettled(platform.Window, unsafe.Pointer, func(float64, error)) error {
	return unsupported("native presentation")
}

func (implementation) AfterRefresh(platform.Window, func(float64, error)) error {
	return unsupported("display refresh wait")
}

func (implementation) FunctionPresentation(func(func(error)) error) (unsafe.Pointer, error) {
	return nil, unsupported("native presentation")
}

func (implementation) ObserveLayout(_, _ func(platform.Window)) error {
	return unsupported("native presentation")
}

// WatchLayoutEnds has nothing to watch: the platform has no layout transaction.
func (implementation) WatchLayoutEnds(func(platform.Window)) error {
	return nil
}

func (implementation) InjectSettledFailure(platform.Window) error {
	return unsupported("native presentation")
}

func (implementation) AfterPresentation(platform.Window, func()) error {
	return unsupported("native presentation")
}

func (implementation) AfterDrawn(platform.Window, uint64, func(error)) error {
	return unsupported("native presentation")
}

func (implementation) CreateShape(platform.Window, float64, float64, float64, float64) (unsafe.Pointer, error) {
	return nil, unsupported("native shapes")
}

func (implementation) SetShapeFrame(unsafe.Pointer, float64, float64, float64, float64) {
	unreachable("native shape frame")
}

func (implementation) SetShapeStyle(unsafe.Pointer, float64, float64, [4]float64, [4]float64) {
	unreachable("native shape style")
}

func (implementation) RaiseShape(unsafe.Pointer) {
	unreachable("native shape raise")
}

func (implementation) DestroyShape(unsafe.Pointer) {
	unreachable("native shape destroy")
}

func (implementation) Listen(string, string) (net.Listener, platform.Endpoint, error) {
	return nil, platform.Endpoint{}, unsupported("local endpoint")
}

func (implementation) WaitServiceProcessEnd(int, <-chan struct{}) (bool, error) {
	return false, unsupported("service process wait")
}

func (implementation) NewSession(*exec.Cmd) error {
	return unsupported("new process session")
}

func (implementation) NewProcessGroup(*exec.Cmd) error {
	return unsupported("new process group")
}

func (implementation) PeerProcess(net.Conn) (int, error) {
	return 0, unsupported("peer process")
}

func (implementation) ProcessEntry(int) (platform.ProcessEntry, bool, error) {
	return platform.ProcessEntry{}, false, unsupported("process entry")
}

func (implementation) EndProcessGroup(int) error {
	return unsupported("process group end")
}

func (implementation) TerminateProcessGroup(int) error {
	return unsupported("process group termination")
}

func (implementation) ExitedByTermination(*os.ProcessState) bool {
	return false
}

func (implementation) WaitProcessExit(int) error {
	return unsupported("process exit wait")
}

func (implementation) ReadAvailable(*os.File, []byte) (int, error) {
	return 0, unsupported("available pipe read")
}

func (implementation) ExitStatus(*os.ProcessState) (string, error) {
	return "", unsupported("process exit status")
}

func (implementation) SecureServiceDirectory(string) error {
	return unsupported("persistent sidecar service directory")
}

func (implementation) CreatePrivateDirectories(string) error {
	return unsupported("private directory creation")
}

func (implementation) AppendPrivateFile(string) (*os.File, error) {
	return nil, unsupported("private file creation")
}

func (implementation) CreatePrivateFile(string) (*os.File, error) {
	return nil, unsupported("new private file creation")
}

func (implementation) OpenPrivateFile(string) (*os.File, error) {
	return nil, unsupported("existing private file opening")
}

func (implementation) TryLockFile(*os.File) (bool, error) {
	return false, unsupported("file locking")
}

func (implementation) IsNamedFile(*os.File, string) (bool, error) {
	return false, unsupported("file identity")
}

func (implementation) WritePrivateFile(string, []byte) error {
	return unsupported("private file writing")
}

func (implementation) PrivateDirectory(string) error {
	return unsupported("private directory")
}

func (implementation) InstallDock(string, func()) error {
	return unsupported("Dock menu")
}

func (implementation) CreateImage(unsafe.Pointer, string, func(string), func(uint64, uint64, int)) (unsafe.Pointer, error) {
	return nil, unsupported("image view")
}

func (implementation) PlaceImage(unsafe.Pointer, float64, float64, float64, float64, bool) {
	unreachable("image placement")
}

func (implementation) SurfacePlacedImage(unsafe.Pointer) bool {
	unreachable("image surface placement")
	return false
}

func (implementation) RasterImage(unsafe.Pointer) (int, int, float64, bool) {
	unreachable("image raster geometry")
	return 0, 0, 0, false
}

func (implementation) PresentImage(unsafe.Pointer, uint32, [16]byte, float64, float64, float64, uint64, uint64, int) error {
	return unsupported("image presentation")
}

func (implementation) FocusImage(unsafe.Pointer) {
	unreachable("image focus")
}

func (implementation) CaretImage(unsafe.Pointer, float64, float64, float64, float64) {
	unreachable("image caret")
}

func (implementation) TextImage(unsafe.Pointer, string) {
	unreachable("image text")
}

func (implementation) SetImageBackground(unsafe.Pointer, bool) {
}

func (implementation) FactsImage(unsafe.Pointer) (string, error) {
	return "", unsupported("image facts")
}

func (implementation) CloseImage(unsafe.Pointer) {
	unreachable("image removal")
}

func (implementation) WantImageFrame(unsafe.Pointer) error {
	return unsupported("image frame request")
}

// ImageTokenKind is empty: Windows has no image regions, so a frame names a region that does not exist and is answered
// notAttached (docs/spec/sidecars.md#image-envelope).
func (implementation) ImageTokenKind() string { return "" }

// ReceiveService reads the bytes of the connection alone, because Windows presents no image that a line could carry.
func (implementation) ReceiveService(conn net.Conn, buffer []byte) (int, *os.File, error) {
	read, err := conn.Read(buffer)
	return read, nil, err
}
