package adapter

import (
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"net/url"
	"os"
	"sort"
	"strings"
	"sync"
	"sync/atomic"
	"unsafe"

	"github.com/egoist/mygo"
	"github.com/egoist/mygo/ui"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
	adapterplatform "github.com/soksak-app/core/packages/host/mygo/src/platform"
)

// Frontend is a mygo window as the Frontend port of the language host library, with the workbench that it draws.
type Frontend struct {
	name      string
	framework *Framework
	window    *mygo.Window
	// content is what the window shows, which holds its element tree.
	content *ui.Content
	// view is the view of the current workbench of the window.
	view atomic.Pointer[func(c *ui.Context)]
	// scale holds the backing scale of the window (Scale).
	scale scaleCache
	// occluded is whether other windows cover the whole window, as mygo last reported it (Visible). mygo reports the occlusion only on
	// macOS.
	occluded atomic.Bool

	// frames counts the frames of the workbench of the window (U7).
	frames *host.WindowFrames

	mu sync.Mutex
	// ready is true once the window drew its first frame, shown once the host asked to show it, and revealed once the window went on
	// the screen with the first screen of its workbench.
	ready, shown, revealed bool
	// revealing belongs to the main thread: the next frame of the window draws the first screen of its workbench, and the window goes
	// on the screen once that frame returns.
	revealing bool
	// onScreen belongs to the main thread: what waits for the window to go on the screen with the first screen of its workbench
	// (OnScreen).
	onScreen []func()
	// held, released and closed belong to the main thread: whether the adapter holds the frames of the window, what waits for its
	// release, and whether the window closed, which no release follows.
	held     bool
	released []func()
	closed   bool
	// starting belongs to the main thread: the window holds its frames from the start of its workbench until that workbench shows its
	// first screen.
	starting bool
	// holder and holds belong to the main thread: the place that took the last hold of the adapter, and how many holds it took.
	holder string
	holds  uint64
	// building, opening, framed and transacted belong to the main thread: the view of the window runs, the frame being built opened the
	// layout transaction and its report has not come, the frame that opened the open layout transaction presented in it, and a frame
	// that a preparation asked for presented in the open layout transaction.
	building, opening, framed, transacted bool
	// placed belongs to the main thread: the surface host of each native view element and the box that the element last gave it.
	placed map[uintptr]placedSurface
	// address belongs to the main thread: the address of the window, which names the project that it shows.
	address string
	// topLayer belongs to the main thread: the top layer of the window, the covers of the native view elements of the last frame
	// that gave one, nil before a frame gave a cover (docs/spec/native-surfaces.md#top-layer).
	topLayer *host.WindowTopLayer
}

// noteTopLayer keeps the covers of the placements of a frame as the items of the top layer of the window, in the order of the
// elements and of their covers. The top layer exists from the first frame that gives a cover. Call it on the main thread.
func (f *Frontend) noteTopLayer(views []mygo.NativePlacement, blended bool) {
	items := []host.TopLayerItem{}
	for i, view := range views {
		for j, cover := range view.Covers {
			items = append(items, host.TopLayerItem{
				ID:   fmt.Sprintf("cover %d.%d", i, j),
				Rect: host.Rect{X: cover.X, Y: cover.Y, W: cover.W, H: cover.H},
			})
		}
	}
	if f.topLayer == nil && len(items) == 0 {
		return
	}
	f.topLayer = &host.WindowTopLayer{Items: items, Blended: blended}
}

// drawnInMemory tells whether the framework draws the frames of the window in memory; a frontend without content draws none.
func (f *Frontend) drawnInMemory() bool { return f.content != nil && f.content.DrawnInMemory() }

// topLayerBlended tells whether the surface blends what it paints after a hole over the native view. A surface that shapes the
// window drawn in memory, which the layer of the system registers (Linux), shows its covers opaque when the frames are drawn in
// memory; the frames of the GPU renderer, also in software, go through its surface and blend (docs/spec/native-surfaces.md#top-layer).
func topLayerBlended(shapesInMemory, inMemory bool) bool {
	return !(shapesInMemory && inMemory)
}

// TopLayer is the top layer of the window that the status states. Call it on the main thread.
func (f *Frontend) TopLayer() *host.WindowTopLayer { return f.topLayer }

// Frames counts the frames of the workbench of the window.
func (f *Frontend) Frames() *host.WindowFrames { return f.frames }

// Window is the mygo window.
func (f *Frontend) Window() *mygo.Window { return f.window }

// ElementTree reads the element tree of the last frame of the window. Call it on the main thread.
func (f *Frontend) ElementTree() ([]ui.ElementNode, error) { return f.content.ElementTree() }

// ActElement performs an action on an element of the last frame of the window. Call it on the main thread.
func (f *Frontend) ActElement(id uint64, action ui.Actions, text string) error {
	return f.content.ActElement(id, action, text)
}

// placeNativeView puts the native view of the window under its content. Every surface of the window lies in that view, so a window
// without it can show no surface, and each surface reports that failure. Call it on the main thread.
func (f *Frontend) placeNativeView() {
	system, err := platform.Current()
	if err == nil {
		native := system.NativeView(f.NativeWindow())
		err = f.window.NewNativeView(uintptr(native), func(views []mygo.NativePlacement) { f.placeSurfaces(system, f.elementSurface, views) })
	}
	if err != nil {
		host.LogError("window native view", err)
	}
}

// placeSurfaces sets the frame of each surface host that the frame shows, in the Core Animation transaction of the frame. The frame
// is in the content coordinates of the window as on the other hosts, and packages/native converts it into the container of the surface
// hosts, so the elements alone place the hosts (docs/spec/hosts.md#native-views). A surface that the frame no longer shows hides here,
// before the framework takes the keyboard from the views that left: packages/native notes what held the keyboard when a surface hides,
// and gives it back when the surface shows. surface gives the surface host of the element that a view names.
func (f *Frontend) placeSurfaces(system platform.Platform, surface func(view uintptr) (unsafe.Pointer, bool), views []mygo.NativePlacement) {
	f.frames.SetNativeViews(int64(len(views)))
	f.noteTopLayer(views, topLayerBlended(adapterplatform.ShapesWindowInMemory(), f.drawnInMemory()))
	placed := make(map[uintptr]placedSurface, len(views))
	for _, view := range views {
		last, shown := f.placed[view.View]
		handle := last.surface
		if !shown {
			// The framework names the view by the integer that the workbench gave it, so the surface host is the one of the element.
			// An element that left the window before its first placement shows nothing.
			var ok bool
			if handle, ok = surface(view.View); !ok {
				continue
			}
		}
		// The host shows only the clip of its element: the part of the box inside the scroll and the bounds of what holds the element.
		clip := view.Clip
		clipped := clip != view.Box
		placed[view.View] = placedSurface{surface: handle, box: view.Box, clip: clip, clipped: clipped}
		if !shown || last.box != view.Box {
			system.SetSurfaceBounds(handle, view.Box.X, view.Box.Y, view.Box.W, view.Box.H)
		}
		if !shown || last.clipped != clipped || (clipped && (last.clip != clip || last.box != view.Box)) {
			if clipped {
				system.SetSurfaceClip(handle, true, clip.X-view.Box.X, clip.Y-view.Box.Y, clip.W, clip.H)
			} else {
				system.SetSurfaceClip(handle, false, 0, 0, 0, 0)
			}
		}
		if !shown {
			system.SetSurfaceHiddenHandle(handle, false)
		}
	}
	for view, last := range f.placed {
		if _, shown := placed[view]; !shown {
			system.SetSurfaceHiddenHandle(last.surface, true)
		}
	}
	f.placed = placed
}

// placedSurface is a surface host that a native view element placed and the box and the clip that the element last gave it.
type placedSurface struct {
	surface unsafe.Pointer
	box     mygo.RectF
	// clip is the part of the box that the element shows, and clipped tells that it is smaller than the box.
	clip    mygo.RectF
	clipped bool
}

// OpenLayout opens the surface layout transaction of the window for the frame being built, before the frame sets the frames of the
// surface hosts, and returns its ticket; it returns 0 while a layout transaction holds the frames, whose frame of the transaction
// draws inside it (docs/spec/hosts.md#native-views). Call it on the main thread.
func (f *Frontend) OpenLayout() (uint64, error) {
	if f.framework.transaction {
		return 0, nil
	}
	h := f.framework.host.Load()
	if h == nil {
		return 0, errors.New("the window has no host")
	}
	return host.OpenLayout(h, f)
}

// elementSurface returns the surface host of the element of the window whose surface host is view.
func (f *Frontend) elementSurface(view uintptr) (unsafe.Pointer, bool) {
	h := f.framework.host.Load()
	if h == nil {
		return nil, false
	}
	return host.ElementSurface(h, f, view)
}

// started builds the workbench of the window and connects the window to it. Call it on the main thread.
func (f *Frontend) started() {
	view := f.framework.workbench.Build(f)
	f.view.Store(&view)
	// The window was created hidden, and its workbench starts after its first frame, because a command reads the elements of the last
	// frame. The window goes on the screen with the first screen of its workbench (FirstScreen), as the other hosts reveal a window
	// once the first load of its main page ended (docs/spec/native-host.md#page-start).
	f.window.OnReadyToShow(func() {
		f.mu.Lock()
		first := !f.ready
		f.ready = true
		shown := f.shown
		f.mu.Unlock()
		if shown && first {
			routine.Go("workbench-start", f.startHeld)
		}
	})
	// mygo reports the occlusion of the window on macOS, where WebKit hides the document of a covered window, so a covered window does
	// not show (docs/spec/exposure.md#workbench-statuses).
	f.window.OnOcclusionChange(f.occlusionChanged)
	// A listener makes the window take the files that no element of the workbench takes (docs/spec/native-surfaces.md).
	f.window.OnFileDrop(func(event *mygo.FileDropEvent) {
		text, err := FileDropText(event)
		if err != nil {
			host.LogError("file drop", err)
			return
		}
		f.Emit("files-dropped", text)
	})
	f.window.OnClosed(func() {
		f.windowClosed()
		f.framework.workbench.Close(f)
		f.framework.closed(f)
	})
}

func (f *Frontend) ID() uint              { return uint(f.window.ID()) }
func (f *Frontend) Name() string          { return f.name }
func (f *Frontend) SetTitle(title string) { f.window.SetTitle(title) }
func (f *Frontend) Focus()                { f.window.Focus() }
func (f *Frontend) IsFocused() bool       { return f.window.IsFocused() }
func (f *Frontend) Close()                { f.window.Close() }
func (f *Frontend) Maximize()             { f.window.Maximize() }
func (f *Frontend) Unmaximize()           { f.window.Unmaximize() }
func (f *Frontend) IsMaximized() bool     { return f.window.IsMaximized() }
func (f *Frontend) IsFullscreen() bool    { return f.window.IsFullScreen() }
func (f *Frontend) IsMinimized() bool     { return f.window.IsMinimized() }

// FileDropText is the text of the event files-dropped: the JSON of {urls, x, y} that the file drop view writes on the hosts with a
// main page (docs/spec/native-surfaces.md), the workbench parses it. The URL of a folder ends with a slash, as that view writes it, and
// a path that no longer resolves refuses the drop as that view refuses it.
func FileDropText(event *mygo.FileDropEvent) (string, error) {
	urls := make([]string, 0, len(event.Paths))
	for _, path := range event.Paths {
		info, err := os.Stat(path)
		if err != nil {
			return "", fmt.Errorf("the drop was refused: %w", err)
		}
		if info.IsDir() {
			path = strings.TrimSuffix(path, "/") + "/"
		}
		address := url.URL{Scheme: "file", Path: path}
		urls = append(urls, address.String())
	}
	text, err := json.Marshal(struct {
		URLs []string `json:"urls"`
		X    int      `json:"x"`
		Y    int      `json:"y"`
	}{urls, event.X, event.Y})
	if err != nil {
		return "", fmt.Errorf("the drop was refused: %w", err)
	}
	return string(text), nil
}

// Pixels is the nearest integer of a logical length of the port, which the framework holds as an integer.
func Pixels(length float64) int { return int(math.Round(length)) }

// SetSize sets the size in logical pixels.
func (f *Frontend) SetSize(width, height float64) { f.window.SetSize(Pixels(width), Pixels(height)) }

// SetPosition sets the position in logical pixels.
func (f *Frontend) SetPosition(x, y float64) { f.window.SetPosition(Pixels(x), Pixels(y)) }

// Size is the size in logical pixels.
func (f *Frontend) Size() (width, height float64) {
	w, h := f.window.Size()
	return float64(w), float64(h)
}

// ContentSize is the content size in logical pixels.
func (f *Frontend) ContentSize() (width, height float64) {
	w, h := f.window.ContentSize()
	return float64(w), float64(h)
}

// Visible tells whether the window shows, which it does not while it is minimized or not shown, or on macOS while other windows
// cover it (docs/spec/exposure.md#workbench-statuses).
func (f *Frontend) Visible() bool { return f.visibleWith(f.window.IsVisible(), f.window.IsMinimized()) }

// visibleWith tells whether a window that is shown and minimized as stated shows: it does not while other windows cover it.
func (f *Frontend) visibleWith(shown, minimized bool) bool {
	return shown && !minimized && !f.occluded.Load()
}

// occlusionChanged takes the occlusion of the window that mygo reports.
func (f *Frontend) occlusionChanged(occluded bool) { f.occluded.Store(occluded) }

// Scale is the backing scale of the window. A window that closed gives the error of a closed window. The view of the workbench reads
// it in each frame on the main-thread worker, whose wait for the window server holds every callback of the main thread, so the
// scale is read from the native facts once and again only after mygo reports a change of the scale (scaleCache).
func (f *Frontend) Scale() (float64, error) {
	return f.scale.read(func() error {
		return host.UseNativeWindow(func(use func()) { use() }, f.name, f.NativeWindow, func(platform.Window) error { return nil })
	}, func() (float64, error) {
		system, err := platform.Current()
		if err != nil {
			return 0, err
		}
		return WindowScale(mygo.RunOnMain, f.name, f.NativeWindow, system.WindowFactsBegin, system.WindowFactsFinish)
	})
}

// scaleCache holds the backing scale of a window that its native facts gave, until a change of the scale makes it stale.
type scaleCache struct {
	mu    sync.Mutex
	scale float64
	known bool
	// changes counts the changes of the scale, so a read that a change overtook holds no scale.
	changes uint64
}

// read gives the held scale after open confirms that the window is open, or reads it with facts when no scale is held.
func (c *scaleCache) read(open func() error, facts func() (float64, error)) (float64, error) {
	c.mu.Lock()
	scale, known, changes := c.scale, c.known, c.changes
	c.mu.Unlock()
	if known {
		if err := open(); err != nil {
			return 0, err
		}
		return scale, nil
	}
	scale, err := facts()
	if err != nil {
		return 0, err
	}
	c.mu.Lock()
	if c.changes == changes {
		c.scale, c.known = scale, true
	}
	c.mu.Unlock()
	return scale, nil
}

// changed makes the held scale stale, so the next read reads the native facts.
func (c *scaleCache) changed() {
	c.mu.Lock()
	c.known = false
	c.changes++
	c.mu.Unlock()
}

// WindowScale reads the backing scale of the window of name from its native facts: begin in one step of the main thread and finish
// after the step, so the main thread does not wait for the window server. A step that finds no native window calls no native code,
// because native code records a read without a window as an error.
func WindowScale(invoke func(func()), name string, native func() platform.Window, begin func(platform.Window) (platform.WindowFactsRead, error),
	finish func(platform.WindowFactsRead) (string, error)) (float64, error) {
	var begun platform.WindowFactsRead
	err := host.UseNativeWindow(invoke, name, native, func(window platform.Window) error {
		var err error
		begun, err = begin(window)
		return err
	})
	if err != nil {
		return 0, err
	}
	text, err := finish(begun)
	if err != nil {
		return 0, err
	}
	var facts struct {
		Scale float64 `json:"scale"`
	}
	if err := json.Unmarshal([]byte(text), &facts); err != nil {
		return 0, fmt.Errorf("window facts: %w", err)
	}
	return facts.Scale, nil
}

// Position is the position in logical pixels.
func (f *Frontend) Position() (x, y float64) {
	left, top := f.window.Position()
	return float64(left), float64(top)
}

// NativeWindow is the NSWindow, or the zero Window once the window closed.
func (f *Frontend) NativeWindow() platform.Window { return platform.Window(f.window.NativeHandle()) }

// Emit delivers an event to the workbench of the window. The reload request of a main page starts the workbench again, because a
// workbench without a page has nothing to read again.
func (f *Frontend) Emit(name string, data ...any) {
	if name == "page-reload" {
		routine.Go("workbench-reload", f.StartWorkbench)
		return
	}
	f.framework.workbench.Emit(f, name, data...)
}

// Invalidate asks for a frame of the workbench of the window.
func (f *Frontend) Invalidate() { f.window.Invalidate() }

// SetBackdrop sets the color of the window behind its content. Every surface lies under the content, in a hole of it, so a page without
// a background of its own shows this color.
func (f *Frontend) SetBackdrop(color string) error {
	return f.window.SetBackgroundColor(color)
}

// SetBackground sets the window background to a #rrggbb colour and refuses any other value before the window changes.
func (f *Frontend) SetBackground(color string) error {
	if err := host.CheckHexColour(color); err != nil {
		return err
	}
	return f.window.SetBackgroundColor(color)
}

// Show puts the window on the screen once its workbench showed its first screen (FirstScreen). The host shows a window after it holds
// the window, so the workbench starts its host calls here.
func (f *Frontend) Show() {
	f.mu.Lock()
	first := !f.shown
	f.shown = true
	ready, revealed := f.ready, f.revealed
	f.mu.Unlock()
	if revealed {
		f.window.Show()
	}
	// A window answers commands once its workbench started, and they read the elements of its last frame, so a window that drew
	// no frame starts its workbench with its first frame.
	if ready && first {
		routine.Go("workbench-start", f.startHeld)
	}
}

// drawn follows a frame that the view of the window built: the frame of the first screen puts the window on the screen once it
// returned, as a window that is ready to show does. Call it on the main thread.
func (f *Frontend) drawn() {
	if !f.revealing {
		return
	}
	f.revealing = false
	mygo.App.WhenReady(func() {
		f.mu.Lock()
		f.revealed = true
		f.mu.Unlock()
		f.window.Show()
		waiting := f.onScreen
		f.onScreen = nil
		for _, run := range waiting {
			run()
		}
	})
}

// OnScreen runs run once the window went on the screen with the first screen of its workbench, or at once when it did, so the
// workbench reports a ready window only when the screen shows it (docs/spec/native-host.md#page-start). A window that closes before it
// goes on the screen runs none. Call it on the main thread; run runs there.
func (f *Frontend) OnScreen(run func()) {
	f.mu.Lock()
	revealed := f.revealed
	f.mu.Unlock()
	if revealed {
		run()
		return
	}
	if !f.closed {
		f.onScreen = append(f.onScreen, run)
	}
}

// WindowEventSource adds listener to the mygo event of a window event of the port and reports whether the framework has that
// event. The workbench of a mygo window is no process and no navigation, so the two workbench events have no source.
func WindowEventSource(window *mygo.Window, event host.WindowEvent, listener func()) bool {
	sources := map[host.WindowEvent]func(func()) func(){
		host.WindowResize:    window.OnResize,
		host.WindowMove:      window.OnMove,
		host.WindowFocus:     window.OnFocus,
		host.WindowFocusLost: window.OnBlur,
		// The port names a change of the occlusion of the window (windows.go), which also comes when the window opens and closes.
		host.WindowShow: func(listener func()) func() {
			return window.OnOcclusionChange(func(occluded bool) {
				if !occluded {
					listener()
				}
			})
		},
		host.WindowHide: func(listener func()) func() {
			return window.OnOcclusionChange(func(occluded bool) {
				if occluded {
					listener()
				}
			})
		},
		host.WindowScaleChanged: func(listener func()) func() {
			return window.OnScaleChange(func(float64) { listener() })
		},
	}
	source, ok := sources[event]
	if ok {
		source(listener)
	}
	return ok
}

// OnWindowEvent runs listener for each occurrence of event. mygo fires the event on the main thread, and a listener of the host
// waits for steps of the main thread and for its locks, so it runs on a goroutine of its own.
func (f *Frontend) OnWindowEvent(event host.WindowEvent, listener func()) {
	WindowEventSource(f.window, event, func() { routine.Go("window-event", listener) })
}

// OnClosing runs hook when the window is asked to close. A hook that returns true cancels the close.
func (f *Frontend) OnClosing(hook func() (keep bool)) {
	f.window.OnClose(func(event *mygo.CloseEvent) {
		if hook() {
			event.PreventDefault()
		}
	})
}

// presented asks for a frame of the window and calls done when it presented. A frame that found no drawable is asked for again. A
// frame that the window holds fails, or, when waits is true, is asked for again after the release of the window.
func (f *Frontend) presented(waits bool, done func(err error)) error {
	return f.awaitNotice(f.window.AfterPresent, waits, done)
}

// awaitNotice is presented with the presentation notice of the window given as notice.
func (f *Frontend) awaitNotice(notice func(func(mygo.Presentation, error)) error, waits bool, done func(err error)) error {
	var whenHeld func(again func())
	if waits {
		whenHeld = f.WhenReleased
	}
	asked := f.holdNow()
	held := func() string {
		report := heldReport(asked, f.holdNow())
		host.LogWarn("presentation held "+f.name, fmt.Sprintf("the frame of window %s did not present: held; %s", f.name, report))
		return report
	}
	return awaitPresentation(f.name, notice, whenHeld, held, done)
}

// AwaitPresentation asks notice for the notice of a frame of the named window and calls done once a frame presented. A frame that
// found no drawable asks again, and a held frame asks again through whenHeld; with no whenHeld, a held frame is the error of done, as
// is every frame that will not present.
func AwaitPresentation(name string, notice func(func(mygo.Presentation, error)) error, whenHeld func(again func()), done func(err error)) error {
	return awaitPresentation(name, notice, whenHeld, nil, done)
}

// awaitPresentation is AwaitPresentation whose failure for a held frame ends with what held, unless held is nil.
func awaitPresentation(name string, notice func(func(mygo.Presentation, error)) error, whenHeld func(again func()), held func() string, done func(err error)) error {
	return notice(func(presentation mygo.Presentation, failure error) {
		again := func() {
			if err := awaitPresentation(name, notice, whenHeld, held, done); err != nil {
				done(err)
			}
		}
		switch {
		case presentation == mygo.Presented, presentation == mygo.PresentNoDamage:
			done(nil)
		case presentation == mygo.PresentNoDrawable:
			again()
		case presentation == mygo.PresentHeld && whenHeld != nil:
			whenHeld(again)
		case presentation == mygo.PresentFailed:
			done(failure)
		case presentation == mygo.PresentHeld && held != nil:
			done(fmt.Errorf("the frame of window %s did not present: %s; %s", name, presentation, held()))
		default:
			done(fmt.Errorf("the frame of window %s did not present: %s", name, presentation))
		}
	})
}

// AfterPresentation is the presentation notice of the workbench: done runs after the frame of this step presented. In a layout
// transaction the preparation held the frames of the window from its start, so the frame that this call asks for is the one frame of
// the window in the transaction: the call releases the window and holds it again from inside that notice, so that no later frame
// presents before the transaction ends. A preparation that took over a transaction whose frame already presented in it, the frame that
// opened it or the frame that an earlier preparation asked for, has that frame for its frame: the window has held its frames since
// that frame, so the frame drew the lines that the preparation placed, and done runs at once without asking for another, which could
// only present after the commit that waits for this notice; the preparation places the surfaces that it creates itself. A diagnostics recording holds the time of this call as the request of the frame of the transaction and the time
// of the notice as its presentation. A call outside a transaction waits for the release of a hold that a transaction of another
// window takes before the frame presents.
func (f *Frontend) AfterPresentation(done func(err error)) error {
	recorded := func() {}
	if f.framework.transaction {
		system, err := platform.Current()
		if err != nil {
			return err
		}
		if capturer, ok := system.(platform.Capturer); ok {
			recorded = capturer.LayoutTraceRequested()
		}
		if f.framed || f.transacted {
			recorded()
			done(nil)
			return nil
		}
		f.release()
	}
	// Outside a transaction nothing holds the window at the request, so a hold that comes before the frame presents is the
	// transaction of another window that started meanwhile: the frame presents after its commit, so the notice waits for the
	// release. Inside a transaction the frame asked for is the frame of the transaction, and a hold fails it.
	waits := !f.framework.transaction
	return f.presented(waits, func(err error) {
		if err == nil && f.framework.transaction {
			recorded()
			f.transacted = true
			f.hold("AfterPresentation")
		}
		done(err)
	})
}

// AfterInput is the input notice of the workbench: the workbench reads a pointer input in the next frame that it builds, so done
// runs after a frame of the window built after the call presented; a frame that the window holds, as a layout transaction holds it,
// is asked for again after the release (docs/spec/exposure.md#methods).
// AfterDrawn is the drawing notice of the workbench. The workbench draws the preparation of the open transaction in the one frame
// of the window in that transaction, so the presentation notice of that frame is the presentation of the drawing of ticket.
func (f *Frontend) AfterDrawn(ticket uint64, done func(err error)) error {
	return f.AfterPresentation(done)
}

func (f *Frontend) AfterInput(done func(err error)) error {
	return f.presented(true, done)
}

// opensLayout reports whether the layout transaction that owner starts opens in the frame being built of the window: the view of the
// window runs, which opens the layout of its frame (OpenLayout), and nothing holds the frames of the window.
func (f *Frontend) opensLayout(owner platform.Window) bool {
	return f.building && !f.held && f.NativeWindow() == owner
}

// openedInFrame has the frame being built, which opened the layout transaction, be the frame of the transaction: the frame presents in
// it, and the report of the frame holds the frames of the window (frameEnded). The frame asks for no notice, which would ask for
// another frame: the window would draw it after the commit with nothing changed, and the report of the opening frame would tell that
// the window asks for a frame, so the window would not be settled.
func (f *Frontend) openedInFrame() {
	f.opening = true
}

// frameEnded reads the report of each frame of the window (FrameRecorder), on the main thread that drew it. The report of the frame
// that opened the layout transaction tells whether it presented in the transaction: then it is the frame of the transaction, the
// window holds its frames until the transaction ends, and the preparation that takes the transaction over hears that frame
// (AfterPresentation). A frame that waits for a drawable or found none leaves the preparation to ask for its own, and a frame built
// for a capture leaves the transaction to the next frame of the surface. A report after the end of the transaction changes nothing.
func (f *Frontend) frameEnded(outcome ui.FrameOutcome) {
	if !f.opening || outcome == ui.FrameHeld {
		return
	}
	f.opening = false
	f.framed = outcome == ui.FrameTransaction || outcome == ui.FrameImmediate || outcome == ui.FrameUndamaged
	f.hold("frameEnded")
}

// SettledPresentation is the settled presentation of the workbench: the block that asks for a frame of the window. A window that the
// transaction of another window holds presents the frame that it draws once that transaction ended.
func (f *Frontend) SettledPresentation() (unsafe.Pointer, error) {
	system, err := platform.Current()
	if err != nil {
		return nil, err
	}
	return system.FunctionPresentation(func(presented func(err error)) error {
		return f.presented(true, presented)
	})
}

// hold keeps the window from drawing until release. Call it on the main thread.
func (f *Frontend) hold(site string) {
	if !f.held {
		f.took(site)
		f.window.HoldFrames()
	}
}

// took notes that the adapter took the hold of the window at site. Call it on the main thread.
func (f *Frontend) took(site string) {
	f.held = true
	f.holder = site
	f.holds++
}

// holdState is the hold of the frames of a window at one moment: the hold of the adapter, the start of the workbench, the names of
// the windows whose layout transaction is open, and the place and count of the holds that the adapter took.
type holdState struct {
	held, starting bool
	owners         []string
	holder         string
	holds          uint64
}

// holdNow reads the hold of the window. Call it on the main thread.
func (f *Frontend) holdNow() holdState {
	state := holdState{held: f.held, starting: f.starting, holder: f.holder, holds: f.holds}
	if f.framework != nil && f.framework.transaction {
		for _, name := range f.framework.open {
			state.owners = append(state.owners, name)
		}
		sort.Strings(state.owners)
	}
	return state
}

// heldReport names the hold of a presentation that the window held, from its state at the request and at the answer.
func heldReport(asked, answered holdState) string {
	describe := func(state holdState) string {
		transaction := "no layout transaction"
		if len(state.owners) > 0 {
			transaction = "the layout transactions of " + strings.Join(state.owners, ", ")
		}
		return fmt.Sprintf("held %t, starting %t, %s", state.held, state.starting, transaction)
	}
	holder := answered.holder
	if holder == "" {
		holder = "none"
	}
	var when string
	switch {
	case !answered.held:
		when = "no hold of the adapter"
	case answered.holds != asked.holds:
		when = "taken during the wait"
	default:
		when = "taken before the request"
	}
	return fmt.Sprintf("at the request %s; at the answer %s; last hold %s, %s", describe(asked), describe(answered), holder, when)
}

// release lets the window draw and runs what waited for it. A window whose new workbench has not shown its first screen keeps its
// hold. Call it on the main thread.
func (f *Frontend) release() {
	if !f.held || f.starting {
		return
	}
	f.held = false
	f.window.ReleaseFrames()
	waiting := f.released
	f.released = nil
	for _, run := range waiting {
		run()
	}
}

// WhenReleased runs run after the release of the window, or at once when the window is not held or closed: a window that a layout
// transaction holds draws no frame, so the window server puts a window that was shown during a transaction on the screen only with
// the frame after the release. Call it on the main thread.
func (f *Frontend) WhenReleased(run func()) {
	if !f.held || f.closed {
		run()
		return
	}
	f.released = append(f.released, run)
}

// windowClosed runs what waits for the release of a window that closed: the window left the open windows, so the end of a layout
// transaction does not release it, and each wait asks again and hears that the window closed. Call it on the main thread.
func (f *Frontend) windowClosed() {
	f.closed = true
	// A window that closed never goes on the screen, so what waits for that runs never.
	f.onScreen = nil
	waiting := f.released
	f.released = nil
	for _, run := range waiting {
		run()
	}
}

// Address returns the address of the window: the URL that the host opened it with, or the last that the workbench set.
func (f *Frontend) Address() string { return f.address }

// SetAddress sets the address of the window, which the next start of the workbench reads.
func (f *Frontend) SetAddress(address string) { f.address = address }

// StartWorkbench ends the workbench of the window and builds it again. A workbench of a window that the host holds starts at once.
// A shown window keeps its last frame until the new workbench shows its first screen (FirstScreen), as WebKit keeps the previous
// page of a reload on the screen until the new page renders (docs/spec/native-host.md#page-start).
func (f *Frontend) StartWorkbench() {
	var shown bool
	mygo.RunOnMain(func() {
		f.mu.Lock()
		shown = f.shown
		f.mu.Unlock()
		if shown {
			f.hold("StartWorkbench")
			f.starting = true
		}
		f.framework.workbench.Close(f)
		view := f.framework.workbench.Build(f)
		f.view.Store(&view)
	})
	f.window.Invalidate()
	if shown {
		routine.Go("workbench-start", f.startHeld)
	}
}

// FirstScreen tells the window that its workbench shows its first screen. A window that did not go on the screen yet goes on it with
// the frame of that screen, and a restarted workbench lets its window draw again, unless a layout transaction holds the window,
// whose end releases it. Call it on the main thread.
func (f *Frontend) FirstScreen() {
	if f.starting {
		f.starting = false
		if !f.framework.transaction {
			f.release()
		}
	}
	f.mu.Lock()
	revealed := f.revealed
	f.mu.Unlock()
	if !revealed && !f.revealing {
		f.revealing = true
		f.window.Invalidate()
	}
}

// startHeld gives the workbench that the window built its new start, and then tells it that the host answers its calls. A start
// that the host refused ends as the failure of that start, as a main page whose start document failed: the workbench is not told
// that it started (docs/spec/native-host.md#page-start). A start whose window closed meanwhile, as a quit closes the last window,
// names no window and ends without a failure, since no screen shows it and no workbench takes it. Call it outside the main thread,
// because the start waits for steps of the main thread.
func (f *Frontend) startHeld() {
	if h := f.framework.host.Load(); h != nil {
		// A window that went on the screen shows the last frame of its previous workbench until the first screen of the new one.
		f.mu.Lock()
		shown := f.revealed
		f.mu.Unlock()
		if err := f.framework.start(h, f, shown); errors.Is(err, host.ErrNoStartWindow) {
			return
		} else if err != nil {
			host.LogError("workbench start", err)
			f.framework.workbench.StartFailed(f, err)
			return
		}
	}
	f.framework.workbench.Shown(f)
}

// CallWorkbench delivers script to the workbench of the window.
func (f *Frontend) CallWorkbench(script string) { f.framework.workbench.Call(f, script) }
