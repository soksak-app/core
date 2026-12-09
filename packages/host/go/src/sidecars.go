// The sidecar channels.
//
// Starts a sidecar that a plugin declared as a dependency in plugin.json on its first use and
// passes one-line JSON messages between the surface pages and the sidecar. The message body is not
// interpreted. The forms are defined in docs/spec/sidecars.md.
//
// A sidecar is found only through the staged configuration files.
//
//	environment.json                  plugins: plugins
//	modules/<plugin>/plugin.json     sidecars: sidecars
//	modules/<sidecar>/sidecar.json   executable: path of the executable inside the sidecar folder
//
// The executable is placed in the same directory as the application executable, with the same file name.

package host

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"maps"
	"math"
	"net"
	"os"
	"os/exec"
	"path"
	"path/filepath"
	"reflect"
	"slices"
	"sort"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
	sok "github.com/soksak-app/core/packages/sok/go/src"
	sokplatform "github.com/soksak-app/core/packages/sok/go/src/platform"
)

// SidecarMessage is the event value that passes a message sent by a sidecar to the page.
type SidecarMessage struct {
	Sidecar string          `json:"sidecar"`
	Surface string          `json:"surface"`
	Body    json.RawMessage `json:"body"`
	// Cids are the correlation identifiers of the requests that this message answers (docs/spec/sidecars.md#messages).
	Cids []string `json:"cids,omitempty"`
}

// SidecarFailure is the event value that tells the page of the surface that was sent to a sidecar about the failure of that sidecar
// (docs/spec/sidecars.md#failure).
type SidecarFailure struct {
	Sidecar string `json:"sidecar"`
	Surface string `json:"surface"`
	Reason  string `json:"reason"`
}

// sidecarMessageLimit is the maximum number of bytes before the line break in one line of a sidecar message (docs/spec/sidecars.md#messages).
// It holds a schema snapshot of several MB with a margin of ten times or more, and it limits the memory reserved for one message to this size.
const sidecarMessageLimit = 64 << 20

type sidecarRequest struct {
	Surface string `json:"surface"`
	Root    string `json:"root"`
	// Grant is true for a request that reads the folder of a folder grant (docs/spec/sidecars.md#requests).
	Grant  bool `json:"grant,omitempty"`
	Closed bool `json:"closed,omitempty"`
	// Cids are the correlation identifiers of the inputs that this request continues (docs/spec/sidecars.md#messages).
	Cids []string        `json:"cids,omitempty"`
	Body json.RawMessage `json:"body,omitempty"`
}

type sidecarEvent struct {
	Surface string          `json:"surface"`
	Body    json.RawMessage `json:"body"`
}

// sidecarOutput is the declared form of a standard output message. It distinguishes a missing surface from an empty string. When closed exists, it is
// the reply to closed, and error is the reason it could not be closed (docs/spec/sidecars.md#messages).
type sidecarOutput struct {
	Surface *string         `json:"surface"`
	Body    json.RawMessage `json:"body"`
	Closed  *bool           `json:"closed"`
	Error   *string         `json:"error"`
	// Cids are the correlation identifiers of the requests that this message answers (docs/spec/sidecars.md#messages).
	Cids []string `json:"cids"`
	// Process, Request and Started are the members of the answer to a process query; a line with process is that answer, and
	// its surface may be null (docs/spec/sidecars.md#process-identity).
	Process *int   `json:"process"`
	Request *int64 `json:"request"`
	Started *int64 `json:"started"`
}

// ClosingSurface is a surface for which the host sent closed and the sidecar has not replied yet (host.sidecars).
type ClosingSurface struct {
	Sidecar string `json:"sidecar"`
	Surface string `json:"surface"`
}

type sidecar struct {
	name string
	// endReason is how the persistent connection ended when no protocol violation ended it: eof, unfinished line or read error.
	endReason string
	// version is the version that a persistent service sent in its hello reply, or nil when the reply had none.
	version    *string
	cmd        *exec.Cmd
	stdin      io.WriteCloser
	conn       net.Conn
	persistent bool
	// plugins are the plugins that listed the sidecar in dependencies while this process ran, so a layout surface of a plugin that
	// was removed or disabled still counts as a session of the service (docs/spec/persistent-services.md#updates). c.mu protects it.
	plugins []string
	// servicePID is the process of the service endpoint that a persistent connection reached.
	servicePID int
	// imageSupplier is the process from which the host takes the transfer images of the image envelopes of this process, nil on a
	// platform whose token names no handle of the supplier; the reader closes it when it ends
	// (docs/spec/native-surfaces.md#image-frames-on-windows).
	imageSupplier platform.ImageSupplier
	// spawnedAt is the time before the host started the process, or the zero time when the host did not start it.
	spawnedAt time.Time
	// readyRecorded is true once the first message line after the spawn is recorded (recordReady).
	readyRecorded bool
	outbox        chan queuedLine
	// writing is the size in bytes of the line that the writer is writing, and 0 between lines.
	writing lineWrite
	// terminated is true once the stop sent the terminate signal to the process group: a line that the writer could not
	// write after it is a line that the stop ended, not a failure.
	terminated atomic.Bool
	// killed is true once a second quit sent the force-kill signal to the process group, so its exit is the quit itself.
	killed atomic.Bool
	// readEnded is true once the reader of a persistent connection failed the waiting closes at its end, so a later close
	// registers no waiter that no answer ends. c.mu protects it.
	readEnded bool
	exited    chan struct{}
	muClosed  sync.Mutex
	// held is the number of the held returns and closes. A sender raises it before it orders a held message.
	held          atomic.Int64
	pendingCloses pendingLines // The pending closed messages, in the order of sending
	// pendingReplies buffers the immutable image acks when the channel is full.
	// Each item is kept so that a reply with a different sequence does not overwrite another.
	pendingReplies pendingLines
	closeWaiters   map[string]chan error
	// processQueries are the process queries sent to this process that wait for their answer, by request. c.mu protects it.
	processQueries map[int64]processQuery
	// ownerMutex serializes the close of the owner of a persistent service, and transportClosed is true once it closed the
	// transport, so the close of a replacement and the close of a stop run once between them.
	ownerMutex sync.Mutex
	// responseMutex serializes persistent response enqueue with closing the connection and outbox.
	responseMutex   sync.Mutex
	transportClosed bool
	// retained is the number of sessions that the service closed for each retain request.
	retained map[string]int
	// listed holds the sessions of each answer to a sessions request, by request, until its waiter reads them. c.mu protects it.
	listed map[string]json.RawMessage
	// surfaces are the surfaces that sent requests to this process. They are the surfaces to tell about a failure. c.mu protects it.
	surfaces map[string]bool
	// roots holds the root that the last request of each surface in surfaces carried. An answer of the host to this process
	// carries it, also after the close of the surface, since the sidecar finds a session by root and surface
	// (docs/spec/sidecars.md#messages). c.mu protects it.
	roots map[string]string
	// closedSurfaces marks sessions this process must no longer deliver after native-view removal. c.mu protects it.
	closedSurfaces map[string]bool
	// grants holds, for each surface that sent a grant request to this process, the window that receives its replies. A grant request
	// keeps no session, so the surface is not in surfaces and its close sends no closed message (docs/spec/sidecars.md). c.mu protects it.
	grants map[string]SidecarOwner
	// stopClosing is a close of this process that Stop removed from the closing list. A sidecar on standard input and output replies to this close while it ends,
	// so that reply is not a failure (docs/spec/sidecars.md#messages). c.mu protects it.
	stopClosing map[string]int
	// read records violated while stopping and closes exited. Stop reads it after exited. violated means that reading stopped
	// because of a protocol violation.
	violated bool
	// waited closes when the process of a sidecar on standard input and output exited; state and waitErr are the result of the
	// wait, and read only after waited (docs/spec/sidecars.md#declaration-and-startup).
	waited  chan struct{}
	state   *os.ProcessState
	waitErr error
	// exit orders the end of the process group of a sidecar on standard input and output before the reap of its leader.
	exit processExit
	// stderrEnded closes when the copy of the standard error ended and wrote its last text.
	stderrEnded chan struct{}
	// begin starts the write and read goroutines of a registered process.
	begin func()
}

// processExit is the exit of the process of a sidecar on standard input and output, which orders the end of its process group
// before its reap (docs/spec/sidecars.md#declaration-and-startup). The exit wait reads the exit without reaping it and then
// ends the group; it reaps the process only after that end. So until the end of the group its leader is a process of the host
// that no one reaped, and its pid names its group in every signal and no other process. After the end of the group no process
// of the group runs, and a signal has nothing to end.
type processExit struct {
	mu         sync.Mutex
	groupEnded bool
}

// signalGroup sends a signal to the process group through signal while the group has not ended; after its end nothing of it
// runs, so nothing is sent.
func (e *processExit) signalGroup(signal func() error) error {
	e.mu.Lock()
	defer e.mu.Unlock()
	if e.groupEnded {
		return nil
	}
	return signal()
}

// endAndReap waits through waitExit for the exit of leader, ends its process group through end and reaps leader. It reports
// the failures of the exit wait and of the end through failed, which do not stop the reap, and returns the result of the reap.
func (e *processExit) endAndReap(leader *os.Process, waitExit func(pid int) error, end func() error,
	failed func(error)) (*os.ProcessState, error) {
	if err := waitExit(leader.Pid); err != nil {
		failed(err)
	}
	e.mu.Lock()
	ended := end()
	e.groupEnded = true
	e.mu.Unlock()
	if ended != nil {
		failed(ended)
	}
	return leader.Wait()
}

// SidecarOwner is the window that owns a surface. It provides the root of sidecar messages and receives events.
type SidecarOwner interface {
	ProjectRoot() string
	Emit(name string, data ...any)
	// DeliverSidecarMessage passes a message that a sidecar sent to the receivers that the page of the window routed for it
	// (docs/spec/native-surfaces.md#view-surfaces).
	DeliverSidecarMessage(message SidecarMessage)
}

// Sidecars manages the sidecar processes of one application and the windows that own surfaces.
type Sidecars struct {
	mu sync.Mutex
	// presents are the image presents of the sidecars that wait for the main thread, which the stop refuses.
	presents            imagePresents
	imageDetachRequests map[string]*imageDetachWaiter
	// requests remembers the requests with correlation identifiers that wait for a reply (sidecar_reply.go).
	requests requestLedger
	// awaited holds the waiter of each send that awaits the reply with its correlation identifier (docs/spec/persistent-services.md#owned-session-messages). c.mu protects it.
	awaited map[awaitKey]chan awaitedReply
	// dropped holds the awaited sends whose call ended before their reply, so that the reply is logged as late. c.mu protects it.
	dropped map[awaitKey]bool
	// declarations protects declared, displayNames, persistent, basenames and refused.
	// An installation adds declarations while the application runs and a start
	// reads the executable outside c.mu, so it is separate from c.mu.
	declarations sync.RWMutex
	declared     map[string]string
	displayNames map[string]string
	// refused holds the installed sidecars that are not declared because their declaration cannot be read or checked, with
	// the error.
	refused map[string]string
	// versions holds the version that installed.json records for each declared sidecar.
	versions   map[string]string
	persistent map[string]bool
	// processes holds the sidecars whose sidecar.json declares processes: they start processes for surfaces and answer process
	// queries (docs/spec/sidecars.md#process-identity).
	processes map[string]bool
	// grants holds the sidecars whose sidecar.json declares grant true: they serve folder grant requests, which carry the granted
	// folder as root and the grant member (docs/spec/sidecars.md#folder-grant).
	grants map[string]bool
	// persistentSurfaces records, for each layout surface session owned by a persistent service, the persistent sidecars
	// that the surface sent to, including while a service is disconnected; a connection notice reaches only those surfaces.
	persistentSurfaces map[string]map[string]bool
	running            map[string]*sidecar
	// processRequests is the request of the last process query; c.mu protects it.
	processRequests int64
	// starting is a sidecar that is starting. The start happens outside the lock, and when it ends, the channel is closed.
	starting map[string]chan struct{}
	// closing holds, for each sidecar, the surfaces whose closed was sent and not answered, with the number of those
	// closes. A surface closed again before the answer receives one answer per close.
	closing map[string]map[string]int
	// ClosingChanged enqueues an immutable status under the state lock in mutation order.
	// It must not block or read sidecar state. ClosingInvalidated refreshes UI outside the lock.
	ClosingChanged     func(SidecarStatus)
	ClosingInvalidated func()
	owners             map[string]SidecarOwner
	// layout is the plugin of each surface of the last complete list of the project layouts, and nil before the first list. A session
	// stays recoverable while a layout holds its surface, also when the surface has not sent in this process.
	layout map[string]string
	// roots are the project directories at the time a surface first sent. A sidecar finds a session by root and surface,
	// so even after the project of the window changed, the requests and closes of an already open surface are sent with this root.
	roots map[string]string
	// serviceRoots holds, for each persistent sidecar, the roots under which its sessions answer listed a session of each service
	// surface of an open window, so a retain keeps a session that a service opened before this process, whose root this process did
	// not send (docs/spec/persistent-services.md#owned-sessions).
	serviceRoots map[string]map[string]map[string]bool
	// WindowOpen tells whether a window of the given name is open; the host sets it. A retain keeps the sessions of the services of the
	// open windows (docs/spec/plugins.md#services). nil holds no window open.
	WindowOpen func(name string) bool
	stopped    bool
	// quitStop is the stop that the quit runs before the application exits, nil before it begins.
	quitStop *quitStop
	// unannouncedLoss is a persistent sidecar whose connection was lost and whose owning surfaces have not been told yet (V5-106).
	// The start that announces the loss consumes this record; the first start has no announcement.
	unannouncedLoss map[string]bool
	// replacing holds the persistent services that Replace closes: the running and the installed version, which the
	// reconnection after the close writes to the log.
	replacing map[string]replacement
	// basenames are the basenames of the persistent sidecar executables and their sidecar names.
	basenames map[string]string
	// stopSignal closes when the sidecars stop. It ends the waits of a start and of a replacement, which no time limit ends
	// (docs/spec/persistent-services.md#service-transport).
	stopSignal chan struct{}
	// operation closes when the running plugin operation ends, and is nil while none runs. While it runs no persistent service
	// starts, so the comparison of the operation with the live services holds until it writes installed.json
	// (docs/spec/persistent-services.md#updates). c.mu protects it.
	operation chan struct{}
	// Now is the clock of the restart limit of the sidecars of either transport (docs/spec/sidecars.md#failure) and of the waits of their
	// lines in the write queue and the write (docs/spec/logging.md#entrances). A test injects it; nil uses time.Now.
	Now func() time.Time
	// restarts holds the restart-limit record of each sidecar that has a counted failure. c.mu protects it.
	restarts map[string]*restartRecord
	// dependents are the plugins that list each sidecar in dependencies. declarations protects it.
	dependents map[string][]string
	// RetainSending is called with the service name after Retain prepared the service and before it sends retain. It is the point at which a check inserts
	// other work in between, and it is not called when nil.
	RetainSending func(name string)
	configDir     string
	// environmentSource returns the base of the environment of every sidecar, which the host sets to the environment of the login
	// shell. A channel without it, which only tests create, starts its sidecars in the environment of the test process.
	environmentSource func() (map[string]string, error)
	// sokFolder is the folder of the host executable, where the application bundle holds sok (docs/spec/cli.md).
	sokFolder   string
	nextRequest uint64
}

// restartWindow and restartLimit are the sliding window and the number of counted failures of the restart limit of a sidecar of either
// transport (docs/spec/sidecars.md#failure).
const (
	restartWindow = 300 * time.Second
	restartLimit  = 4
)

// restartRecord is the restart-limit record of one sidecar. failures are the times of the counted failures, oldest first. When the
// limit stops the restarts, stopped is true.
type restartRecord struct {
	failures []time.Time
	stopped  bool
}

// errRestartLimit is the reason of the connection notice of a persistent service whose restarts the restart limit stopped
// (docs/spec/persistent-services.md#service-transport).
var errRestartLimit = errors.New("restart limit")

// revival is the revival of one lost persistent connection. counted is true once a failure of that disconnect is counted, because one
// disconnect counts at most one failure (docs/spec/persistent-services.md#service-transport).
type revival struct{ counted bool }

// serviceStartFailure is a start failure of the creation path of a persistent service that the restart limit counts: the service ended
// before its endpoint, or its connection ended before the hello answer.
type serviceStartFailure struct{ text string }

func (e serviceStartFailure) Error() string { return e.text }

// now is the time of the restart limit and of the write waits: the injected Now, or time.Now when no test injects one.
func (c *Sidecars) now() time.Time {
	if c.Now != nil {
		return c.Now()
	}
	return time.Now()
}

// countFailure counts a failure of the sidecar name at the current time among the failures within restartWindow.
// It reports true when this failure is the restartLimit-th counted one, which stops the restarts. It is called holding c.mu.
func (c *Sidecars) countFailure(name string) bool {
	record := c.restarts[name]
	if record == nil {
		record = &restartRecord{}
		c.restarts[name] = record
	}
	return record.count(c.now())
}

// count counts a failure at now among the failures within restartWindow, which the record keeps. It reports true when
// this failure is the restartLimit-th counted one, which stops the restarts.
func (r *restartRecord) count(now time.Time) bool {
	kept := r.failures[:0]
	for _, at := range r.failures {
		if now.Sub(at) <= restartWindow {
			kept = append(kept, at)
		}
	}
	r.failures = append(kept, now)
	if len(r.failures) < restartLimit {
		return false
	}
	r.stopped = true
	return true
}

// reportRestartLimit writes the stop of the restarts of the sidecar name by the restart limit to the log and as an event.
func reportRestartLimit(name string) {
	LogError("sidecar "+name, fmt.Sprintf("restart limit: %d failures within %d s", restartLimit, int(restartWindow/time.Second)))
	EmitHost(LevelError, "host.sidecar.restart-limit", map[string]any{"sidecar": name})
}

// countServiceFailure counts a failure of the persistent service name while the host is neither stopping its sidecars nor replacing the
// sidecar, and reports the stop when it is the restartLimit-th one. lost is the revival of the disconnect that the failure belongs to, nil
// for a start that a send or a retain runs; a disconnect whose failure is already counted counts nothing more. It returns true when the
// restarts are stopped by this failure. It is called holding c.mu.
func (c *Sidecars) countServiceFailure(name string, lost *revival) bool {
	if _, replacing := c.replacing[name]; c.stopped || replacing || (lost != nil && lost.counted) {
		return false
	}
	if lost != nil {
		lost.counted = true
	}
	if !c.countFailure(name) {
		return false
	}
	reportRestartLimit(name)
	return true
}

// restartStopped reports whether the restart limit stops the restarts of the sidecar name. It is called holding c.mu.
func (c *Sidecars) restartStopped(name string) bool {
	record := c.restarts[name]
	return record != nil && record.stopped
}

// SurfaceOpened is called when the host creates a surface of plugin. It clears the restart limit of each stopped sidecar that the plugin
// lists in dependencies, so the next request starts the sidecar (docs/spec/sidecars.md#failure). It is called
// holding no lock; it takes c.mu.
func (c *Sidecars) SurfaceOpened(plugin, surface string) {
	c.clearDependencyStops(plugin, "surface", surface)
}

// PluginEnabled is called when the person enables plugin. It clears the restart limit of each stopped sidecar that the plugin
// lists in dependencies (docs/spec/sidecars.md#failure). It is called
// holding no lock; it takes c.mu.
func (c *Sidecars) PluginEnabled(plugin string) {
	c.clearDependencyStops(plugin, "plugin", plugin)
}

// clearDependencyStops clears the restart limit of each stopped sidecar that plugin lists in dependencies and writes the trace
// with origin, the field that names the surface or the plugin of the clear. It is called holding no lock; it takes c.mu.
func (c *Sidecars) clearDependencyStops(plugin, origin, value string) {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.declarations.RLock()
	defer c.declarations.RUnlock()
	for name, record := range c.restarts {
		if !record.stopped || !slices.Contains(c.dependents[name], plugin) {
			continue
		}
		delete(c.restarts, name)
		EmitHost(LevelDebug, "host.trace.sidecar.restart-reset", map[string]any{"sidecar": name, origin: value})
	}
}

// restartRefused applies the restart limit to a request from surface to the sidecar name, which has no running process. It returns true when
// the sidecar is stopped, and then the request is refused, whichever surface sent it; the stop is cleared only by SurfaceOpened. It is called
// holding c.mu.
func (c *Sidecars) restartRefused(name, surface string) bool {
	if !c.restartStopped(name) {
		return false
	}
	LogError("sidecar "+name, fmt.Sprintf("restart limit: request for %s refused", surface))
	return true
}

// SidecarDeclaration is one installed sidecar. Data is the content of its sidecar.json and Folder is the folder that holds it.
type SidecarDeclaration struct {
	Name   string
	Folder string
	Data   []byte
	// Error is the error that kept the installation from reading the sidecar, such as a missing sidecar.json; a declaration
	// with an error is refused with it, and its Folder, Data and Version are empty.
	Error string
	// Version is the version that installed.json records for the sidecar.
	Version string
	// Dependents are the ids of the plugins whose plugin.json lists the sidecar in dependencies (docs/spec/sidecars.md#failure).
	Dependents []string
}

// OutdatedSidecar is a persistent sidecar whose running service has another version than the installed one
// (docs/spec/persistent-services.md#updates). Running is nil when the service sent no version; Sessions counts the open
// surfaces of the application that have sent to the service, and Surfaces lists those surfaces, sorted. Installed is nil when the
// sidecar is no longer declared.
type OutdatedSidecar struct {
	Sidecar   string   `json:"sidecar"`
	Running   *string  `json:"running"`
	Installed *string  `json:"installed"`
	Sessions  int      `json:"sessions"`
	Surfaces  []string `json:"surfaces"`
}

// NewSidecars creates the channels from the declared sidecars. The executable is the executable path inside each Folder. It fails when the form of a declaration
// is wrong.
func NewSidecars(declarations []SidecarDeclaration, configDirectory string) (*Sidecars, error) {
	c := &Sidecars{
		awaited:             map[awaitKey]chan awaitedReply{},
		dropped:             map[awaitKey]bool{},
		imageDetachRequests: map[string]*imageDetachWaiter{},
		declared:            map[string]string{},
		displayNames:        map[string]string{},
		versions:            map[string]string{},
		persistent:          map[string]bool{},
		processes:           map[string]bool{},
		grants:              map[string]bool{},
		persistentSurfaces:  map[string]map[string]bool{},
		running:             map[string]*sidecar{},
		starting:            map[string]chan struct{}{},
		closing:             map[string]map[string]int{},
		owners:              map[string]SidecarOwner{},
		roots:               map[string]string{},
		serviceRoots:        map[string]map[string]map[string]bool{},
		unannouncedLoss:     map[string]bool{},
		restarts:            map[string]*restartRecord{},
		replacing:           map[string]replacement{},
		basenames:           map[string]string{},
		stopSignal:          make(chan struct{}),
	}
	executable, err := os.Executable()
	if err != nil {
		return nil, fmt.Errorf("host executable: %w", err)
	}
	c.sokFolder = filepath.Dir(executable)
	configDirectoryProvided := strings.TrimSpace(configDirectory) != ""
	if configDirectoryProvided {
		config, err := filepath.Abs(configDirectory)
		if err != nil {
			return nil, fmt.Errorf("config directory: %w", err)
		}
		config, err = filepath.EvalSymlinks(config)
		if err != nil {
			return nil, fmt.Errorf("config directory: %w", err)
		}
		c.configDir = config
	}
	if err := c.Declare(declarations); err != nil {
		return nil, err
	}
	return c, nil
}

// Declare declares the installed sidecars (docs/spec/installation.md#applying-a-change). The running process of a
// standard input and output sidecar whose executable changed or that is no longer declared stops by the stop rules, so
// the next Send starts the new executable. A persistent service uses the new executable from its next start. An
// invalid declaration fails without a change.
func (c *Sidecars) Declare(declarations []SidecarDeclaration) error {
	c.mu.Lock()
	before := c.statusLocked()
	changed, err := c.declare(declarations)
	if err != nil {
		c.mu.Unlock()
		return err
	}
	c.declarations.RLock()
	for name, process := range c.running {
		for _, plugin := range c.dependents[name] {
			if !slices.Contains(process.plugins, plugin) {
				process.plugins = append(process.plugins, plugin)
			}
		}
	}
	c.declarations.RUnlock()
	declarationChanged := !reflect.DeepEqual(before, c.statusLocked())
	if declarationChanged {
		c.closingChanged()
	}
	// A sidecar that is starting registers when its start ends, so the start is awaited before the running list is
	// read.
	for {
		var wait chan struct{}
		for _, name := range changed {
			if starting := c.starting[name]; starting != nil {
				wait = starting
				break
			}
		}
		if wait == nil {
			break
		}
		c.mu.Unlock()
		<-wait
		c.mu.Lock()
	}
	processes := make([]*sidecar, 0, len(changed))
	forgot := false
	for _, name := range changed {
		if process := c.running[name]; process != nil && !process.persistent {
			forgot = c.detach(name, process) || forgot
			processes = append(processes, process)
		}
	}
	if forgot {
		c.closingChanged()
	}
	c.mu.Unlock()
	if forgot || declarationChanged {
		c.closingInvalidated()
	}
	c.stopProcesses(processes, false, nil)
	return nil
}

// errNoConfigDirectory is the error of a persistent sidecar of a host without a configuration directory. It is an error of
// the host and not of the installed sidecar, so it fails the declaration.
var errNoConfigDirectory = errors.New("persistent transport requires a config directory")

// declare replaces the declarations with declarations and returns the declared sidecars whose executable changed or
// that are no longer declared. A sidecar whose declaration cannot be read or checked is refused and not declared, so the
// other installed sidecars and the host start (docs/spec/sidecars.md#declaration-and-startup). Nothing changes when the
// host has no configuration directory for a persistent sidecar.
func (c *Sidecars) declare(declarations []SidecarDeclaration) ([]string, error) {
	c.declarations.Lock()
	defer c.declarations.Unlock()
	declared := map[string]string{}
	displayNames := map[string]string{}
	versions := map[string]string{}
	persistent := map[string]bool{}
	processes := map[string]bool{}
	grants := map[string]bool{}
	basenames := map[string]string{}
	dependents := map[string][]string{}
	refused := map[string]string{}
	for _, item := range declarations {
		name := item.Name
		var checked checkedDeclaration
		err := errors.New(item.Error)
		if item.Error == "" {
			checked, err = c.checkDeclaration(item, basenames)
		}
		if errors.Is(err, errNoConfigDirectory) {
			return nil, err
		}
		if err != nil {
			LogError("sidecar declaration", fmt.Sprintf("sidecar %s: %v", name, err))
			refused[name] = err.Error()
			continue
		}
		if checked.persistent {
			basenames[checked.basename] = name
			persistent[name] = true
		}
		if checked.processes {
			processes[name] = true
		}
		if checked.grant {
			grants[name] = true
		}
		declared[name] = checked.program
		displayNames[name] = checked.displayName
		versions[name] = item.Version
		dependents[name] = item.Dependents
	}
	changed := []string{}
	for name, program := range c.declared {
		if declared[name] != program || displayNames[name] != c.displayNames[name] {
			changed = append(changed, name)
		}
	}
	c.declared, c.displayNames, c.versions, c.persistent, c.processes, c.grants, c.basenames, c.dependents, c.refused = declared, displayNames, versions, persistent, processes, grants, basenames, dependents, refused
	return changed, nil
}

// checkedDeclaration holds the facts of a sidecar.json that passed its check.
type checkedDeclaration struct {
	program     string
	displayName string
	persistent  bool
	processes   bool
	grant       bool
	basename    string
}

// checkDeclaration checks the sidecar.json of one installed sidecar against the declarations read before it, whose
// persistent executables hold basenames. The error names the path of the sidecar.json.
func (c *Sidecars) checkDeclaration(item SidecarDeclaration, basenames map[string]string) (checkedDeclaration, error) {
	file := filepath.Join(item.Folder, "sidecar.json")
	var sidecar struct {
		Executable  string `json:"executable"`
		DisplayName any    `json:"displayName"`
		Protocol    int    `json:"protocol"`
		Transport   string `json:"transport"`
		Processes   *bool  `json:"processes"`
		// Grant is the raw member, so that a present member that is not true, such as null, is refused.
		Grant json.RawMessage `json:"grant"`
		// HostReadOperations is decoded only to refuse it: the removed plugin host read it, so a declaration that still carries it
		// is of an earlier form.
		HostReadOperations json.RawMessage `json:"hostReadOperations"`
	}
	if err := json.Unmarshal(item.Data, &sidecar); err != nil {
		return checkedDeclaration{}, fmt.Errorf("%s: %w", file, err)
	}
	if sidecar.HostReadOperations != nil {
		return checkedDeclaration{}, fmt.Errorf("%s: hostReadOperations is removed", file)
	}
	if sidecar.Protocol != 1 {
		return checkedDeclaration{}, fmt.Errorf("%s: protocol %d is not supported", file, sidecar.Protocol)
	}
	if sidecar.DisplayName == nil {
		return checkedDeclaration{}, fmt.Errorf("%s: displayName is required", file)
	}
	displayName, ok := sidecar.DisplayName.(string)
	if !ok || !validSidecarDisplayName(displayName) {
		return checkedDeclaration{}, fmt.Errorf("%s: displayName must be soksak://sidecar/ followed by one lowercase identifier", file)
	}
	if sidecar.Transport != "" && sidecar.Transport != "persistent" {
		return checkedDeclaration{}, fmt.Errorf("%s: transport %s is not supported", file, sidecar.Transport)
	}
	if sidecar.Executable == "" || path.IsAbs(sidecar.Executable) || strings.Contains("/"+sidecar.Executable+"/", "/../") {
		return checkedDeclaration{}, fmt.Errorf("%s: executable %s is not a path inside the package", file, sidecar.Executable)
	}
	// The path names the program without the extension of Windows (docs/spec/sidecars.md#executable-file).
	if err := sok.CheckDeclaredExecutable("executable", sidecar.Executable); err != nil {
		return checkedDeclaration{}, fmt.Errorf("%s: %w", file, err)
	}
	if sidecar.Processes != nil && !*sidecar.Processes {
		return checkedDeclaration{}, fmt.Errorf("%s: processes must be true when it is present", file)
	}
	// A sidecar that serves folder grant requests declares grant true (docs/spec/sidecars.md#folder-grant).
	if sidecar.Grant != nil && string(sidecar.Grant) != "true" {
		return checkedDeclaration{}, fmt.Errorf("%s: grant must be true when it is present", file)
	}
	isPersistent := sidecar.Transport == "persistent"
	base := path.Base(sidecar.Executable)
	if isPersistent && c.configDir == "" {
		return checkedDeclaration{}, fmt.Errorf("%s: %w", file, errNoConfigDirectory)
	}
	if other, exists := basenames[base]; isPersistent && exists {
		return checkedDeclaration{}, fmt.Errorf("%s: executable basename %s is already used by %s", file, base, other)
	}
	return checkedDeclaration{program: filepath.Join(item.Folder, filepath.FromSlash(sidecar.Executable)), displayName: displayName, persistent: isPersistent, processes: sidecar.Processes != nil, grant: sidecar.Grant != nil, basename: base}, nil
}

// undeclared is the error of a request for the sidecar name that is not declared: the error of its refused declaration,
// or that no plugin declares it.
func (c *Sidecars) undeclared(name string) error {
	c.declarations.RLock()
	defer c.declarations.RUnlock()
	if refusal, ok := c.refused[name]; ok {
		return fmt.Errorf("sidecar %s: %s", name, refusal)
	}
	return fmt.Errorf("sidecar %s is not declared by any plugin", name)
}

func validSidecarDisplayName(value string) bool {
	if !strings.HasPrefix(value, "soksak://sidecar/") {
		return false
	}
	component := strings.TrimPrefix(value, "soksak://sidecar/")
	if len(component) == 0 || component[0] < 'a' || component[0] > 'z' {
		return false
	}
	for _, char := range component[1:] {
		if (char < 'a' || char > 'z') && (char < '0' || char > '9') && char != '-' {
			return false
		}
	}
	return true
}

// declaration returns the executable and the persistence of the declared sidecar name. It can be called independently of c.mu.
func (c *Sidecars) declaration(name string) (program string, persistent, ok bool) {
	c.declarations.RLock()
	defer c.declarations.RUnlock()
	program, ok = c.declared[name]
	return program, c.persistent[name], ok
}

// Send passes body that came from the surface surface of the owner window to the sidecar name.
// It serializes outside the mutex and sends through a non-blocking channel, so a slow sidecar does not block other sends.
func (c *Sidecars) Send(owner SidecarOwner, name, surface string, body json.RawMessage) error {
	return c.SendWithCids(owner, name, surface, body, nil)
}

// SendWithCids sends a page request that continues the inputs named by cids; the request line carries them as the field
// `cids`, and no field when cids is empty.
func (c *Sidecars) SendWithCids(owner SidecarOwner, name, surface string, body json.RawMessage, cids []string) error {
	return c.send(owner, name, surface, body, cids)
}

// SendFromPage sends a request of a page. A page outlives the close of its project for a moment, and its request then starts
// no session: a session has the root of its project.
func (c *Sidecars) SendFromPage(owner SidecarOwner, name, surface string, body json.RawMessage, cids []string) error {
	return c.sendFromPageGuarded(context.Background(), owner, name, surface, body, cids, nil)
}

func (c *Sidecars) sendFromPageGuarded(ctx context.Context, owner SidecarOwner, name, surface string, body json.RawMessage, cids []string, admit func() (func(), error)) error {
	c.mu.Lock()
	root, known := c.roots[surface]
	c.mu.Unlock()
	if !known {
		root = owner.ProjectRoot()
		if root == "" {
			return fmt.Errorf("mounted surface %s has no committed project", surface)
		}
	}
	return c.sendAtRootGuarded(ctx, owner, name, surface, root, body, cids, admit)
}

// send is the send of SendWithCids.
func (c *Sidecars) send(owner SidecarOwner, name, surface string, body json.RawMessage, cids []string) error {
	root, known := c.sessionRoot(surface)
	if !known {
		root = owner.ProjectRoot()
	}
	return c.sendAtRoot(owner, name, surface, root, body, cids)
}

// SendAtRoot is SendWithCids for a caller that states the project root of a surface that has no session yet: the session of the
// surface keeps the root that it started with, and root starts the session of a surface that has none.
func (c *Sidecars) SendAtRoot(owner SidecarOwner, name, surface, root string, body json.RawMessage, cids []string) error {
	if session, known := c.sessionRoot(surface); known {
		root = session
	}
	return c.sendAtRoot(owner, name, surface, root, body, cids)
}

// sessionRoot returns the project root of the session of surface, and whether the surface has one.
func (c *Sidecars) sessionRoot(surface string) (string, bool) {
	c.mu.Lock()
	defer c.mu.Unlock()
	root, known := c.roots[surface]
	return root, known
}

func (c *Sidecars) sendAtRoot(owner SidecarOwner, name, surface, root string, body json.RawMessage, cids []string) error {
	return c.sendAtRootGuarded(context.Background(), owner, name, surface, root, body, cids, nil)
}
func (c *Sidecars) sendAtRootGuarded(ctx context.Context, owner SidecarOwner, name, surface, root string, body json.RawMessage, cids []string, admit func() (func(), error)) error {
	return c.sendRootGuarded(ctx, owner, name, surface, root, false, body, cids, admit)
}

// sendRootGuarded is sendAtRootGuarded for a request that reads through a folder grant when grant is true: the root is the granted
// folder, the request carries the grant member, and the request neither starts nor changes the session of the surface
// (docs/spec/sidecars.md#requests).
func (c *Sidecars) sendRootGuarded(ctx context.Context, owner SidecarOwner, name, surface, root string, grant bool, body json.RawMessage, cids []string, admit func() (func(), error)) error {
	if err := ctx.Err(); err != nil {
		return err
	}
	// The JSON serialization is done outside the mutex.
	line, err := json.Marshal(sidecarRequest{Surface: surface, Root: root, Grant: grant, Cids: cids, Body: body})
	if err != nil {
		return fmt.Errorf("sidecar %s: %w", name, err)
	}
	line = append(line, '\n')
	c.traceMessage("sidecar.send", name, surface, body)

	// When this send is the first start after a connection loss, the connection notification is sent after the unlock (V5-106).
	// The notification calls back the picture reconstruction of the owner, so it cannot run inside the mutex. It runs on a
	// goroutine of its own, as the notification of a revival runs on the reader of the connection: the caller of a send can hold a
	// lock that the reconstruction takes again, as the window holds the order of the drawing states while it sends one of them
	// (Surfaces.sendImageDrawing), and a notification in the goroutine of that caller would wait for its own lock.
	var reconnected bool
	defer func() {
		if reconnected {
			routine.Go("sidecar-reconnected", func() { c.notifyConnection(name, nil) })
		}
	}()
	// Outdated UI invalidation runs after unlock; its status value is enqueued with the locked mutation.
	var outdatedChanged bool
	defer func() {
		if outdatedChanged {
			c.closingInvalidated()
		}
	}()
	// A refusal by the restart limit is reported to the owner after the unlock: as the failure event of a standard input and output sidecar,
	// and as the connection notice of a persistent service (docs/spec/sidecars.md#failure).
	var refusal *SidecarFailure
	var refusalNotice bool
	defer func() {
		if refusal != nil {
			owner.Emit("sidecar-failure", *refusal)
		}
		if refusalNotice {
			if body, err := connectionNotice(errRestartLimit); err != nil {
				LogError("sidecar "+name, fmt.Sprintf("connection notice serialization: %v", err))
			} else {
				owner.DeliverSidecarMessage(SidecarMessage{Sidecar: name, Surface: surface, Body: body})
			}
		}
	}()
	c.mu.Lock()
	defer func() {
		if outdatedChanged {
			c.closingChanged()
		}
		c.mu.Unlock()
	}()
	if c.stopped {
		return fmt.Errorf("sidecars are stopped")
	}
	if existing, known := c.roots[surface]; !grant && known && existing != root {
		return fmt.Errorf("sidecar %s: surface %s mounted project differs from its retained session", name, surface)
	}
	if _, _, ok := c.declaration(name); !ok {
		return c.undeclared(name)
	}
	if grant && !c.grants[name] {
		return fmt.Errorf("sidecar %s: does not serve folder grant requests", name)
	}
	if other, ok := c.owners[surface]; ok && other != owner {
		return fmt.Errorf("surface %s belongs to another window", surface)
	}
	if c.restartRefused(name, surface) {
		// default: the declaration was read above, so only its transport decides the report of the refusal.
		if _, persistent, _ := c.declaration(name); persistent {
			refusalNotice = true
		} else {
			refusal = &SidecarFailure{Sidecar: name, Surface: surface, Reason: "restart limit"}
		}
		return fmt.Errorf("sidecar %s: restart limit", name)
	}
	process, started, err := c.processContext(ctx, name, nil, false)
	if err != nil {
		return err
	}
	if started {
		reconnected = c.unannouncedLoss[name]
		delete(c.unannouncedLoss, name)
	}
	// The lock was released while starting, so the owner of the surface is checked again.
	if other, ok := c.owners[surface]; ok && other != owner {
		return fmt.Errorf("surface %s belongs to another window", surface)
	}
	// processContext released c.mu: another request may have committed a
	// different root for this same surface while the process started.
	if existing, known := c.roots[surface]; !grant && known && existing != root {
		return fmt.Errorf("sidecar %s: surface %s mounted project differs from its retained session", name, surface)
	}
	if admit != nil {
		release, err := admit()
		if err != nil {
			return err
		}
		defer release()
	} else if err := ctx.Err(); err != nil {
		return err
	}

	// Sends to the channel without blocking. When the channel is full, it returns the "is not keeping up" error.
	select {
	case process.outbox <- queue(line, c.now()):
		outdatedChanged = (started || !process.surfaces[surface] || c.owners[surface] == nil) && c.outdated(process)
		// A grant request is sessionless: it records no surface, owner, root or persistent surface, so no close message follows it.
		if grant {
			if process.grants == nil {
				process.grants = map[string]SidecarOwner{}
			}
			process.grants[surface] = owner
		} else {
			process.surfaces[surface] = true
			if process.roots == nil {
				process.roots = map[string]string{}
			}
			process.roots[surface] = root
			c.owners[surface] = owner
			// A surface of a window that shows no project has no session to keep: no retain list can name it without a root.
			if _, ok := c.roots[surface]; !ok && root != "" {
				c.roots[surface] = root
			}

			if process.closedSurfaces != nil {
				delete(process.closedSurfaces, surface)
			}
			if process.persistent {
				if c.persistentSurfaces == nil {
					c.persistentSurfaces = map[string]map[string]bool{}
				}
				if c.persistentSurfaces[surface] == nil {
					c.persistentSurfaces[surface] = map[string]bool{}
				}
				c.persistentSurfaces[surface][name] = true
			}
		}
		if len(cids) > 0 {
			for range c.requests.add(name, surface, cids, monotonicNanos()) {
				recordBufferDrop("sidecar reply ledger", 0, fmt.Sprintf("%d requests", pendingRequestLimit))
			}
			EmitHostCids(LevelInfo, "host.sidecar.request", cids, map[string]any{"name": name, "surface": surface, "bytes": len(body)})
		}
		return nil
	default:
		return fmt.Errorf("sidecar %s is not keeping up", name)
	}
}

// AwaitWriting returns once the writer of the running sidecar name writes a line larger than above bytes. A check uses it to
// know that the writer is inside the write of a line that the pipe of the sidecar cannot take, so it takes no more lines from
// the queue; a writer that never writes such a line leaves the check to the limit of its runner.
func (c *Sidecars) AwaitWriting(name string, above int) error {
	c.mu.Lock()
	process, ok := c.running[name]
	c.mu.Unlock()
	if !ok {
		return fmt.Errorf("sidecar %s is not running", name)
	}
	process.writing.await(above)
	return nil
}

// lineWrite is the size in bytes of the line that a writer is writing, 0 between lines; each change wakes the waits of await.
// The zero value is ready.
type lineWrite struct {
	mu   sync.Mutex
	size int
	// changed is closed at the next change and replaced by the next wait.
	changed chan struct{}
}

func (w *lineWrite) set(size int) {
	w.mu.Lock()
	defer w.mu.Unlock()
	w.size = size
	if w.changed != nil {
		close(w.changed)
		w.changed = nil
	}
}

// await returns once the size passes above.
func (w *lineWrite) await(above int) {
	for {
		w.mu.Lock()
		if w.size > above {
			w.mu.Unlock()
			return
		}
		if w.changed == nil {
			w.changed = make(chan struct{})
		}
		changed := w.changed
		w.mu.Unlock()
		<-changed
	}
}

// SendResponse passes a reply (such as an image return) to the sidecar.
// When the channel is full, it buffers the immutable replies in order and the write goroutine sends them.
func (c *Sidecars) SendResponse(name, surface, image string, body json.RawMessage) error {
	return c.sendResponse(nil, name, surface, image, body)
}

// sendResponse passes a reply to the sidecar process that produced it. A response to a discarded image may arrive after
// stop removed that process from the running list. A stdio process is ending and releases the image at process exit; a
// persistent service remains connected through close-owner and must receive the reply before shutdown.
func (c *Sidecars) sendResponse(source *sidecar, name, surface, image string, body json.RawMessage) error {
	// The answer carries the root that the process received for the surface, as a request does (docs/spec/sidecars.md#messages).
	c.mu.Lock()
	root := c.answerRoot(source, name, surface)
	c.mu.Unlock()
	// Serializes the JSON outside the mutex.
	line, err := json.Marshal(sidecarRequest{Surface: surface, Root: root, Body: body})
	if err != nil {
		return fmt.Errorf("sidecar %s: response serialize: %w", name, err)
	}
	line = append(line, '\n')

	c.mu.Lock()
	if c.stopped {
		if source == nil {
			c.mu.Unlock()
			return fmt.Errorf("sidecars are stopped")
		}
		if !source.persistent {
			c.mu.Unlock()
			LogInfo("sidecar "+name, fmt.Sprintf("canceled transfer image of closed surface %s while stopping; process exit releases transfer image", surface))
			return nil
		}
		source.responseMutex.Lock()
		if source.transportClosed {
			source.responseMutex.Unlock()
			c.mu.Unlock()
			return fmt.Errorf("sidecar %s response channel is disconnected", name)
		}
		defer source.responseMutex.Unlock()
		defer c.mu.Unlock()
		return c.queueResponse(source, name, surface, image, body, line)
	}
	defer c.mu.Unlock()
	process, ok := c.running[name]
	if source != nil {
		if !ok || process != source {
			return sidecarEnded{name}
		}
	} else if !ok {
		return sidecarEnded{name}
	}
	select {
	case <-process.exited:
		return fmt.Errorf("sidecar %s response channel is disconnected", name)
	default:
	}
	if process.persistent {
		process.responseMutex.Lock()
		if process.transportClosed {
			process.responseMutex.Unlock()
			return fmt.Errorf("sidecar %s response channel is disconnected", name)
		}
		defer process.responseMutex.Unlock()
	}
	return c.queueResponse(process, name, surface, image, body, line)
}

// answerRoot returns the root of the last request of surface to the process that an answer goes to: source, or the running
// process of name when source is nil. A surface that the process never received has the root of its window session, or the
// empty root when it has none. It is called with c.mu held.
func (c *Sidecars) answerRoot(source *sidecar, name, surface string) string {
	process := source
	if process == nil {
		process = c.running[name]
	}
	if process != nil {
		if root, ok := process.roots[surface]; ok {
			return root
		}
	}
	return c.roots[surface]
}

// queueResponse writes a response without blocking, or buffers the immutable line when the outbox is full. It is called
// with c.mu held so stop cannot retire the process between validation and enqueue.
func (c *Sidecars) queueResponse(process *sidecar, name, surface, image string, body json.RawMessage, line []byte) error {
	// Sends to the channel without blocking. When the channel is full, it buffers. The send and the hold are one step under
	// muClosed, so the writer that finds the channel empty finds the held reply.
	process.muClosed.Lock()
	select {
	case process.outbox <- queue(line, c.now()):
		process.muClosed.Unlock()
		return nil
	default:
		// The channel is full, so the immutable replies are kept in order.
		responseKey := surface + ":" + image + ":" + string(body)
		limit := process.pendingReplies.add(line, c.now(), &process.held)
		process.muClosed.Unlock()
		if limit != "" {
			recordBufferDrop("sidecar "+name+" pending replies", len(line), limit)
			return fmt.Errorf("sidecar %s: the pending replies reached %s, so a reply of surface %s is dropped", name, limit, surface)
		}
		LogInfo("sidecar "+name, fmt.Sprintf("response queue full, buffering %s", responseKey))
		return nil
	}
}

// Close notifies all running sidecars of the removed surface.
func (c *Sidecars) Close(surface string) {
	c.closeObserved(surface, false, func() {})
}

// NativeViewRemoved closes stdio sessions of a removed native view while keeping a persistent session whose surface remains in its layout.
func (c *Sidecars) NativeViewRemoved(surface string) {
	c.closeObserved(surface, true, func() {})
}

// closeObserved exposes the queued-close boundary for controlled answer interleavings.
// queued runs without the state lock, after the close is queued and before idle replacement.
func (c *Sidecars) closeObserved(surface string, nativeView bool, queued func()) {
	changed := c.closeSurfaceMode(surface, nativeView)
	queued()
	if changed {
		c.closingInvalidated()
	}
	c.replaceIdle()
}

// closeSurface sends closed for surface to the running sidecars that received a request for it, and returns true when it recorded a
// surface that waits for a reply. A sidecar that never received the surface holds no session of it and gets no closed notice.
func (c *Sidecars) closeSurface(surface string) bool {
	return c.closeSurfaceMode(surface, false)
}

func (c *Sidecars) closeSurfaceMode(surface string, nativeView bool) bool {
	addressed := false
	c.mu.Lock()
	defer func() {
		if addressed {
			c.closingChanged()
		}
		c.mu.Unlock()
	}()
	// A grant request keeps no session, so its surface gets no closed message; its replies have no window after the close.
	for _, process := range c.running {
		delete(process.grants, surface)
	}
	if _, ok := c.owners[surface]; !ok {
		return false
	}
	root := c.roots[surface]
	keepPersistent := nativeView && len(c.persistentSurfaces[surface]) > 0
	if !keepPersistent {
		delete(c.owners, surface)
		delete(c.roots, surface)
		delete(c.persistentSurfaces, surface)
		// The session of the surface ends, which ends its pending image detaches.
		c.releaseImageDetachesLocked(releasedBySession, func(target imageDetachTarget) bool { return target.Surface == surface })
	}

	line, err := json.Marshal(sidecarRequest{Surface: surface, Root: root, Closed: true})
	if err != nil {
		LogError("sidecar close "+surface, fmt.Sprintf("marshal: %v", err))
		return false
	}
	line = append(line, '\n')

	for _, process := range c.running {
		if !process.surfaces[surface] {
			continue
		}
		if keepPersistent && process.persistent {
			continue
		}
		addressed = true
		if keepPersistent {
			if process.closedSurfaces == nil {
				process.closedSurfaces = map[string]bool{}
			}
			process.closedSurfaces[surface] = true
		}
		if c.closing[process.name] == nil {
			c.closing[process.name] = map[string]int{}
		}
		c.closing[process.name][surface]++
		// Sends to the channel without blocking. When the channel is full, it stores it in pendingCloses. The send and the hold
		// are one step under muClosed, so the writer that finds the channel empty finds the held close.
		process.muClosed.Lock()
		select {
		case process.outbox <- queue(line, c.now()):
			process.muClosed.Unlock()
		default:
			// The channel is full, so the closed messages are kept in the order of sending.
			limit := process.pendingCloses.add(line, c.now(), &process.held)
			process.muClosed.Unlock()
			if limit != "" {
				// The close is not sent, so no reply to it comes: the surface is not waited for. The sidecar keeps its session
				// until it ends.
				recordBufferDrop("sidecar "+process.name+" pending closes", len(line), limit)
				if c.closing[process.name][surface]--; c.closing[process.name][surface] == 0 {
					delete(c.closing[process.name], surface)
				}
				continue
			}
			LogInfo("sidecar "+process.name, fmt.Sprintf("close %s: outbox full, buffered", surface))
		}
	}
	return addressed
}

// Closing returns the surfaces for which closed was sent and no reply was received, in the order of sidecar and surface (host.sidecars).
func (c *Sidecars) Closing() []ClosingSurface {
	c.mu.Lock()
	defer c.mu.Unlock()
	return c.closingLocked()
}

func (c *Sidecars) closingLocked() []ClosingSurface {
	list := []ClosingSurface{}
	for sidecar, surfaces := range c.closing {
		for surface := range surfaces {
			list = append(list, ClosingSurface{Sidecar: sidecar, Surface: surface})
		}
	}
	sort.Slice(list, func(i, j int) bool {
		if list[i].Sidecar != list[j].Sidecar {
			return list[i].Sidecar < list[j].Sidecar
		}
		return list[i].Surface < list[j].Surface
	})
	return list
}

// Outdated returns the persistent sidecars whose running service has another version than the installed one, sorted by
// sidecar (host.sidecars, docs/spec/persistent-services.md#updates).
func (c *Sidecars) Outdated() []OutdatedSidecar {
	c.mu.Lock()
	defer c.mu.Unlock()
	return c.outdatedLocked()
}

// SidecarStatus is one atomic value of the application-wide host.sidecars status.
type SidecarStatus struct {
	Closing  []ClosingSurface  `json:"closing"`
	Outdated []OutdatedSidecar `json:"outdated"`
}

// Status returns closing and outdated from the same state-lock observation.
func (c *Sidecars) Status() SidecarStatus {
	c.mu.Lock()
	defer c.mu.Unlock()
	return c.statusLocked()
}

func (c *Sidecars) statusLocked() SidecarStatus {
	return SidecarStatus{Closing: c.closingLocked(), Outdated: c.outdatedLocked()}
}

func (c *Sidecars) outdatedLocked() []OutdatedSidecar {
	c.declarations.RLock()
	defer c.declarations.RUnlock()
	list := []OutdatedSidecar{}
	for name, process := range c.running {
		installed := c.installedLocked(name)
		if !process.persistent || (process.version != nil && installed != nil && *process.version == *installed) {
			continue
		}
		surfaces := c.sessionSurfacesLocked(process)
		var running *string
		if process.version != nil {
			version := *process.version
			running = &version
		}
		list = append(list, OutdatedSidecar{Sidecar: name, Running: running, Installed: installed, Sessions: len(surfaces), Surfaces: surfaces})
	}
	sort.Slice(list, func(i, j int) bool { return list[i].Sidecar < list[j].Sidecar })
	return list
}

// recordOutdatedConnection writes the event host.sidecar.outdated when the hello version of a persistent service differs from
// the version that installed.json records, or when it has none (docs/spec/persistent-services.md#updates). It is called without
// the lock. An undeclared sidecar has no installed version to compare; the declaration check refuses its start before the connection.
func (c *Sidecars) recordOutdatedConnection(name string, running *string) {
	c.declarations.RLock()
	installed := c.installedLocked(name)
	c.declarations.RUnlock()
	if installed == nil || (running != nil && *running == *installed) {
		return
	}
	var version any
	if running != nil {
		version = *running
	}
	EmitHost(LevelWarn, "host.sidecar.outdated", map[string]any{"name": name, "running": version, "installed": *installed})
}

// sessionsLocked counts the sessions of the service process: the open surfaces of the application that have sent
// to it, and each surface of the layouts of a plugin that listed it while the process ran, which may hold a session that an earlier
// application left. Call it with c.mu held.
func (c *Sidecars) sessionsLocked(process *sidecar) int {
	return len(c.sessionSurfacesLocked(process))
}

// sessionSurfacesLocked lists the surfaces that the sessions of the service process count, each once, sorted. It is called with c.mu held.
func (c *Sidecars) sessionSurfacesLocked(process *sidecar) []string {
	counted := map[string]bool{}
	for surface := range process.surfaces {
		if c.owners[surface] != nil {
			counted[surface] = true
		}
	}
	for surface, plugin := range c.layout {
		if slices.Contains(process.plugins, plugin) && !(process.surfaces[surface] && c.owners[surface] != nil) {
			counted[surface] = true
		}
	}
	// A service surface whose sessions the service listed holds sessions that this process may not have sent to.
	for surface := range c.serviceRoots[process.name] {
		counted[surface] = true
	}
	surfaces := make([]string, 0, len(counted))
	for surface := range counted {
		surfaces = append(surfaces, surface)
	}
	sort.Strings(surfaces)
	return surfaces
}

// outdated reports whether process is a persistent service whose version differs from the installed version of its
// sidecar. A service that sent no version is of an earlier version. It is called with c.mu held.
func (c *Sidecars) outdated(process *sidecar) bool {
	if !process.persistent {
		return false
	}
	c.declarations.RLock()
	installed := c.installedLocked(process.name)
	c.declarations.RUnlock()
	return process.version == nil || installed == nil || *process.version != *installed
}

// installedLocked is the version that installed.json records for the declared sidecar name, or nil when the sidecar
// is not declared. Call it with c.declarations held.
func (c *Sidecars) installedLocked(name string) *string {
	if _, declared := c.declared[name]; !declared {
		return nil
	}
	version := c.versions[name]
	return &version
}

// replacement is the versions of a persistent service that is being replaced.
type replacement struct {
	running *string
	// installed is nil when the sidecar is not declared: the replacement ends the service and starts nothing.
	installed *string
	// pid is the process of the service endpoint, which ends before the installed service starts.
	pid int
}

// Replace replaces the persistent service of the sidecar name, whose `hello` version differs from the installed
// version: it sends close-owner and shutdown, closes the connection, and the reconnection that follows starts the
// installed executable through the creation path and notifies the surfaces that sent to the sidecar
// (docs/spec/persistent-services.md#updates). A sidecar without a running service of another version is refused.
func (c *Sidecars) Replace(ctx context.Context, name string) error {
	c.mu.Lock()
	process, err := c.reserveReplacementLocked(name)
	c.mu.Unlock()
	if err != nil {
		return err
	}
	return c.runReplacement(ctx, name, process)
}

// reserveReplacementLocked records the replacement of the persistent service of the sidecar name, which a replacement that
// is already recorded or a service that is not outdated refuses, and returns its process. The caller holds c.mu.
func (c *Sidecars) reserveReplacementLocked(name string) (*sidecar, error) {
	process, running := c.running[name]
	if c.stopped || !running || !c.outdated(process) {
		return nil, fmt.Errorf("sidecar %s: no running service of another version than the installed one", name)
	}
	if _, replacing := c.replacing[name]; replacing {
		return nil, fmt.Errorf("sidecar %s: a replacement is running", name)
	}
	c.declarations.RLock()
	installed := c.installedLocked(name)
	c.declarations.RUnlock()
	c.replacing[name] = replacement{running: process.version, installed: installed, pid: process.servicePID}
	return process, nil
}

// BeginPluginOperation holds every start of a persistent service until EndPluginOperation, so no service starts between the
// comparison of a plugin operation with the live services and its write (docs/spec/persistent-services.md#updates). A send that
// needs a service waits for the end of the operation.
func (c *Sidecars) BeginPluginOperation() {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.operation = make(chan struct{})
}

// EndPluginOperation lets the starts that BeginPluginOperation holds run.
func (c *Sidecars) EndPluginOperation() {
	c.mu.Lock()
	defer c.mu.Unlock()
	if c.operation != nil {
		close(c.operation)
		c.operation = nil
	}
}

// RunningServices returns the version that the live service of each declared persistent sidecar runs: the hello version of its
// connection, which an attach creates for a live service that this host has not connected; the attach starts no executable. A nil
// version is a service that sent no version (docs/spec/persistent-services.md#updates).
func (c *Sidecars) RunningServices() (sok.Services, error) {
	c.declarations.RLock()
	names := make([]string, 0, len(c.persistent))
	for name, persistent := range c.persistent {
		if persistent {
			names = append(names, name)
		}
	}
	c.declarations.RUnlock()
	sort.Strings(names)
	services := sok.Services{}
	for _, name := range names {
		c.mu.Lock()
		process, _, err := c.processContext(context.Background(), name, nil, true)
		var version *string
		if err == nil && process.version != nil {
			running := *process.version
			version = &running
		}
		c.mu.Unlock()
		if errors.Is(err, errNoLiveService) {
			continue
		}
		if err != nil {
			return nil, err
		}
		services[name] = version
	}
	return services, nil
}

// HeldServices returns the running version and the sessions count of the service of each sidecar of held, and reports false when no
// connected service holds the operation any longer. The count is nil before the first list of the layouts.
func (c *Sidecars) HeldServices(held sok.Held) ([]sok.HeldService, bool) {
	c.mu.Lock()
	defer c.mu.Unlock()
	services := make([]sok.HeldService, 0, len(held.Sidecars))
	holds := false
	for _, sidecar := range held.Sidecars {
		service := sok.HeldService{Sidecar: sidecar.Sidecar, Planned: sidecar.Planned, Running: sidecar.Running}
		if process, running := c.running[sidecar.Sidecar]; running {
			service.Running = nil
			if process.version != nil {
				version := *process.version
				service.Running = &version
			}
			holds = holds || service.Running == nil || *service.Running != sidecar.Planned
			if c.layout != nil {
				sessions := c.sessionsLocked(process)
				service.Sessions = &sessions
			}
		}
		services = append(services, service)
	}
	return services, holds
}

// EndServices ends each service that holds the plugin operation held, as a replacement ends a service: close-owner, shutdown, the
// close of the connection and the wait for the exit of its process. The reconnection that follows starts the installed executable
// after the plugin operation (docs/spec/persistent-services.md#updates). Before the first list of the layouts the sessions of a service
// are not known, and it ends nothing.
func (c *Sidecars) EndServices(ctx context.Context, held sok.Held) error {
	c.mu.Lock()
	known := c.layout != nil
	c.mu.Unlock()
	if !known {
		return fmt.Errorf("plugin %s: the sessions of sidecar %s are not known", held.Plugin, held.Sidecars[0].Sidecar)
	}
	current, err := platform.Current()
	if err != nil {
		return err
	}
	for _, sidecar := range held.Sidecars {
		c.mu.Lock()
		process, running := c.running[sidecar.Sidecar]
		if !running || c.stopped {
			c.mu.Unlock()
			if c.stopped {
				return errors.New("sidecars are stopped")
			}
			continue
		}
		if _, replacing := c.replacing[sidecar.Sidecar]; replacing {
			c.mu.Unlock()
			return fmt.Errorf("sidecar %s: a replacement is running", sidecar.Sidecar)
		}
		c.declarations.RLock()
		installed := c.installedLocked(sidecar.Sidecar)
		c.declarations.RUnlock()
		c.replacing[sidecar.Sidecar] = replacement{running: process.version, installed: installed, pid: process.servicePID}
		c.mu.Unlock()
		if err := c.runReplacement(ctx, sidecar.Sidecar, process); err != nil {
			return err
		}
		ended, err := current.WaitServiceProcessEnd(process.servicePID, c.stopSignal)
		if err != nil {
			return fmt.Errorf("sidecar %s: %w", sidecar.Sidecar, err)
		}
		if !ended {
			return errors.New("sidecars are stopped")
		}
		version := "none"
		if process.version != nil {
			version = *process.version
		}
		LogInfo("sidecar "+sidecar.Sidecar, fmt.Sprintf("service %s ended for plugin %s %s", version, held.Plugin, held.Version))
	}
	return nil
}

// Replacing returns the sidecars whose replacement is recorded, sorted by name. A call that replaces records each replacement
// that it decides before it returns.
func (c *Sidecars) Replacing() []string {
	c.mu.Lock()
	defer c.mu.Unlock()
	names := make([]string, 0, len(c.replacing))
	for name := range c.replacing {
		names = append(names, name)
	}
	sort.Strings(names)
	return names
}

// runReplacement closes the owner of the recorded replacement of name and its connection; a failed close drops the record.
func (c *Sidecars) runReplacement(ctx context.Context, name string, process *sidecar) error {
	if err := c.closePersistentOwner(process, ctx); err != nil {
		c.mu.Lock()
		delete(c.replacing, name)
		c.mu.Unlock()
		return fmt.Errorf("sidecar %s: replace: %w", name, err)
	}
	return nil
}

// replaceIdle replaces each outdated service that no open surface of this application and no project layout holds. Before the
// first list of the layouts the host does not know what they hold, so it replaces nothing.
// It records each replacement that it decides before it returns, so the caller that ran it can read what it decided
// (Replacing), and the replacement runs on its own routine.
func (c *Sidecars) replaceIdle() {
	for _, item := range c.Outdated() {
		c.mu.Lock()
		_, busy := c.replacing[item.Sidecar]
		known := c.layout != nil
		if item.Sessions != 0 || busy || !known {
			c.mu.Unlock()
			continue
		}
		name := item.Sidecar
		process, err := c.reserveReplacementLocked(name)
		c.mu.Unlock()
		if err != nil {
			LogError("replace", err)
			continue
		}
		routine.Go("sidecar-replace", func() {
			if err := c.runReplacement(context.Background(), name, process); err != nil {
				LogError("replace", err)
			}
		})
	}
}

// closingInvalidated refreshes sidecar UI outside the state lock.
func (c *Sidecars) closingInvalidated() {
	if c.ClosingInvalidated != nil {
		c.ClosingInvalidated()
	}
}

// closingChanged enqueues the current immutable status. Call with c.mu held.
func (c *Sidecars) closingChanged() {
	if c.ClosingChanged != nil {
		c.ClosingChanged(c.statusLocked())
	}
}

// closeAnswered records that the sidecar process answered the closed of surface. When it was not closing that surface and it is not a close that Stop removed from
// the list, it returns the reason of a protocol violation. The reason it could not close is written to the log. Call it outside the lock.
func (c *Sidecars) closeAnswered(process *sidecar, surface string, closed bool, failure *string) string {
	if !closed {
		return "invalid message: closed is not true"
	}
	name := process.name
	c.mu.Lock()
	pending := take(c.closing[name], surface)
	if len(c.closing[name]) == 0 {
		delete(c.closing, name)
	}
	stopped := !pending && take(process.stopClosing, surface)
	// The failure is written before the status change, so a reader of the log after that status finds it.
	if failure != nil && (pending || stopped) {
		LogError("sidecar "+name, fmt.Sprintf("close %s: %s", surface, *failure))
	}
	if pending {
		c.closingChanged()
	}
	c.mu.Unlock()
	if !pending && !stopped {
		return "unexpected close answer for " + surface
	}
	if pending {
		c.closingInvalidated()
	}
	return ""
}

// take lowers the count of key in counts by one and returns true when it did; a key whose count reaches 0 is removed.
func take(counts map[string]int, key string) bool {
	if counts[key] == 0 {
		return false
	}
	counts[key]--
	if counts[key] == 0 {
		delete(counts, key)
	}
	return true
}

// forgetClosing deletes the closes that the sidecar name did not answer for an ended process or a lost connection. Call it while holding c.mu;
// it returns true when it deleted something.
func (c *Sidecars) forgetClosing(name string) bool {
	if len(c.closing[name]) == 0 {
		return false
	}
	delete(c.closing, name)
	return true
}

// CloseOwner notifies the sidecars of all surfaces of the owner window. Call it when the window closes. A window close keeps
// the sessions of its layout surfaces in a persistent service, which the restored owner reattaches, and closes the sessions in
// the sidecars on standard input and output (docs/spec/persistent-services.md#closing-and-recovery).
func (c *Sidecars) CloseOwner(owner SidecarOwner) {
	c.mu.Lock()
	surfaces := make([]string, 0)
	for surface, current := range c.owners {
		if current == owner {
			surfaces = append(surfaces, surface)
		}
	}
	c.mu.Unlock()
	for _, surface := range surfaces {
		c.NativeViewRemoved(surface)
	}
}

// Stop ends all sidecars at the exit of the application: it closes the input of each sidecar on standard input and output,
// sends the terminate signal to its process group and waits for its exit, which no time limit ends, and it ends the connection
// of each persistent service without close-owner and shutdown, so the service keeps its sessions for the application that
// starts next (docs/spec/sidecars.md#declaration-and-startup, docs/spec/persistent-services.md#service-transport).
func (c *Sidecars) Stop() {
	c.stopProcesses(c.stopRunning(), true, nil)
	c.awaitStarts()
}

// awaitStarts waits for the end of each start that began before the stop, such as the revival of a lost persistent connection
// on a read goroutine: such a start registers nothing and stops the process that it started on its own goroutine, so the stop
// returns after that process stopped. It writes `sidecar <name>: the stop waits for its start` for each start
// (docs/spec/sidecars.md#declaration-and-startup).
func (c *Sidecars) awaitStarts() {
	c.mu.Lock()
	waits := maps.Clone(c.starting)
	c.mu.Unlock()
	for name, done := range waits {
		LogInfo("sidecar "+name, "the stop waits for its start")
		<-done
	}
}

// quitStop is the quit stop: the processes that it stops and whether it ended.
type quitStop struct {
	processes []*sidecar
	ended     bool
}

// QuitStop is the stop of the sidecars that the quit runs before the application exits, and it answers whether the
// application exits now (docs/spec/hosts.md#process-lifecycle). The first call begins the stop and answers true only when
// nothing is left to wait for; otherwise ended runs on a goroutine of its own when the last process exited and the connection of
// each persistent service ended, and the caller asks for the quit again. A call while the stop runs is a second quit: it
// force-kills the process group of each sidecar on standard input and output that has not exited and answers false. A call
// after the end answers true.
func (c *Sidecars) QuitStop(ended func()) bool {
	c.mu.Lock()
	state := c.quitStop
	if state != nil {
		processes, done := state.processes, state.ended
		c.mu.Unlock()
		if done {
			return true
		}
		c.killQuitStop(processes)
		return false
	}
	state = &quitStop{}
	c.quitStop = state
	c.mu.Unlock()
	processes := c.stopRunning()
	c.mu.Lock()
	if len(processes) == 0 && len(c.starting) == 0 {
		state.ended = true
		c.mu.Unlock()
		return true
	}
	state.processes = processes
	c.mu.Unlock()
	// The quit stop ends after the exit of each process that it stops and after the end of each start that began before it
	// (docs/spec/sidecars.md#declaration-and-startup).
	finish := func() {
		c.awaitStarts()
		c.mu.Lock()
		state.ended = true
		c.mu.Unlock()
		ended()
	}
	if len(processes) == 0 {
		routine.Go("sidecar-quit-starts", finish)
		return false
	}
	c.stopProcesses(processes, true, finish)
	return false
}

// QuitStopEnded reports whether the quit stop ended, after which the application exits.
func (c *Sidecars) QuitStopEnded() bool {
	c.mu.Lock()
	defer c.mu.Unlock()
	return c.quitStop != nil && c.quitStop.ended
}

// killQuitStop is the second quit: it force-kills the process group of each sidecar on standard input and output of the quit
// stop that has not exited, which ends the waits of the stop (docs/spec/hosts.md#process-lifecycle). The stop ends the connection
// of each persistent service at once, so the second quit finds none.
func (c *Sidecars) killQuitStop(processes []*sidecar) {
	current, platformErr := platform.Current()
	for _, process := range processes {
		if process.persistent {
			continue
		}
		select {
		case <-process.exited:
			continue
		default:
		}
		pid := process.cmd.Process.Pid
		process.killed.Store(true)
		LogInfo("sidecar "+process.name, fmt.Sprintf("the second quit kills process %d", pid))
		if platformErr != nil {
			LogError("sidecar "+process.name, fmt.Sprintf("second quit: %v", platformErr))
			continue
		}
		if err := process.exit.signalGroup(func() error { return current.EndProcessGroup(pid) }); err != nil {
			LogError("sidecar "+process.name, fmt.Sprintf("second quit: %v", err))
		}
	}
}

// stopRunning marks the sidecars stopped, ends the waits of the starts and removes the running sidecars from the running
// list, and returns them for the stop of their processes.
func (c *Sidecars) stopRunning() []*sidecar {
	// The stop refuses each image present that waits for the main thread, which may be the thread that runs this stop, so no
	// read goroutine of a sidecar waits for it (docs/spec/sidecars.md#declaration-and-startup).
	c.presents.refuse()
	c.mu.Lock()
	// A Sidecars value that NewSidecars did not build has no stop signal and no start that waits for it.
	if !c.stopped && c.stopSignal != nil {
		close(c.stopSignal)
	}
	c.stopped = true
	// A start that ends after this registers nothing and stops its own process, and the stop of the exit waits for it
	// (docs/spec/sidecars.md#declaration-and-startup).
	// A send to outbox happens inside the lock and only to a sidecar in the running list. It is removed from the list before the channel is closed,
	// so the surface close of a window that closes during the termination sends nothing. A sidecar on standard input and output ends, so it does not reply
	// to the close. A persistent service replies to a close sent before the stop ahead of the close-owner reply, so that surface is kept until the reply or the end of
	// the connection (docs/spec/sidecars.md#messages).
	before := c.statusLocked()
	processes := make([]*sidecar, 0, len(c.running))
	forgot := false
	for name, process := range c.running {
		processes = append(processes, process)
		forgot = c.detach(name, process) || forgot
	}
	changed := forgot || !reflect.DeepEqual(before, c.statusLocked())
	if changed {
		c.closingChanged()
	}
	c.mu.Unlock()
	c.failImageDetaches("")
	if changed {
		c.closingInvalidated()
	}
	return processes
}

// detach removes a process that stops from the running list. A standard input and output sidecar ends, so its
// unanswered closes move to stopClosing. It is called with c.mu held and returns true when closing changed.
func (c *Sidecars) detach(name string, process *sidecar) bool {
	delete(c.running, name)
	if process.persistent {
		return false
	}
	process.stopClosing = c.closing[name]
	return c.forgetClosing(name)
}

// stopProcesses stops processes, which are out of the running list, by the stop rules (docs/spec/sidecars.md#declaration-and-startup):
// each sidecar on standard input and output gets the end of its input and the terminate signal to its process group, and the
// end of its stop is its exit; each persistent service loses its connection. The stop of the quit waits for each exit; any other
// stop returns at once and leaves each wait to its own goroutine, which writes the exit when it comes. With ended the stop of the
// quit returns at once too, and ended runs on a goroutine of its own after the last of those waits.
func (c *Sidecars) stopProcesses(processes []*sidecar, quit bool, ended func()) {
	current, platformErr := platform.Current()
	// Closes the channels of all sidecars to send an EOF signal.
	// The write goroutine detects the closed channel and closes stdin.
	for _, process := range processes {
		if process.persistent {
			continue
		}
		close(process.outbox)
		process.terminated.Store(true)
		if platformErr != nil {
			LogError("sidecar "+process.name, fmt.Sprintf("terminate: %v", platformErr))
			continue
		}
		pid := process.cmd.Process.Pid
		if err := process.exit.signalGroup(func() error { return current.TerminateProcessGroup(pid) }); err != nil {
			LogError("sidecar "+process.name, fmt.Sprintf("terminate: %v", err))
		}
	}
	var wg sync.WaitGroup
	for _, process := range processes {
		wg.Add(1)
		p := process
		if quit && !p.persistent {
			LogInfo("sidecar "+p.name, fmt.Sprintf("the quit waits for the exit of process %d", p.cmd.Process.Pid))
		}
		routine.Go("sidecar-close", func() {
			defer wg.Done()
			if p.persistent {
				// The stop ends the connection and sends no close-owner and no shutdown, so the service keeps its sessions
				// (docs/spec/persistent-services.md#service-transport).
				// The stop ends when the read goroutine handled the end of the connection: it removes the service from the
				// sampled processes and records host.sidecar.disconnect before it closes exited.
				if p.ownerMutex.TryLock() {
					if !p.transportClosed {
						p.closeTransport()
					}
					p.ownerMutex.Unlock()
					<-p.exited
					return
				}
				// A replacement closes the owner and holds the owner mutex: the end of the connection fails its waits, and the
				// replacement closes the transport.
				if err := p.conn.Close(); err != nil {
					LogError("sidecar "+p.name, fmt.Sprintf("stop: %v", err))
				}
				<-p.exited
				return
			}
			// The read goroutine closes exited after the exit of the process ended its output.
			<-p.exited
			// The exit by the terminate signal of the stop is the stop itself, and an exit caused by a violation is not reported
			// (docs/spec/sidecars.md#declaration-and-startup).
			switch {
			case p.violated:
			case p.killed.Load():
			case p.waitErr == nil && p.state.Success():
			case p.waitErr == nil && platformErr == nil && current.ExitedByTermination(p.state):
			default:
				LogError("sidecar "+p.name, "exited while stopping: "+exitStatus(p.state, p.waitErr))
			}
		})
	}
	switch {
	case ended != nil:
		routine.Go("sidecar-quit-stop", func() {
			wg.Wait()
			ended()
		})
	case quit:
		wg.Wait()
	}
}

// RetainedSurface is a surface sent with retain and the project root that opened that surface.
type RetainedSurface struct {
	Surface string `json:"surface"`
	Root    string `json:"root"`
	// Plugin is the plugin of the tab or the section: only a plugin that lists a sidecar opens a session in its service.
	Plugin string `json:"plugin"`
}

// retainKept is one surface of the retain request that the service reads.
type retainKept struct {
	Surface string `json:"surface"`
	Root    string `json:"root"`
}

// serviceWindow returns the window that the id of a service surface, service/<window>/<plugin>, names, and false for any other surface
// (docs/spec/plugins.md#services).
func serviceWindow(surface string) (string, bool) {
	parts := strings.Split(surface, "/")
	if len(parts) != 3 || parts[0] != "service" || parts[1] == "" || parts[2] == "" {
		return "", false
	}
	return parts[1], true
}

// openWindows returns the test of the service surfaces whose window is open. It reads WindowOpen before the caller takes c.mu, because
// the host answers it under its own lock.
func (c *Sidecars) openWindows() func(surface string) bool {
	open := map[string]bool{}
	return func(surface string) bool {
		window, service := serviceWindow(surface)
		if !service || c.WindowOpen == nil {
			return false
		}
		known, read := open[window]
		if !read {
			known = c.WindowOpen(window)
			open[window] = known
		}
		return known
	}
}

// liveServices returns the open service surfaces of the records, read before c.mu is taken: the surfaces that sent and the surfaces
// that a sessions answer listed, each kept when its window is open.
func (c *Sidecars) liveServices() map[string]bool {
	c.mu.Lock()
	candidates := map[string]bool{}
	for surface := range c.roots {
		candidates[surface] = true
	}
	for surface := range c.owners {
		candidates[surface] = true
	}
	for _, surfaces := range c.serviceRoots {
		for surface := range surfaces {
			candidates[surface] = true
		}
	}
	c.mu.Unlock()
	open := c.openWindows()
	live := map[string]bool{}
	for surface := range candidates {
		if open(surface) {
			live[surface] = true
		}
	}
	return live
}

// retainLayoutOwners records an authoritative snapshot of the layouts, with the plugin of each surface, and removes the layout owners
// that it omits. A service surface of an open window is in no layout and keeps its records, and the recorded roots of a service
// surface whose window is not open are removed (docs/spec/plugins.md#services). The caller holds c.mu.
func (c *Sidecars) retainLayoutOwners(listed map[string]string, services map[string]bool) bool {
	before := c.statusLocked()
	c.layout = listed
	for surface := range c.roots {
		if _, held := listed[surface]; held || services[surface] {
			continue
		}
		delete(c.roots, surface)
		delete(c.owners, surface)
		delete(c.persistentSurfaces, surface)
	}
	for surface := range c.owners {
		if _, held := listed[surface]; !held && !services[surface] {
			delete(c.owners, surface)
		}
	}
	for name, surfaces := range c.serviceRoots {
		for surface := range surfaces {
			if !services[surface] {
				delete(surfaces, surface)
			}
		}
		if len(surfaces) == 0 {
			delete(c.serviceRoots, name)
		}
	}
	changed := !reflect.DeepEqual(before, c.statusLocked())
	if changed {
		c.closingChanged()
	}
	return changed
}

// Retain closes, in each persistent service, the sessions of this application that are not in surfaces, and returns the number of closed sessions.
// It removes previously known omitted layout surfaces before starting the service; a session newly accepted while preparing the retain request is
// included in that request. When the service is not running and there is no endpoint, there are no sessions, so it skips the service.
func (c *Sidecars) Retain(surfaces []RetainedSurface) (int, error) {
	if surfaces == nil {
		return 0, errors.New("retain requires a surfaces list")
	}
	listed := make(map[string]string, len(surfaces))
	for _, item := range surfaces {
		if item.Surface == "" || item.Root == "" || item.Plugin == "" {
			return 0, fmt.Errorf("retain surface entry is invalid: %+v", item)
		}
		listed[item.Surface] = item.Plugin
	}
	// The supplied list is the complete set of layout surface sessions, and the services of the open windows are kept beside it. Retire
	// stale owners before building each service's keep list.
	services := c.liveServices()
	c.mu.Lock()
	changed := c.retainLayoutOwners(listed, services)
	c.mu.Unlock()
	if changed {
		c.closingInvalidated()
	}
	c.declarations.RLock()
	names := make([]string, 0, len(c.persistent))
	for name, persistent := range c.persistent {
		if persistent {
			names = append(names, name)
		}
	}
	c.declarations.RUnlock()
	total := 0
	for _, name := range names {
		request := fmt.Sprintf("%d", atomic.AddUint64(&c.nextRequest, 1))
		waiter := make(chan error, 1)
		c.mu.Lock()
		if c.stopped {
			c.mu.Unlock()
			return total, errors.New("sidecars are stopped")
		}
		if _, running := c.running[name]; !running {
			program, _, ok := c.declaration(name)
			if !ok {
				c.mu.Unlock()
				return total, fmt.Errorf("sidecar %s is not declared by any plugin", name)
			}
			endpoint := filepath.Join(c.configDir, "services", filepath.Base(program), "endpoint.json")
			if _, err := os.Stat(endpoint); errors.Is(err, os.ErrNotExist) {
				c.mu.Unlock()
				continue
			} else if err != nil {
				c.mu.Unlock()
				return total, fmt.Errorf("sidecar %s: read endpoint: %w", name, err)
			}
		}
		if _, _, err := c.process(name, nil); err != nil {
			c.mu.Unlock()
			return total, err
		}
		c.mu.Unlock()
		if c.RetainSending != nil {
			c.RetainSending(name)
		}
		// A send to outbox happens inside the lock and only to a sidecar in the running list. Stop may have closed that outbox while the service was being prepared,
		// so it checks again and sends without blocking.
		c.mu.Lock()
		if c.stopped {
			c.mu.Unlock()
			return total, errors.New("sidecars are stopped")
		}
		process, ok := c.running[name]
		if !ok {
			c.mu.Unlock()
			return total, fmt.Errorf("sidecar %s is not running", name)
		}
		// The keep list is built here, after the service started, so a session first sent during the start is kept (F229-7).
		// Starts from a non-nil slice so that an empty list is also sent as a JSON array.
		// The service holds surfaces and roots, and the plugin of a surface stays in the host.
		keep := make([]retainKept, 0, len(surfaces)+len(c.roots))
		for _, item := range surfaces {
			keep = append(keep, retainKept{Surface: item.Surface, Root: item.Root})
		}
		for surface, root := range c.roots {
			if _, held := listed[surface]; held {
				continue
			}
			keep = append(keep, retainKept{Surface: surface, Root: root})
		}
		// A session that a service of an open window opened under another root, before this process or before a project change of a
		// page that started again, is kept under the root that the sessions answer of the service listed.
		for _, surface := range slices.Sorted(maps.Keys(c.serviceRoots[name])) {
			for _, root := range slices.Sorted(maps.Keys(c.serviceRoots[name][surface])) {
				if !services[surface] || c.roots[surface] == root {
					continue
				}
				keep = append(keep, retainKept{Surface: surface, Root: root})
			}
		}
		for _, item := range keep {
			if item.Surface == "" || item.Root == "" {
				c.mu.Unlock()
				return total, fmt.Errorf("retain surface entry is invalid: %+v", item)
			}
		}
		line, err := json.Marshal(map[string]any{"operation": "retain", "request": request, "surfaces": keep})
		if err != nil {
			c.mu.Unlock()
			return total, err
		}
		line = append(line, '\n')
		process.closeWaiters[request] = waiter
		select {
		case process.outbox <- queue(line, c.now()):
		default:
			delete(process.closeWaiters, request)
			c.mu.Unlock()
			return total, fmt.Errorf("sidecar %s is not keeping up", name)
		}
		c.mu.Unlock()
		// The retain ends by its answer or by the end of its connection, which fails each waiting request; no time limit ends it
		// (docs/spec/persistent-services.md#service-transport).
		if err := <-waiter; err != nil {
			if errors.Is(err, errServiceDisconnected) {
				return total, fmt.Errorf("sidecar %s: retain: the service connection ended before the answer", name)
			}
			return total, fmt.Errorf("sidecar %s: retain: %w", name, err)
		}
		c.mu.Lock()
		total += process.retained[request]
		delete(process.retained, request)
		c.mu.Unlock()
	}
	// The list may leave an outdated service without a surface.
	c.replaceIdle()
	return total, nil
}

func (c *Sidecars) closePersistentOwner(process *sidecar, ctx context.Context) error {
	process.ownerMutex.Lock()
	defer process.ownerMutex.Unlock()
	if process.transportClosed {
		// Another caller closed the owner and the transport.
		return nil
	}
	return c.closeOwnerAndShutdown(process, ctx)
}

// closeOwnerAndShutdown sends close-owner and shutdown, waits for each answer and closes the transport. It is called with
// process.ownerMutex held.
func (c *Sidecars) closeOwnerAndShutdown(process *sidecar, ctx context.Context) error {
	request := fmt.Sprintf("%d", atomic.AddUint64(&c.nextRequest, 1))
	waiter := make(chan error, 1)
	defer func() {
		c.mu.Lock()
		delete(process.closeWaiters, request)
		c.mu.Unlock()
	}()
	if !c.registerCloseWaiter(process, request, waiter) {
		process.closeTransport()
		return errServiceDisconnected
	}
	line, err := json.Marshal(map[string]string{"operation": "close-owner", "request": request})
	if err != nil {
		return err
	}
	line = append(line, '\n')
	if err := c.queueClose(process, ctx, "close-owner", line); err != nil {
		return err
	}
	select {
	case err := <-waiter:
		if err != nil {
			process.closeTransport()
			return err
		}
		shutdown := fmt.Sprintf("%d", atomic.AddUint64(&c.nextRequest, 1))
		shutdownWaiter := make(chan error, 1)
		if !c.registerCloseWaiter(process, shutdown, shutdownWaiter) {
			process.closeTransport()
			return errServiceDisconnected
		}
		shutdownLine, marshalErr := json.Marshal(map[string]string{"operation": "shutdown", "request": shutdown})
		if marshalErr != nil {
			return marshalErr
		}
		shutdownLine = append(shutdownLine, '\n')
		if err := c.queueClose(process, ctx, "shutdown", shutdownLine); err != nil {
			return err
		}
		select {
		case shutdownErr := <-shutdownWaiter:
			process.closeTransport()
			return shutdownErr
		case <-ctx.Done():
			process.closeTransport()
			return ctx.Err()
		}
	case <-ctx.Done():
		process.closeTransport()
		return ctx.Err()
	}
}

// registerCloseWaiter registers waiter for the answer to request unless the reader of the connection already failed the
// waiting closes at its end, which no later answer follows.
func (c *Sidecars) registerCloseWaiter(process *sidecar, request string, waiter chan error) bool {
	c.mu.Lock()
	defer c.mu.Unlock()
	if process.readEnded {
		return false
	}
	process.closeWaiters[request] = waiter
	return true
}

// queueClose queues the close-owner or shutdown line of operation of a replacement, which waits for room until the connection ends
// or the sidecars stop, which end the connection too (docs/spec/persistent-services.md#updates). Every caller that closes the
// transport holds process.ownerMutex, as the caller of queueClose does, so the outbox stays open while it waits.
func (c *Sidecars) queueClose(process *sidecar, ctx context.Context, operation string, line []byte) error {
	select {
	case process.outbox <- queue(line, c.now()):
		return nil
	case <-process.exited:
		process.closeTransport()
		return fmt.Errorf("sidecar %s: %s: the connection ended before the queue had room", process.name, operation)
	case <-c.stopSignal:
		process.closeTransport()
		return errors.New("sidecars are stopped")
	case <-ctx.Done():
		process.closeTransport()
		return ctx.Err()
	}
}

// process returns the running sidecar, and when there is none, starts and registers it. It is called holding c.mu and returns holding it. The start
// waits for the process launch and for the connection and the authentication of a persistent service, so it happens with the lock released. Meanwhile the requests of other sidecars
// do not wait, and the requests of the same sidecar wait for that start to end. started tells whether this call started it. lost is the revival
// of a lost persistent connection that runs this start, nil for a send or a retain. While the restart limit stops the sidecar, it starts nothing;
// a counted start failure of a persistent service can stop it (docs/spec/persistent-services.md#service-transport).
func (c *Sidecars) process(name string, lost *revival) (process *sidecar, started bool, err error) {
	return c.processContext(context.Background(), name, lost, false)
}

// The caller owns c.mu. Cancellation stops only this waiter, never a shared launch. attach connects only to a live persistent
// service: it starts no executable, which the error errNoLiveService reports, and neither the restart limit nor a running
// plugin operation holds it. Any other start of a persistent service waits for the end of a running plugin operation.
func (c *Sidecars) processContext(ctx context.Context, name string, lost *revival, attach bool) (process *sidecar, started bool, err error) {
	for {
		if err := ctx.Err(); err != nil {
			return nil, false, err
		}
		if process, ok := c.running[name]; ok {
			return process, false, nil
		}
		if c.stopped {
			return nil, false, errors.New("sidecars are stopped")
		}
		if operation := c.operation; operation != nil && !attach && c.IsPersistent(name) {
			c.mu.Unlock()
			LogInfo("sidecar "+name, "the start waits for the end of the plugin operation")
			select {
			case <-operation:
			case <-c.stopSignal:
			case <-ctx.Done():
				c.mu.Lock()
				return nil, false, ctx.Err()
			}
			c.mu.Lock()
			continue
		}
		wait, ok := c.starting[name]
		if !ok {
			break
		}
		c.mu.Unlock()
		select {
		case <-wait:
		case <-ctx.Done():
			c.mu.Lock()
			return nil, false, ctx.Err()
		}
		c.mu.Lock()
	}
	if !attach && c.restartStopped(name) {
		return nil, false, fmt.Errorf("sidecar %s: restart limit", name)
	}
	done := make(chan struct{})
	c.starting[name] = done
	c.mu.Unlock()
	process, err = c.launch(name, lost, attach)
	c.mu.Lock()
	if failure := (serviceStartFailure{}); errors.As(err, &failure) {
		c.countServiceFailure(name, lost)
	}
	if err != nil {
		delete(c.starting, name)
		close(done)
		return nil, false, err
	}
	// The stop read the running list without waiting for this start, so a start that ends after the stop registers nothing and
	// stops its own process by the stop rules; the start ends after that stop, so the stop of the exit, which waits for the starts
	// that began before it, returns after it (docs/spec/sidecars.md#declaration-and-startup).
	if c.stopped {
		c.mu.Unlock()
		process.begin()
		c.stopProcesses([]*sidecar{process}, true, nil)
		c.mu.Lock()
		delete(c.starting, name)
		close(done)
		return nil, false, errors.New("sidecars are stopped")
	}
	c.declarations.RLock()
	process.plugins = slices.Clone(c.dependents[name])
	c.declarations.RUnlock()
	c.running[name] = process
	delete(c.starting, name)
	close(done)
	process.begin()
	return process, true, nil
}

// launch starts the sidecar name; lost is the revival that runs the start of a persistent service, or nil, and attach connects only to a
// live persistent service. Call it without the lock; it does not register.
func (c *Sidecars) launch(name string, lost *revival, attach bool) (*sidecar, error) {
	program, persistent, ok := c.declaration(name)
	if !ok {
		return nil, c.undeclared(name)
	}
	if persistent {
		return c.processPersistent(name, program, lost, attach)
	}
	if attach {
		return nil, errNoLiveService
	}
	// A host with a configuration directory has the folder `logs`, where a sidecar writes its event file (docs/spec/sidecars.md#log).
	arguments := []string{}
	if c.configDir != "" {
		arguments = append(arguments, "--log-dir", filepath.Join(c.configDir, "logs"))
	}
	current, err := platform.Current()
	if err != nil {
		return nil, fmt.Errorf("sidecar %s: %w", name, err)
	}
	// The file of the declared path is the file of the system (docs/spec/sidecars.md#executable-file).
	system, err := sokplatform.Current()
	if err != nil {
		return nil, fmt.Errorf("sidecar %s: %w", name, err)
	}
	cmd := exec.Command(system.ProgramFile(program), arguments...)
	if cmd.Env, err = c.environment(); err != nil {
		return nil, fmt.Errorf("sidecar %s: %w", name, err)
	}
	// The sidecar leads a process group of its own, which the host ends when the sidecar exits
	// (docs/spec/sidecars.md#declaration-and-startup).
	if err := current.NewProcessGroup(cmd); err != nil {
		return nil, fmt.Errorf("sidecar %s: %w", name, err)
	}
	stdin, err := cmd.StdinPipe()
	if err != nil {
		return nil, err
	}
	// The host holds the read ends of the outputs, so the exit of the sidecar ends their reads although another process keeps
	// their write ends open.
	stdout, stdoutWrite, err := os.Pipe()
	if err != nil {
		stdin.Close()
		return nil, err
	}
	stderr, stderrWrite, err := os.Pipe()
	if err != nil {
		stdin.Close()
		stdout.Close()
		stdoutWrite.Close()
		return nil, err
	}
	cmd.Stdout, cmd.Stderr = stdoutWrite, stderrWrite
	spawnedAt := time.Now()
	started := cmd.Start()
	// The sidecar holds the write ends now; the host keeps none.
	stdoutWrite.Close()
	stderrWrite.Close()
	if started != nil {
		stdin.Close()
		stdout.Close()
		stderr.Close()
		return nil, fmt.Errorf("sidecar %s: %w", name, started)
	}
	if err := current.JoinProcessGroup(cmd); err != nil {
		// The join ended the process that it could not place, which the wait reaps.
		stdin.Close()
		stdout.Close()
		stderr.Close()
		if waitErr := cmd.Wait(); waitErr != nil {
			var exit *exec.ExitError
			if !errors.As(waitErr, &exit) {
				err = errors.Join(err, fmt.Errorf("wait: %w", waitErr))
			}
		}
		return nil, fmt.Errorf("sidecar %s: %w", name, err)
	}
	// The process supplies the transfer images of its image envelopes (docs/spec/native-surfaces.md#image-frames-on-windows).
	supplier, err := current.ChildImageSupplier(cmd.Process.Pid)
	if err != nil {
		stdin.Close()
		stdout.Close()
		stderr.Close()
		if endErr := current.EndProcessGroup(cmd.Process.Pid); endErr != nil {
			err = errors.Join(err, fmt.Errorf("end: %w", endErr))
		}
		if waitErr := cmd.Wait(); waitErr != nil {
			var exit *exec.ExitError
			if !errors.As(waitErr, &exit) {
				err = errors.Join(err, fmt.Errorf("wait: %w", waitErr))
			}
		}
		return nil, fmt.Errorf("sidecar %s: %w", name, err)
	}
	EmitHost(LevelInfo, "host.sidecar.start", map[string]any{"name": name, "pid": cmd.Process.Pid})
	PerformanceProcessAdd("sidecar", name, cmd.Process.Pid)
	process := &sidecar{
		name: name, cmd: cmd, stdin: stdin, spawnedAt: spawnedAt, imageSupplier: supplier,
		outbox:       make(chan queuedLine, 256),
		exited:       make(chan struct{}),
		waited:       make(chan struct{}),
		stderrEnded:  make(chan struct{}),
		closeWaiters: make(map[string]chan error),
		surfaces:     make(map[string]bool),
	}
	stdoutOutput, stderrOutput := &exitPipe{file: stdout}, &exitPipe{file: stderr}
	// The end of the sidecar is the exit of its process, which the wait reports: the host then ends its process group, reaps the
	// process and ends the reads of both outputs (docs/spec/sidecars.md#declaration-and-startup).
	routine.Go("sidecar-wait", func() {
		pid := cmd.Process.Pid
		process.state, process.waitErr = process.exit.endAndReap(cmd.Process, current.WaitProcessExit,
			func() error { return current.EndProcessGroup(pid) }, func(err error) { LogError("sidecar "+name, err) })
		close(process.waited)
		for _, output := range []*exitPipe{stdoutOutput, stderrOutput} {
			if err := output.end(); err != nil {
				LogError("sidecar "+name, fmt.Sprintf("end output: %v", err))
			}
		}
	})
	// The host reads the standard error line by line and writes each line as a record (docs/spec/sidecars.md#log).
	routine.Go("sidecar-stderr", func() {
		defer close(process.stderrEnded)
		records := &recordWriter{layer: "sidecar", where: name}
		if _, err := io.Copy(records, exitOutput{file: stderr, platform: current}); err != nil {
			LogError("sidecar "+name, fmt.Sprintf("read error output: %v", err))
		}
		records.Flush()
		if err := stderrOutput.Close(); err != nil {
			LogError("sidecar "+name, fmt.Sprintf("close error output: %v", err))
		}
	})
	process.begin = func() {
		routine.Go("sidecar-write", func() { c.write(process) }) // write goroutine: reads from the outbox channel and writes to stdin.
		// read goroutine: reads from stdout and passes events.
		routine.Go("sidecar-read", func() {
			c.read(process, exitOutput{file: stdout, platform: current}, stdoutOutput)
			closeImageSupplier(process)
		})
	}
	return process, nil
}

// exitPipe is an output pipe of a sidecar that the exit of the sidecar ends and its reader closes. The lock orders the two,
// so the end never reaches a closed pipe and an end after the close ends nothing more.
type exitPipe struct {
	file   *os.File
	mu     sync.Mutex
	closed bool
}

// end makes the reads of the output take what the pipe holds and end (exitOutput).
func (o *exitPipe) end() error {
	o.mu.Lock()
	defer o.mu.Unlock()
	if o.closed {
		return nil
	}
	return o.file.SetReadDeadline(time.Now())
}

// Close closes the read end of the output after its reads.
func (o *exitPipe) Close() error {
	o.mu.Lock()
	defer o.mu.Unlock()
	o.closed = true
	return o.file.Close()
}

// exitOutput reads an output pipe of a sidecar until the exit of the sidecar ends it: the wait sets a past read deadline, and the
// read then takes what the pipe holds at that moment and ends (docs/spec/sidecars.md#declaration-and-startup).
type exitOutput struct {
	file     *os.File
	platform platform.Platform
}

func (o exitOutput) Read(buffer []byte) (int, error) {
	n, err := o.file.Read(buffer)
	if !errors.Is(err, os.ErrDeadlineExceeded) {
		return n, err
	}
	if n > 0 {
		return n, nil
	}
	if err := o.file.SetReadDeadline(time.Time{}); err != nil {
		return 0, err
	}
	// The exit is set again so that each later read also takes only what the pipe holds.
	n, err = o.platform.ReadAvailable(o.file, buffer)
	if deadline := o.file.SetReadDeadline(time.Now()); deadline != nil {
		return n, deadline
	}
	return n, err
}

type persistentEndpoint struct {
	Protocol uint64 `json:"protocol"`
	PID      int    `json:"pid"`
	Socket   string `json:"socket"`
	Token    string `json:"token"`
}

// serviceEndpointLine reads the first line that a newly started service prints to stdout. The read ends by the line, by the end of
// stdout, which the exit of the service brings, or by stop: then it ends the service with the terminate signal, reaps it and
// returns stopped (docs/spec/persistent-services.md#service-transport).
func serviceEndpointLine(cmd *exec.Cmd, stdout io.Reader, stop <-chan struct{}) (line []byte, stopped bool, err error) {
	type result struct {
		line []byte
		err  error
	}
	read := make(chan result, 1)
	routine.Go("sidecar-read-line", func() {
		line, err := bufio.NewReader(stdout).ReadBytes('\n')
		read <- result{line, err}
	})
	select {
	case got := <-read:
		return got.line, false, got.err
	case <-stop:
	}
	// The service leads its own session, so its process group is its pid.
	current, err := platform.Current()
	if err != nil {
		return nil, true, fmt.Errorf("ending the service failed: %w", err)
	}
	if err := current.TerminateProcessGroup(cmd.Process.Pid); err != nil {
		return nil, true, fmt.Errorf("ending the service failed: %w", err)
	}
	// Wait closes stdout after the exit, which also ends the read goroutine.
	var exit *exec.ExitError
	waitErr := cmd.Wait()
	<-read
	if waitErr != nil && !errors.As(waitErr, &exit) {
		return nil, true, fmt.Errorf("reaping the service failed: %w", waitErr)
	}
	return nil, true, nil
}

// SetEnvironment sets the base of the environment of every sidecar that starts after the call
// (docs/spec/sidecars.md#processes-of-a-surface).
func (c *Sidecars) SetEnvironment(source func() (map[string]string, error)) {
	c.declarations.Lock()
	c.environmentSource = source
	c.declarations.Unlock()
}

// environment is the environment of a sidecar: the base, the environment of the login shell, with SOKSAK_CONFIG_DIR set to the
// configuration directory, whatever value the base holds, and with the folder of sok first on
// PATH and in no other entry; a host without a configuration directory starts its sidecars without SOKSAK_CONFIG_DIR
// (docs/spec/sidecars.md#processes-of-a-surface). Without a source, which only a channel of a test has, the base is the
// environment of the test process.
func (c *Sidecars) environment() ([]string, error) {
	c.declarations.RLock()
	source := c.environmentSource
	c.declarations.RUnlock()
	base := os.Environ()
	if source != nil {
		variables, err := source()
		if err != nil {
			return nil, err
		}
		base = make([]string, 0, len(variables))
		for name, value := range variables {
			base = append(base, name+"="+value)
		}
	}
	environment := []string{}
	path := c.sokFolder
	for _, entry := range base {
		name, value, _ := strings.Cut(entry, "=") // silent: an entry of the environment has the form name=value.
		switch name {
		case sok.ConfigDirVariable:
		case "PATH":
			for _, folder := range filepath.SplitList(value) {
				if folder != c.sokFolder {
					path += string(filepath.ListSeparator) + folder
				}
			}
		default:
			environment = append(environment, entry)
		}
	}
	environment = append(environment, "PATH="+path)
	if c.configDir != "" {
		environment = append(environment, sok.ConfigDirVariable+"="+c.configDir)
	}
	return environment, nil
}

// readEndpointFile reads the endpoint file at path and its modification time through one descriptor, so the time is the time of
// the content that it read (docs/spec/persistent-services.md#endpoint-publisher).
func readEndpointFile(path string) ([]byte, time.Time, error) {
	file, err := os.Open(path)
	if err != nil {
		return nil, time.Time{}, err
	}
	data, err := io.ReadAll(file)
	if err != nil {
		return nil, time.Time{}, errors.Join(err, file.Close())
	}
	info, err := file.Stat()
	if err != nil {
		return nil, time.Time{}, errors.Join(err, file.Close())
	}
	return data, info.ModTime(), file.Close()
}

// errNoLiveService is the result of an attach to a sidecar without a live persistent service.
var errNoLiveService = errors.New("no live service")

// processPersistent connects to the persistent service name, and starts it when no live service has an endpoint; with attach it starts
// none and fails with errNoLiveService. lost is the revival that runs it, or nil: a revival that finds no live service counts the end of
// the service process before it spawns, and the restart limit can stop it there (docs/spec/persistent-services.md#service-transport).
func (c *Sidecars) processPersistent(name, program string, lost *revival, attach bool) (*sidecar, error) {
	serviceDir := filepath.Join(c.configDir, "services", filepath.Base(program))
	current, err := platform.Current()
	if err != nil {
		return nil, err
	}
	if err := current.CreatePrivateDirectories(serviceDir); err != nil {
		return nil, fmt.Errorf("sidecar %s: create service directory: %w", name, err)
	}
	if err := current.SecureServiceDirectory(serviceDir); err != nil {
		return nil, fmt.Errorf("sidecar %s: secure service directory: %w", name, err)
	}
	endpointPath := filepath.Join(serviceDir, "endpoint.json")
	var endpoint persistentEndpoint
	var cmd *exec.Cmd
	var spawnedAt time.Time
	if data, published, err := readEndpointFile(endpointPath); err == nil {
		if err := json.Unmarshal(data, &endpoint); err != nil {
			return nil, fmt.Errorf("sidecar %s: invalid endpoint: %w", name, err)
		}
		// The endpoint names the service only while its pid is the process that published it
		// (docs/spec/persistent-services.md#endpoint-publisher).
		inspector, err := sokplatform.Current()
		if err != nil {
			return nil, err
		}
		exists, err := inspector.ServiceProcessExists(endpoint.PID, published)
		if err != nil {
			return nil, err
		}
		if !exists {
			if err := os.Remove(endpointPath); err != nil && !errors.Is(err, os.ErrNotExist) {
				return nil, fmt.Errorf("sidecar %s: remove stale endpoint: %w", name, err)
			}
			// This endpoint was left by a service that ended. Only this record, which was confirmed to be stale, is removed, and
			// the common single creation path is entered.
			return c.processPersistent(name, program, lost, attach)
		}
	} else if errors.Is(err, os.ErrNotExist) {
		if attach {
			return nil, errNoLiveService
		}
		if lost != nil {
			c.mu.Lock()
			stopped := c.countServiceFailure(name, lost)
			c.mu.Unlock()
			if stopped {
				return nil, errRestartLimit
			}
		}
		system, err := sokplatform.Current()
		if err != nil {
			return nil, fmt.Errorf("sidecar %s: %w", name, err)
		}
		cmd = exec.Command(system.ProgramFile(program), "--service-dir", serviceDir, "--log-dir", filepath.Join(c.configDir, "logs"))
		if cmd.Env, err = c.environment(); err != nil {
			return nil, fmt.Errorf("sidecar %s: %w", name, err)
		}
		// A persistent service belongs to the lifetime of the configuration
		// directory and not of this application process. A new session is started so that the recovery service does not
		// end together with the application when it exits abnormally.
		if err := current.NewSession(cmd); err != nil {
			return nil, fmt.Errorf("sidecar %s: new session: %w", name, err)
		}
		cmd.Stdin = nil
		// The service lives longer than this host, so it writes to its own log file and not to the standard error of the host
		// (docs/spec/hosts.md#application-log). There is no endpoint, so no service writes to that file.
		serviceLog, err := OpenLog(ServiceLogPath(c.configDir, program))
		if err != nil {
			return nil, fmt.Errorf("sidecar %s: service log: %w", name, err)
		}
		cmd.Stderr = serviceLog
		stdout, err := cmd.StdoutPipe()
		if err != nil {
			return nil, errors.Join(fmt.Errorf("sidecar %s: service stdout: %w", name, err), serviceLog.Close())
		}
		spawnedAt = time.Now()
		startErr := cmd.Start()
		// The service has a duplicated descriptor, so the file that the host opened is closed.
		if err := errors.Join(startErr, serviceLog.Close()); err != nil {
			return nil, fmt.Errorf("sidecar %s: %w", name, err)
		}
		line, stopped, err := serviceEndpointLine(cmd, stdout, c.stopSignal)
		if stopped {
			if err != nil {
				return nil, fmt.Errorf("sidecars are stopped; sidecar %s: %w", name, err)
			}
			return nil, errors.New("sidecars are stopped")
		}
		// When stdout closes without a line, the service ended before it printed the endpoint.
		if errors.Is(err, io.EOF) && len(line) == 0 {
			return nil, serviceStartFailure{fmt.Sprintf("sidecar %s: service exited before endpoint", name)}
		}
		if err != nil {
			return nil, fmt.Errorf("sidecar %s: service startup: %w", name, err)
		}
		if err := json.Unmarshal(line, &endpoint); err != nil || endpoint.Protocol == 0 {
			var failure struct {
				Error    string              `json:"error"`
				Endpoint *persistentEndpoint `json:"endpoint"`
			}
			if json.Unmarshal(line, &failure) == nil && failure.Error != "" && failure.Endpoint != nil {
				endpoint = *failure.Endpoint
			} else {
				if err == nil {
					err = errors.New("endpoint is incomplete")
				}
				return nil, fmt.Errorf("sidecar %s: service endpoint: %w", name, err)
			}
		}
	} else {
		return nil, fmt.Errorf("sidecar %s: read endpoint: %w", name, err)
	}
	if endpoint.Protocol != 1 {
		return nil, fmt.Errorf("sidecar %s: service protocol %d is not supported", name, endpoint.Protocol)
	}
	if endpoint.PID == 0 || endpoint.Socket == "" || endpoint.Token == "" {
		return nil, fmt.Errorf("sidecar %s: service endpoint is incomplete", name)
	}
	conn, err := current.ConnectService(endpoint.Socket)
	if err != nil {
		return nil, fmt.Errorf("sidecar %s: connect authenticated service: %w", name, err)
	}
	lines, err := NewReceivedLines(conn)
	if err != nil {
		conn.Close()
		return nil, fmt.Errorf("sidecar %s: read the service connection: %w", name, err)
	}
	hello, err := json.Marshal(map[string]any{"operation": "hello", "protocol": 1, "token": endpoint.Token, "client": c.configDir})
	if err != nil {
		conn.Close()
		return nil, fmt.Errorf("sidecar %s: encode hello: %w", name, err)
	}
	hello = append(hello, '\n')
	if _, err := conn.Write(hello); err != nil {
		conn.Close()
		return nil, fmt.Errorf("sidecar %s: hello: %w", name, err)
	}
	// The hello reply ends by the reply, by the end of the connection, or by the stop, which closes the connection; no time limit
	// ends it (docs/spec/persistent-services.md#service-transport).
	answered := make(chan struct{})
	stoppedHello := make(chan bool, 1)
	routine.Go("sidecar-hello-stop", func() {
		select {
		case <-c.stopSignal:
			conn.Close()
			stoppedHello <- true
		case <-answered:
			stoppedHello <- false
		}
	})
	responseLine, responseImage, responseEnd, err := lines.ReadLine(sidecarMessageLimit)
	close(answered)
	if responseImage != nil {
		responseImage.Close()
		err = errors.New("the hello answer came with a transfer image")
	} else if err == nil && responseEnd != LineComplete {
		err = io.ErrUnexpectedEOF
	}
	if err != nil && !errors.Is(err, io.ErrUnexpectedEOF) {
		LogError("sidecar "+name, fmt.Sprintf("hello read: %v", err))
	}
	stopped := <-stoppedHello
	// The goroutine may choose the answer when the stop came first but the goroutine ran only after the answer, so a stop that
	// closed before the read ended decides the start too.
	if !stopped {
		select {
		case <-c.stopSignal:
			conn.Close()
			stopped = true
		default:
		}
	}
	if stopped {
		return nil, errors.New("sidecars are stopped")
	}
	if err != nil {
		conn.Close()
		return nil, serviceStartFailure{fmt.Sprintf("sidecar %s: the service connection ended before the hello answer", name)}
	}
	var response struct {
		Operation string  `json:"operation"`
		Protocol  *uint64 `json:"protocol"`
		Version   *string `json:"version"`
		OK        bool    `json:"ok"`
		Error     string  `json:"error"`
	}
	if err := json.Unmarshal(responseLine, &response); err != nil || response.Operation != "hello" {
		conn.Close()
		return nil, fmt.Errorf("sidecar %s: authentication handshake failed: invalid hello response", name)
	}
	if !response.OK {
		conn.Close()
		if response.Error == "" {
			response.Error = "authentication failed"
		}
		return nil, fmt.Errorf("sidecar %s: authentication handshake failed: %s", name, response.Error)
	}
	if response.Protocol == nil || *response.Protocol != 1 {
		conn.Close()
		return nil, fmt.Errorf("sidecar %s: service protocol mismatch in hello response", name)
	}
	// The service supplies the transfer images of its image envelopes (docs/spec/native-surfaces.md#image-frames-on-windows).
	supplier, err := current.ServiceImageSupplier(conn)
	if err != nil {
		conn.Close()
		return nil, fmt.Errorf("sidecar %s: %w", name, err)
	}
	EmitHost(LevelInfo, "host.sidecar.connect", map[string]any{"name": name, "pid": endpoint.PID, "spawned": cmd != nil})
	c.recordOutdatedConnection(name, response.Version)
	PerformanceProcessAdd("sidecar", name, endpoint.PID)
	process := &sidecar{
		name: name, cmd: cmd, conn: conn, persistent: true, version: response.Version, servicePID: endpoint.PID, spawnedAt: spawnedAt,
		imageSupplier: supplier, outbox: make(chan queuedLine, 256), exited: make(chan struct{}),
		closeWaiters: make(map[string]chan error), surfaces: make(map[string]bool),
	}
	process.begin = func() {
		routine.Go("sidecar-write-persistent", func() { c.writePersistent(process) })
		routine.Go("sidecar-read-persistent", func() { c.readPersistent(process, lines) })
	}
	return process, nil
}

// write first empties the queue, writes the held messages when the queue is empty, and then waits for the queue.
// The held messages arise after the queue became full, so they must go out after the messages that entered the queue first.
// When the queue closes, it writes up to the held messages and then closes stdin.
func (c *Sidecars) write(process *sidecar) {
	defer func() {
		if err := process.stdin.Close(); err != nil {
			LogError("sidecar "+process.name, fmt.Sprintf("close stdin: %v", err))
		}
	}()
	process.writeInOrder(func(line queuedLine) bool { return c.writeLine(process, line) })
}

func (c *Sidecars) writePersistent(process *sidecar) {
	process.writeInOrder(func(line queuedLine) bool { return c.writePersistentLine(process, line) })
}

func (c *Sidecars) writePersistentLine(process *sidecar, line queuedLine) bool {
	started := c.now()
	process.writing.set(len(line.bytes))
	defer process.writing.set(0)
	if _, err := process.conn.Write(line.bytes); err != nil {
		LogError("sidecar "+process.name, fmt.Sprintf("write: %v", err))
		return false
	}
	ended := c.now()
	recordWriteWait(process.name, line, started, ended)
	return true
}

func (c *Sidecars) writeLine(process *sidecar, line queuedLine) bool {
	started := c.now()
	process.writing.set(len(line.bytes))
	defer process.writing.set(0)
	if _, err := process.stdin.Write(line.bytes); err != nil {
		if process.terminated.Load() {
			LogInfo("sidecar "+process.name, "the stop ended the process before a line was written")
			return false
		}
		LogError("sidecar "+process.name, fmt.Sprintf("write: %v", err))
		return false
	}
	recordWriteWait(process.name, line, started, c.now())
	return true
}

// writeInOrder writes the lines of the sidecar with write in the order that the host accepted them, until the outbox closes
// or a write fails (docs/spec/host-contract.md, flush.buffer.written-in-the-order-of-sending). A line of the outbox goes out
// after the held messages accepted before it; when the outbox is empty, the held messages go out before the writer waits for
// the outbox; when the outbox closes, the held messages are the last lines.
func (s *sidecar) writeInOrder(write func(queuedLine) bool) {
	writeAll := func(lines []queuedLine) bool {
		for _, line := range lines {
			if !write(line) {
				return false
			}
		}
		return true
	}
	writeQueued := func(line queuedLine) bool {
		return writeAll(s.heldBefore(line.order)) && write(line)
	}
	for {
		// 1. Writes the lines of the outbox without blocking.
		select {
		case line, ok := <-s.outbox:
			if !ok {
				writeAll(s.takeAllHeld())
				return
			}
			if !writeQueued(line) {
				return
			}
			continue
		default:
		}
		// 2. When the outbox is empty, writes the held messages, or first the line that entered the outbox since.
		line, queued, held, ended := s.afterQueue()
		if queued {
			if !writeQueued(line) {
				return
			}
			continue
		}
		if !writeAll(held) || ended {
			return
		}
		// 3. Waits for the next line of the outbox.
		line, ok := <-s.outbox
		if !ok {
			writeAll(s.takeAllHeld())
			return
		}
		if !writeQueued(line) {
			return
		}
	}
}

// heldBefore takes the held messages that the host accepted before the line of order. A sender counts a held message before
// it orders it, so a line ordered after a held message finds the count above zero and the message in the lists.
func (s *sidecar) heldBefore(order uint64) []queuedLine {
	if s.held.Load() == 0 {
		return nil
	}
	s.muClosed.Lock()
	defer s.muClosed.Unlock()
	return s.takeHeld(order)
}

// takeAllHeld takes every held message in the order that the host accepted them.
func (s *sidecar) takeAllHeld() []queuedLine {
	s.muClosed.Lock()
	defer s.muClosed.Unlock()
	return s.takeHeld(math.MaxUint64)
}

// takeHeld takes the held returns and closes that the host accepted before the line of order, in the order of acceptance. It
// is called with muClosed held.
func (s *sidecar) takeHeld(order uint64) []queuedLine {
	replies, closes := s.pendingReplies.takeBefore(order), s.pendingCloses.takeBefore(order)
	s.held.Add(-int64(len(replies) + len(closes)))
	lines := make([]queuedLine, 0, len(replies)+len(closes))
	for len(replies) > 0 && len(closes) > 0 {
		if replies[0].order < closes[0].order {
			lines, replies = append(lines, replies[0]), replies[1:]
		} else {
			lines, closes = append(lines, closes[0]), closes[1:]
		}
	}
	return append(append(lines, replies...), closes...)
}

// afterQueue is what a writer writes after it found its outbox empty. It takes the held messages only while the outbox holds
// no line, under muClosed. A sender queues or holds a return or a close under muClosed, so a message held because the outbox
// was full is in the lists whenever the writer finds the outbox empty: a line still in the outbox comes back with queued true,
// and the held messages go out before the writer waits for the outbox. ended reports that the outbox closed, so the held
// messages are the last lines of the writer.
func (s *sidecar) afterQueue() (line queuedLine, queued bool, held []queuedLine, ended bool) {
	s.muClosed.Lock()
	defer s.muClosed.Unlock()
	select {
	case next, ok := <-s.outbox:
		if ok {
			return next, true, nil, false
		}
		return queuedLine{}, false, s.takeHeld(math.MaxUint64), true
	default:
		return queuedLine{}, false, s.takeHeld(math.MaxUint64), false
	}
}

// read passes the output of the sidecar to the window that owns the surface. When the output ends or the protocol is violated, and the process is not ending,
// it ends that process and tells each surface that was sent to that process about the failure (docs/spec/sidecars.md#failure).
// ownedSurface is a surface to tell about a failure and its owner window.
type ownedSurface struct {
	surface string
	owner   SidecarOwner
}

func (c *Sidecars) read(process *sidecar, output io.Reader, stdout io.Closer) {
	violation := c.relay(process, output)
	// Closes the read end so that a process that is still writing is not blocked in a write. If it blocks, it does not end until the forced termination after the deadline of Stop.
	if err := stdout.Close(); err != nil {
		LogError("sidecar "+process.name, fmt.Sprintf("close output: %v", err))
	}
	c.mu.Lock()
	failed := !c.stopped && c.running[process.name] == process
	owned := make([]ownedSurface, 0, len(process.surfaces))
	forgot := false
	if c.running[process.name] == process {
		delete(c.running, process.name)
		forgot = c.forgetClosing(process.name)
	}
	stop := false
	if failed {
		stop = c.countFailure(process.name)
		// While ending, Stop closes the outbox. Otherwise it is closed here to end the write goroutine.
		// Every send to outbox happens inside c.mu and only to a process that is in running.
		close(process.outbox)
		for surface := range process.surfaces {
			if owner := c.owners[surface]; owner != nil {
				owned = append(owned, ownedSurface{surface, owner})
			}
		}
	}
	if forgot {
		c.closingChanged()
	}
	c.mu.Unlock()
	if forgot {
		c.closingInvalidated()
	}
	if !failed {
		// It is stopping. A violation is written to the log and no failure event is sent. Stop decides the report of the exit.
		c.failStoppedRequests(process.name)
		if violation != "" {
			LogError("sidecar "+process.name, "failed: "+violation)
		}
		process.violated = violation != ""
		<-process.waited
		<-process.stderrEnded
		EmitHost(LevelInfo, "host.sidecar.exit", map[string]any{"name": process.name, "pid": process.cmd.Process.Pid,
			"status": exitStatus(process.state, process.waitErr), "stopping": true})
		PerformanceProcessRemove(process.cmd.Process.Pid)
		close(process.exited)
		return
	}
	// The protocol state after a failure is undefined, so the process group is ended.
	reason := violation
	if err := process.exit.signalGroup(func() error { return endProcessGroup(process.cmd.Process.Pid) }); err != nil {
		reason = fmt.Sprintf("%s; kill: %v", reason, err)
	}
	<-process.waited
	<-process.stderrEnded
	exit := exitStatus(process.state, process.waitErr)
	if violation == "" {
		reason = "output closed: " + exit
	}
	EmitHost(LevelInfo, "host.sidecar.exit", map[string]any{"name": process.name, "pid": process.cmd.Process.Pid,
		"status": exit, "stopping": false})
	PerformanceProcessRemove(process.cmd.Process.Pid)
	close(process.exited)
	LogError("sidecar "+process.name, "failed: "+reason)
	if stop {
		reportRestartLimit(process.name)
	}
	c.failRequests(process.name, reason)
	for _, item := range owned {
		item.owner.Emit("sidecar-failure", SidecarFailure{Sidecar: process.name, Surface: item.surface, Reason: reason})
	}
}

// exitStatus writes the exit of the ended process cmd as `exit status <code>` or `signal <number>`
// (docs/spec/sidecars.md#declaration-and-startup). state and waitErr are the result of the wait for the process; for an error of
// waiting, it writes that error.
func exitStatus(state *os.ProcessState, waitErr error) string {
	if waitErr != nil {
		return fmt.Sprintf("wait: %v", waitErr)
	}
	current, err := platform.Current()
	if err != nil {
		return fmt.Sprintf("exit status of process %d: %v", state.Pid(), err)
	}
	text, err := current.ExitStatus(state)
	if err != nil {
		return fmt.Sprintf("exit status of process %d: %v", state.Pid(), err)
	}
	return text
}

// endProcessGroup ends the process group of a sidecar with the force-kill signal (docs/spec/sidecars.md#declaration-and-startup).
func endProcessGroup(pid int) error {
	current, err := platform.Current()
	if err != nil {
		return err
	}
	return current.EndProcessGroup(pid)
}

// relay passes the messages of the output to the owner window. It returns an empty string when the output ends, and the reason when the protocol is violated or the read
// fails. When the part of a line before the line break exceeds sidecarMessageLimit bytes, it does not buffer more and fails.
func (c *Sidecars) relay(process *sidecar, stdout io.Reader) string {
	scanner := bufio.NewScanner(stdout)
	// The buffer holds the limit and one line break. A longer line is bufio.ErrTooLong.
	scanner.Buffer(make([]byte, 0, 64*1024), sidecarMessageLimit+1)
	unfinished := 0
	scanner.Split(MessageLines(&unfinished))
	for scanner.Scan() {
		recordReady(process)
		line, err := decodeSidecarLine(scanner.Bytes())
		if err != nil {
			return fmt.Sprintf("invalid message: %v", err)
		}
		output, err := line.output()
		if err != nil {
			return fmt.Sprintf("invalid message: %v", err)
		}
		if output.Process != nil {
			if violation := c.processAnswered(process, output); violation != "" {
				return violation
			}
			continue
		}
		if output.Surface == nil {
			return "invalid message: surface is missing"
		}
		if output.Closed != nil {
			if violation := c.closeAnswered(process, *output.Surface, *output.Closed, output.Error); violation != "" {
				return violation
			}
			continue
		}
		if output.Body == nil {
			return "invalid message: body is missing"
		}
		event := sidecarEvent{Surface: *output.Surface, Body: output.Body}
		body := ReadMessageBody(output.Body)
		if body.image != nil {
			body.GiveImageSupplier(process.imageSupplier)
		}
		c.recordReply(process.name, event.Surface, output.Cids, body)
		c.deliverReply(process.name, event.Surface, output.Cids, event.Body)
		c.mu.Lock()
		owner := c.owners[event.Surface]
		addressed := process.surfaces[event.Surface]
		if process.closedSurfaces[event.Surface] {
			owner = nil
		}
		pending := c.closePending(process, event.Surface)
		// A surface that sent only grant requests has no session, and its replies go to the window that sent them.
		if granted, ok := process.grants[event.Surface]; ok && !addressed {
			addressed, owner = true, granted
		}
		c.mu.Unlock()
		// A message of a surface that was never sent to this process is a protocol violation. When it was sent and there is no owner window, the message was sent by the sidecar
		// after the surface closed, so it is discarded (docs/spec/sidecars.md#messages).
		if !addressed {
			return "unknown surface " + event.Surface
		}
		if owner != nil {
			// Checks whether it is an image envelope
			if ReceiveSidecarMessage(
				func() { c.traceMessage("sidecar.receive", process.name, event.Surface, event.Body) },
				func() bool { return c.tryHandleImageEnvelope(owner, process.name, event.Surface, body) },
			) {
				continue
			}
			owner.DeliverSidecarMessage(SidecarMessage{Sidecar: process.name, Surface: event.Surface, Cids: output.Cids, Body: event.Body})
		} else {
			c.dropMessage(process, event, pending)
		}
	}
	if err := scanner.Err(); errors.Is(err, bufio.ErrTooLong) {
		return fmt.Sprintf("message exceeds %d bytes", sidecarMessageLimit)
	} else if err != nil {
		return fmt.Sprintf("read: %v", err)
	}
	logUnfinishedLine(process.name, unfinished)
	return ""
}

// closeImageSupplier closes the supplier of the transfer images of process after its reader ended, the last user of it.
func closeImageSupplier(process *sidecar) {
	if process.imageSupplier == nil {
		return
	}
	if err := process.imageSupplier.Close(); err != nil {
		LogError("sidecar "+process.name, err)
	}
}

func (c *Sidecars) readPersistent(process *sidecar, lines *ReceivedLines) {
	process.endReason = "eof"
	violation := c.readPersistentLines(process, lines)
	process.conn.Close()
	closeImageSupplier(process)
	wasCurrent := false
	var owned []ownedSurface
	c.mu.Lock()
	stopping := c.stopped
	// A connection that ends for a protocol violation while the host is not stopping is a failure of the service, which the restart limit
	// counts here; the service keeps running (docs/spec/persistent-services.md#service-transport).
	stop := violation != "" && !stopping && c.countFailure(process.name)
	// The requests that wait for this connection when it ends (docs/spec/events.json, host.sidecar.disconnect).
	waiting := c.requests.waiting(process.name)
	end := process.endReason
	if violation != "" {
		end = "violation"
	}
	process.readEnded = true
	waiters := make([]chan error, 0, len(process.closeWaiters))
	for request, waiter := range process.closeWaiters {
		delete(process.closeWaiters, request)
		waiters = append(waiters, waiter)
	}
	wasCurrent, forgot, owned := c.persistentConnectionEnded(process, violation != "")
	c.mu.Unlock()
	if forgot {
		c.closingInvalidated()
	}
	for _, waiter := range waiters {
		waiter <- errServiceDisconnected
	}
	c.failAwaited(process.name, errAnswerEnded)
	EmitHost(LevelInfo, "host.sidecar.disconnect", disconnectFields(process.name, process.servicePID, stopping, violation, end, waiting))
	PerformanceProcessRemove(process.servicePID)
	close(process.exited)
	if stopping {
		c.failStoppedRequests(process.name)
	}
	if violation != "" {
		// The service violated the protocol. The same message would end the next connection too, so it is not connected again immediately, and the next send
		// connects again through the creation path (docs/spec/persistent-services.md#service-transport).
		LogError("sidecar "+process.name, "failed: "+violation)
		if stop {
			reportRestartLimit(process.name)
		}
		c.failRequests(process.name, violation)
		for _, item := range owned {
			item.owner.Emit("sidecar-failure", SidecarFailure{Sidecar: process.name, Surface: item.surface, Reason: violation})
		}
		return
	}
	// The connection was lost. It connects again immediately without waiting for the next send; if the service is alive, it
	// attaches again, and if it died, the stale endpoint cleanup of processPersistent respawns it (V5-106).
	if wasCurrent {
		c.failRequests(process.name, "connection lost")
		c.revivePersistent(process.name, fmt.Sprintf("end: %s, waiting: %d", end, waiting))
	}
}

// persistentConnectionEnded retires one connection under c.mu. It exposes the
// complete state transition independently of socket I/O and reconnection.
func (c *Sidecars) persistentConnectionEnded(process *sidecar, violated bool) (bool, bool, []ownedSurface) {
	before := c.statusLocked()
	wasCurrent := false
	var owned []ownedSurface
	if c.running[process.name] == process {
		delete(c.running, process.name)
		c.unannouncedLoss[process.name] = true
		wasCurrent = true
		c.forgetClosing(process.name)
		if violated {
			for surface := range process.surfaces {
				if owner := c.owners[surface]; owner != nil {
					owned = append(owned, ownedSurface{surface, owner})
				}
			}
		}
	} else if c.stopped {
		// This is a connection that the stop removed from the running list. The service finishes the closes that were not answered by itself.
		c.forgetClosing(process.name)
	}
	changed := !reflect.DeepEqual(before, c.statusLocked())
	if changed {
		c.closingChanged()
	}
	return wasCurrent, changed, owned
}

// disconnectFields returns the fields of the host.sidecar.disconnect record of the end of a persistent service connection (docs/spec/events.json).
func disconnectFields(name string, pid int, stopping bool, violation, end string, waiting int) map[string]any {
	return map[string]any{"name": name, "pid": pid, "stopping": stopping, "violation": violation, "end": end, "waiting": waiting}
}

// recordReady writes the event host.sidecar.first_output for the first message line that a process spawned by the host sends. Its ms is the time from
// the spawn to that line, and it is written once for each spawn. A process that another host started has no spawn time, so it writes nothing. The
// event is not a trace event, so it is stored without the performance trace (docs/spec/logging.md#entrances).
func recordReady(process *sidecar) {
	if process.spawnedAt.IsZero() || process.readyRecorded {
		return
	}
	process.readyRecorded = true
	pid := process.servicePID
	if !process.persistent {
		pid = process.cmd.Process.Pid
	}
	EmitHost(LevelInfo, "host.sidecar.first_output", map[string]any{
		"name": process.name, "pid": pid, "ms": float64(time.Since(process.spawnedAt)) / float64(time.Millisecond),
	})
}

// readPersistentLines reads the lines of a persistent connection and passes replies and events. It returns an empty string when the connection ends and the reason when the protocol is
// violated. When the part of a line before the line break exceeds sidecarMessageLimit bytes, it does not buffer more and
// fails (docs/spec/persistent-services.md#service-transport).
func (c *Sidecars) readPersistentLines(process *sidecar, lines *ReceivedLines) string {
	for {
		line, image, end, err := lines.ReadLine(sidecarMessageLimit)
		switch {
		case err != nil:
			return c.endPersistentLines(process, err, 0)
		case end == LineTooLong:
			return fmt.Sprintf("message exceeds %d bytes", sidecarMessageLimit)
		case end == LineEnded:
			return c.endPersistentLines(process, nil, 0)
		case end == LineUnfinished:
			return c.endPersistentLines(process, nil, len(line))
		}
		if violation, handled := c.handlePersistentLine(process, line, image); handled {
			return violation
		}
	}
}

// handlePersistentLine handles one line of a persistent connection with the transfer image that came with it, nil for none, and
// counts its work as a wake of the routine `service-messages` (docs/spec/performance-trace.md). It returns true with the reason
// of a violation that ends the connection. A line that is not an image envelope carries no transfer image
// (docs/spec/native-surfaces.md#image-frames-on-linux), so an image that no envelope took is closed with an error.
func (c *Sidecars) handlePersistentLine(process *sidecar, line []byte, image *os.File) (string, bool) {
	defer func() {
		if image != nil {
			image.Close()
			LogError("sidecar "+process.name, "a transfer image came with a line that is not an image envelope; it is closed")
		}
	}()
	started := time.Now()
	defer routine.Work("service-messages", started, int64(len(line)))
	// The wake also counts as the routine of its kind, so the work of the lines is attributed to the kinds of messages
	// (docs/spec/performance-trace.md). A line that violates the protocol has no kind.
	kind := ""
	defer func() {
		if kind != "" {
			routine.Work("service-messages."+kind, started, int64(len(line)))
		}
	}()
	recordReady(process)
	value, err := decodeSidecarLine(line)
	if err != nil {
		return fmt.Sprintf("invalid message: %v", err), true
	}
	var operation string
	if raw := value.Operation; raw != nil {
		if err := json.Unmarshal(raw, &operation); err != nil {
			return fmt.Sprintf("invalid message: operation: %v", err), true
		}
	}
	if operation == "closed-owner" || operation == "shutdown" || operation == "retained" || operation == "sessions" {
		var request string
		if err := json.Unmarshal(value.Request, &request); err != nil || request == "" {
			return fmt.Sprintf("invalid message: %s request is not a non-empty string", operation), true
		}
		var ok bool
		if err := json.Unmarshal(value.OK, &ok); err != nil {
			return fmt.Sprintf("invalid message: %s ok: %v", operation, err), true
		}
		var reason string
		if raw := value.Error; raw != nil {
			if err := json.Unmarshal(raw, &reason); err != nil {
				return fmt.Sprintf("invalid message: %s error: %v", operation, err), true
			}
		}
		var closed int
		if operation == "retained" && ok {
			if err := json.Unmarshal(value.Closed, &closed); err != nil {
				return fmt.Sprintf("invalid message: retained closed: %v", err), true
			}
		}
		c.mu.Lock()
		waiter := process.closeWaiters[request]
		delete(process.closeWaiters, request)
		if operation == "retained" && waiter != nil {
			if process.retained == nil {
				process.retained = map[string]int{}
			}
			process.retained[request] = closed
		}
		if operation == "sessions" && waiter != nil && ok {
			if process.listed == nil {
				process.listed = map[string]json.RawMessage{}
			}
			process.listed[request] = value.Sessions
		}
		c.mu.Unlock()
		if waiter != nil {
			if ok {
				waiter <- nil
			} else if reason == "" {
				waiter <- fmt.Errorf("%s failed", operation)
			} else {
				waiter <- errors.New(reason)
			}
		}
		kind = "reply"
		return "", false
	}
	output, err := value.output()
	if err != nil {
		return fmt.Sprintf("invalid message: %v", err), true
	}
	if output.Process != nil {
		if violation := c.processAnswered(process, output); violation != "" {
			return violation, true
		}
		kind = "process"
		return "", false
	}
	if output.Surface == nil {
		return "invalid message: surface is missing", true
	}
	if output.Closed != nil {
		if violation := c.closeAnswered(process, *output.Surface, *output.Closed, output.Error); violation != "" {
			return violation, true
		}
		kind = "closed"
		return "", false
	}
	if output.Body == nil {
		return "invalid message: body is missing", true
	}
	event := sidecarEvent{Surface: *output.Surface, Body: output.Body}
	body := ReadMessageBody(output.Body)
	if body.image != nil || body.imageMalformed {
		if image != nil {
			body.GiveTransferImage(image)
			image = nil
		}
		body.GiveImageSupplier(process.imageSupplier)
	}
	defer closeUnpresented(process.name, event.Surface, body)
	c.recordReply(process.name, event.Surface, output.Cids, body)
	c.deliverReply(process.name, event.Surface, output.Cids, event.Body)
	c.mu.Lock()
	owner := c.owners[event.Surface]
	pending := c.closePending(process, event.Surface)
	c.mu.Unlock()
	if owner != nil {
		if ReceiveSidecarMessage(
			func() { c.traceMessage("sidecar.receive", process.name, event.Surface, event.Body) },
			func() bool { return c.tryHandleImageEnvelope(owner, process.name, event.Surface, body) },
		) {
			kind = "image"
			return "", false
		}
		owner.DeliverSidecarMessage(SidecarMessage{Sidecar: process.name, Surface: event.Surface, Cids: output.Cids, Body: event.Body})
		kind = "message"
	} else {
		c.dropMessage(process, event, pending)
		kind = "dropped"
	}
	return "", false
}

// closeUnpresented closes the transfer image of an image envelope that presented no frame, such as a malformed envelope or one
// for a surface that no window owns, and records it. A frame that was answered took its image.
func closeUnpresented(sidecar, surface string, body MessageBody) {
	if file := body.takeTransferImage(); file != nil {
		file.Close()
		LogInfo("sidecar "+sidecar, fmt.Sprintf("the transfer image of a message for surface %s presented no frame; it is closed", surface))
	}
}

// endPersistentLines reads the end of a persistent connection after its last line, the error of the read that ended it, and the
// bytes of a line that the end cut: the reason of a violation, or an empty string.
func (c *Sidecars) endPersistentLines(process *sidecar, err error, unfinished int) string {
	// A receive that violates the transport, such as a line with more than one transfer image, ends the connection as a violation.
	var violation platform.ErrTransportViolation
	if errors.As(err, &violation) {
		return violation.Error()
	}
	// net.ErrClosed means that this host closed the connection (cleanup after termination or failure). When the peer closes, it is EOF and there is no error.
	if err != nil {
		process.endReason = fmt.Sprintf("read error: %v", err)
		if !errors.Is(err, net.ErrClosed) {
			LogError("sidecar "+process.name, fmt.Sprintf("persistent read: %v", err))
		}
	}
	if unfinished > 0 {
		process.endReason = "unfinished line"
	}
	logUnfinishedLine(process.name, unfinished)
	return ""
}

// MessageLines splits the output of a sidecar into its lines without the line break and a carriage return before it. The
// output of a process that ended while it wrote a line ends with a line without a line break: that line is not a message,
// so it is left out and its size is counted in unfinished, and the end of the output is the end of the connection
// (docs/spec/sidecars.md#messages).
func MessageLines(unfinished *int) bufio.SplitFunc {
	return func(data []byte, atEOF bool) (int, []byte, error) {
		if index := bytes.IndexByte(data, '\n'); index >= 0 {
			return index + 1, bytes.TrimSuffix(data[:index], []byte{'\r'}), nil
		}
		if atEOF && len(data) > 0 {
			*unfinished = len(data)
			return len(data), nil, nil
		}
		return 0, nil, nil
	}
}

// receiveSize is the number of bytes that a receive of ReceivedLines asks for at most.
const receiveSize = 64 << 10

// LineEnd states how a read of ReceivedLines ended.
type LineEnd int

const (
	// LineComplete is a line with its line break, a message.
	LineComplete LineEnd = iota
	// LineEnded is the end of the connection before a byte of a line.
	LineEnded
	// LineUnfinished is the end of the connection in a line without a line break, which is not a message.
	LineUnfinished
	// LineTooLong is a line whose part before its line break exceeds the limit; nothing more is buffered.
	LineTooLong
)

// receivedImage is a received transfer image with the index in the pending bytes of the last byte of the receive that brought it.
type receivedImage struct {
	last int
	file *os.File
}

// ReceivedLines are the lines of a persistent connection with the transfer images that came with them. A supplier sends a
// transfer image with the bytes of the line of its image envelope in one message, and a receive of a Unix domain stream socket
// ends with the bytes of a message that carries descriptors, so an image belongs to the line that holds the last byte of the
// receive that brought it (docs/spec/native-surfaces.md#image-frames-on-linux). The reader keeps the bytes after a line for the
// next line, so no byte and no image of the connection is lost between the hello answer and the messages. Only Linux brings
// transfer images with a receive, so the tests of the Linux module read the lines of a real connection through this exported
// reader, as the Rust host library exports its ReceivedLines.
type ReceivedLines struct {
	conn    net.Conn
	receive func(conn net.Conn, buffer []byte) (int, *os.File, error)
	// pending are the bytes received and not yet given as a line.
	pending []byte
	images  []receivedImage
}

// NewReceivedLines reads the lines of conn through the receive of the registered platform, which is selected before a run sets
// the platform of the host.
func NewReceivedLines(conn net.Conn) (*ReceivedLines, error) {
	current, err := platform.Current()
	if err != nil {
		return nil, err
	}
	return &ReceivedLines{conn: conn, receive: current.ReceiveService}, nil
}

// ReadLine reads one line of at most limit bytes and a line break, and returns it without the line break and a carriage return
// before it, as MessageLines splits the lines of a sidecar, with the transfer image that came with a complete line. An unfinished
// line is returned with its bytes. A line that came with more than one transfer image, and a receive of no byte that brought an
// image, fail with a platform.ErrTransportViolation; the images of such a line and of an unfinished line are closed.
func (r *ReceivedLines) ReadLine(limit int) ([]byte, *os.File, LineEnd, error) {
	searched := 0
	for {
		if index := bytes.IndexByte(r.pending[searched:], '\n'); index >= 0 {
			end := searched + index
			if end > limit {
				return nil, nil, LineTooLong, nil
			}
			line := bytes.TrimSuffix(append([]byte(nil), r.pending[:end]...), []byte{'\r'})
			r.pending = r.pending[end+1:]
			var image *os.File
			taken := 0
			for _, received := range r.images {
				if received.last > end {
					break
				}
				taken++
				if image != nil {
					image.Close()
					received.file.Close()
					r.images = r.images[taken:]
					return nil, nil, LineComplete, platform.ErrTransportViolation("a line of the service came with more than one transfer image")
				}
				image = received.file
			}
			r.images = r.images[taken:]
			for index := range r.images {
				r.images[index].last -= end + 1
			}
			return line, image, LineComplete, nil
		}
		if len(r.pending) > limit {
			return nil, nil, LineTooLong, nil
		}
		searched = len(r.pending)
		start := len(r.pending)
		r.pending = append(r.pending, make([]byte, receiveSize)...)
		read, image, err := r.receive(r.conn, r.pending[start:])
		r.pending = r.pending[:start+read]
		if image != nil && read > 0 {
			r.images = append(r.images, receivedImage{last: start + read - 1, file: image})
		} else if image != nil {
			image.Close()
			return nil, nil, LineEnded, platform.ErrTransportViolation("a transfer image of the service came without a byte of a line")
		}
		if err != nil && !errors.Is(err, io.EOF) {
			return nil, nil, LineEnded, err
		}
		if read == 0 {
			r.closeImages()
			if start == 0 {
				return nil, nil, LineEnded, nil
			}
			return r.pending, nil, LineUnfinished, nil
		}
	}
}

// closeImages closes the transfer images of the bytes that no complete line holds.
func (r *ReceivedLines) closeImages() {
	for _, received := range r.images {
		received.file.Close()
	}
	r.images = nil
}

// logUnfinishedLine records the line that a sidecar did not finish before its output ended.
func logUnfinishedLine(sidecar string, unfinished int) {
	if unfinished > 0 {
		LogInfo("sidecar "+sidecar, fmt.Sprintf("the output ended in a line of %d bytes without a line break, which is not a message", unfinished))
	}
}

// revivePersistent connects a lost persistent connection again and tells the owning surfaces the result (V5-106). When
// another path already restarted it or it is ending, it does nothing. It tries once for one connection loss;
// a failure is reported by a notification, and the next send passes through the same path again.
func (c *Sidecars) revivePersistent(name, loss string) {
	c.awaitReplacedService(name)
	if c.endUndeclaredReplacement(name) {
		return
	}
	// One disconnect counts at most one failure of the restart limit, whichever attempt below finds it.
	lost := &revival{}
	announced, failure := c.reviveAttempt(name, lost)
	// The first attempt in which the connection is refused is evidence that the endpoint no longer listens; even if a recycled pid
	// passes kill(pid, 0), the socket is dead. Only in a restart that has a loss record, it discards the endpoint
	// and tries once more (V5-106). The contract of the send path is unchanged: the
	// live-unreachable report of a cold send does not change the endpoint.
	if failure != nil && refusedConnect(failure, name) {
		if program, _, ok := c.declaration(name); ok {
			endpoint := filepath.Join(c.configDir, "services", filepath.Base(program), "endpoint.json")
			if err := os.Remove(endpoint); err != nil && !errors.Is(err, os.ErrNotExist) {
				LogError("sidecar "+name, fmt.Sprintf("remove refused endpoint: %v", err))
			}
		}
		announced, failure = c.reviveAttempt(name, lost)
	}
	c.mu.Lock()
	replaced, replacing := c.replacing[name]
	delete(c.replacing, name)
	c.mu.Unlock()
	switch {
	case failure != nil:
		// The start failed. The loss record is kept so that the next start announces it.
		LogError("sidecar "+name, fmt.Sprintf("connection lost; restart failed: %v (%s)", failure, loss))
		c.notifyConnection(name, failure)
	case announced && replacing:
		// The replacement closed the connection on purpose and the installed service started: an expected state.
		running := "none"
		if replaced.running != nil {
			running = *replaced.running
		}
		// A plugin operation that ended the service declared another version after the end, so the log names the version that
		// the reconnection started.
		c.declarations.RLock()
		installed := "none"
		if version := c.installedLocked(name); version != nil {
			installed = *version
		}
		c.declarations.RUnlock()
		LogInfo("sidecar "+name, fmt.Sprintf("service %s replaced by %s", running, installed))
		c.notifyConnection(name, nil)
		c.mu.Lock()
		c.closingChanged()
		c.mu.Unlock()
		c.closingInvalidated()
	case announced:
		// When another path (a send) already restarted it, that call also sent the notification.
		LogError("sidecar "+name, "connection lost; restarted ("+loss+")")
		c.notifyConnection(name, nil)
	}
}

// endUndeclaredReplacement ends the replacement of the service of a sidecar that is not declared: it starts no
// executable, tells the surfaces that sent to the sidecar the error of a send to it, and reports true
// (docs/spec/persistent-services.md#updates). It reports false for any other loss.
func (c *Sidecars) endUndeclaredReplacement(name string) bool {
	c.mu.Lock()
	replaced, replacing := c.replacing[name]
	if !replacing || replaced.installed != nil {
		c.mu.Unlock()
		return false
	}
	delete(c.replacing, name)
	c.closingChanged()
	c.mu.Unlock()
	running := "none"
	if replaced.running != nil {
		running = *replaced.running
	}
	LogInfo("sidecar "+name, fmt.Sprintf("service %s ended; the sidecar is not declared", running))
	c.notifyConnection(name, c.undeclared(name))
	c.closingInvalidated()
	return true
}

// awaitReplacedService waits until the process of the service that Replace closed has ended, so the installed service
// starts after it (docs/spec/persistent-services.md#updates). No time limit ends the wait; a stop of the sidecars ends it and
// fails the replacement: the error line names the sidecar, and the sidecar stays outdated.
func (c *Sidecars) awaitReplacedService(name string) {
	c.mu.Lock()
	replaced, replacing := c.replacing[name]
	c.mu.Unlock()
	if !replacing || replaced.pid <= 0 {
		return
	}
	failed := func(reason string) {
		LogError("sidecar "+name, "replace: "+reason)
		c.mu.Lock()
		delete(c.replacing, name)
		c.mu.Unlock()
	}
	current, err := platform.Current()
	if err != nil {
		failed(err.Error())
		return
	}
	ended, err := current.WaitServiceProcessEnd(replaced.pid, c.stopSignal)
	switch {
	case err != nil:
		failed(err.Error())
	case !ended:
		failed("sidecars are stopped")
	}
}

// reviveAttempt is one restart of the disconnect lost. When another path already restarted it, or the restart limit stops the sidecar, it
// returns announced=false, and when the start fails, it returns failure.
func (c *Sidecars) reviveAttempt(name string, lost *revival) (announced bool, failure error) {
	c.mu.Lock()
	defer c.mu.Unlock()
	if c.stopped || c.restartStopped(name) {
		return false, nil
	}
	if _, running := c.running[name]; running {
		return false, nil
	}
	_, started, err := c.process(name, lost)
	if err != nil {
		return false, err
	}
	if !started {
		return false, nil
	}
	announced = c.unannouncedLoss[name]
	delete(c.unannouncedLoss, name)
	return announced, nil
}

// refusedConnect tells whether the sentence is the connection failure sentence of processPersistent.
func refusedConnect(failure error, name string) bool {
	return failure != nil && strings.HasPrefix(failure.Error(), fmt.Sprintf("sidecar %s: connect authenticated service:", name))
}

// notifyConnection tells the surfaces that sent to the persistent sidecar name about its connection that was connected again
// (V5-106); a surface that sent only to other sidecars receives nothing (docs/spec/persistent-services.md#service-transport).
// The window sends the picture configure of that sidecar again (SidecarReconnected), and the surface receives the connection
// event and reopens its session. When the start failed, it announces the connection loss and its reason.
func (c *Sidecars) notifyConnection(name string, failure error) {
	type ownerSurface struct {
		surface string
		owner   SidecarOwner
	}
	c.mu.Lock()
	var entries []ownerSurface
	for surface, sidecars := range c.persistentSurfaces {
		if owner := c.owners[surface]; owner != nil && sidecars[name] {
			entries = append(entries, ownerSurface{surface, owner})
		}
	}
	c.mu.Unlock()
	raw, err := connectionNotice(failure)
	if err != nil {
		LogError("sidecar "+name, fmt.Sprintf("connection notice serialization: %v", err))
		return
	}
	reconfigured := map[SidecarOwner]bool{}
	for _, item := range entries {
		if failure == nil && !reconfigured[item.owner] {
			reconfigured[item.owner] = true
			if window, ok := item.owner.(interface{ SidecarReconnected(sidecar string) }); ok {
				window.SidecarReconnected(name)
			}
		}
		item.owner.DeliverSidecarMessage(SidecarMessage{Sidecar: name, Surface: item.surface, Body: raw})
	}
}

// connectionNotice is the sidecar-message body of a persistent connection: connected, or not connected with the reason failure.
func connectionNotice(failure error) (json.RawMessage, error) {
	body := map[string]any{"event": "connection", "connected": failure == nil}
	if failure != nil {
		body["reason"] = failure.Error()
	}
	return json.Marshal(body)
}

// dependsOn reports whether the plugin lists the sidecar name in dependencies.
func (c *Sidecars) dependsOn(plugin, name string) bool {
	c.declarations.RLock()
	defer c.declarations.RUnlock()
	return slices.Contains(c.dependents[name], plugin)
}

func (c *Sidecars) Declared(name string) bool {
	c.mu.Lock()
	defer c.mu.Unlock()
	_, _, ok := c.declaration(name)
	return ok
}

// ErrSidecarEnded is the error of a message to a sidecar whose process is not running: the sidecar ended, or never
// started, so nothing receives the message.
var ErrSidecarEnded = errors.New("the sidecar is not running")

// sidecarEnded is the error of a message to the sidecar name that is not running.
type sidecarEnded struct{ name string }

func (e sidecarEnded) Error() string { return fmt.Sprintf("sidecar %s is not running", e.name) }

func (e sidecarEnded) Is(target error) bool { return target == ErrSidecarEnded }

// closePending reports whether the host sent closed for surface to process and the process has not answered it, including a
// close that Stop moved to stopClosing. It is called with c.mu held.
func (c *Sidecars) closePending(process *sidecar, surface string) bool {
	return c.closing[process.name][surface] > 0 || process.stopClosing[surface] > 0
}

// dropMessage records, with its body, a sidecar message that is discarded because there is no owner window, and answers a
// transfer image among them with the error closed, because the supplier keeps a transfer image until the host answers it
// (docs/spec/native-surfaces.md#image-regions). A message that the sidecar sent before its answer to closed is the race that
// the protocol allows, so it is recorded at info; any other message without an owner is recorded at warn
// (docs/spec/sidecars.md#messages).
func (c *Sidecars) dropMessage(process *sidecar, event sidecarEvent, closePending bool) {
	if closePending {
		LogInfo("sidecar "+process.name, fmt.Sprintf("message for surface %s discarded: the sidecar sent it before its answer to closed: %s", event.Surface, event.Body))
	} else {
		LogWarn("sidecar "+process.name, fmt.Sprintf("message for surface %s dropped: no window owns the surface: %s", event.Surface, event.Body))
	}
	name, answer, ok := ClosedImageAnswer(event.Body)
	if !ok {
		return
	}
	err := c.sendResponse(process, process.name, event.Surface, name, answer)
	switch {
	case errors.Is(err, ErrSidecarEnded):
		// The frames of a sidecar end with its process, so an ended sidecar needs no answer.
		LogInfo("sidecar "+process.name, fmt.Sprintf("answer of the image of closed surface %s not sent: %v", event.Surface, err))
	case err != nil:
		LogError("sidecar "+process.name, fmt.Sprintf("answer of the image of closed surface %s: %v", event.Surface, err))
	}
}

// ClosedImageAnswer returns, for a transfer image envelope, its region name and the answer {image: {error: "closed", name,
// generation, raster, sequence}}, and false for any other message.
func ClosedImageAnswer(body json.RawMessage) (string, json.RawMessage, bool) {
	var envelope struct {
		Image *struct {
			Name       string  `json:"name"`
			Generation *uint64 `json:"generation"`
			Raster     *uint64 `json:"raster"`
			Sequence   *uint64 `json:"sequence"`
			Token      any     `json:"token"`
		} `json:"image"`
	}
	if json.Unmarshal(body, &envelope) != nil || envelope.Image == nil || envelope.Image.Token == nil || envelope.Image.Name == "" ||
		envelope.Image.Generation == nil || envelope.Image.Raster == nil || envelope.Image.Sequence == nil {
		return "", nil, false
	}
	image := envelope.Image
	// silent: a map of a string and integers always marshals, so the error is never set.
	answer, _ := json.Marshal(map[string]any{"image": map[string]any{
		"error": "closed", "name": image.Name, "generation": *image.Generation, "raster": *image.Raster, "sequence": *image.Sequence}})
	return image.Name, answer, true
}

// tryHandleImageEnvelope checks whether the event is an image envelope and handles it. It returns true for an envelope.

func (c *Sidecars) tryHandleImageEnvelope(owner SidecarOwner, sidecarName, surface string, body MessageBody) bool {
	if body.image != nil && body.image.Detached != nil {
		ack, err := parseImageDetachAck(body.image.Detached)
		if err != nil {
			LogError("sidecar "+sidecarName, err.Error())
			return true
		}
		return c.handleImageDetachAck(owner, sidecarName, surface, ack)
	}
	// Checks whether the owner has the image envelope decision handler
	if decider, ok := owner.(interface {
		DecideImageEnvelope(sidecarName, surface string, body MessageBody) bool
	}); ok {
		return decider.DecideImageEnvelope(sidecarName, surface, body)
	}

	return false
}

// closeTransport closes the connection and the outbox of a persistent service. It is called with ownerMutex held.
func (s *sidecar) closeTransport() {
	s.responseMutex.Lock()
	defer s.responseMutex.Unlock()
	if s.transportClosed {
		return
	}
	s.transportClosed = true
	s.conn.Close()
	close(s.outbox)
}

// recordWriter reads the standard error of a non-persistent sidecar line by line and writes it as text records of level info
// (docs/spec/sidecars.md#log). Text before a line break arrives is held until Flush.
type recordWriter struct {
	layer, where string
	mu           sync.Mutex
	partial      []byte
}

func (w *recordWriter) Write(p []byte) (int, error) {
	w.mu.Lock()
	defer w.mu.Unlock()
	w.partial = append(w.partial, p...)
	for {
		end := bytes.IndexByte(w.partial, '\n')
		if end < 0 {
			return len(p), nil
		}
		line := bytes.TrimSuffix(w.partial[:end], []byte("\r"))
		Log(Entry{"info", w.layer, w.where, string(line)})
		w.partial = w.partial[end+1:]
	}
}

// Flush writes the last text that ended without a line break to the record.
func (w *recordWriter) Flush() {
	w.mu.Lock()
	defer w.mu.Unlock()
	if len(w.partial) > 0 {
		Log(Entry{"info", w.layer, w.where, string(w.partial)})
		w.partial = nil
	}
}

// traceMessage writes a request sent to a sidecar or a message received from a sidecar, with the whole body, as an event of the performance trace
// (docs/spec/diagnostics.md). When this trace is off, it creates nothing.
func (c *Sidecars) traceMessage(event, sidecar, surface string, body json.RawMessage) {
	if c.configDir == "" {
		return
	}
	PerformanceObserve("host", func() map[string]any {
		return map[string]any{"event": event, "sidecar": sidecar, "surface": surface, "body": body}
	})
}

// queuedLine is a line for a sidecar with the moment it was queued or held, on the clock of the sidecars.
type queuedLine struct {
	bytes  []byte
	queued time.Time
	// order is the place of the line in the order that the host accepted the lines of its sidecars.
	order uint64
}

// presentsRefused is the refusal of an image present that the stop of the sidecars ended
// (docs/spec/sidecars.md#declaration-and-startup).
const presentsRefused = "the host is stopping its sidecars"

// imagePresents are the image presents of the sidecars that wait for the main thread. The zero value is used.
type imagePresents struct {
	mu      sync.Mutex
	refused bool
	next    uint64
	waiting map[uint64]chan error
}

// present runs work in a main-thread step that step gives and returns its result, or the refusal of the presents when the stop
// of the sidecars comes first. The step runs on a goroutine of its own, so the present ends by whichever answer comes first.
func (p *imagePresents) present(work func() error, step func(func())) error {
	answer := make(chan error, 1)
	p.mu.Lock()
	if p.refused {
		p.mu.Unlock()
		return errors.New(presentsRefused)
	}
	p.next++
	id := p.next
	if p.waiting == nil {
		p.waiting = map[uint64]chan error{}
	}
	p.waiting[id] = answer
	p.mu.Unlock()
	defer func() {
		p.mu.Lock()
		delete(p.waiting, id)
		p.mu.Unlock()
	}()
	routine.Go("image-present", func() {
		step(func() {
			err := work()
			select {
			case answer <- err:
			default:
				// The refusal answered the present first.
				if err != nil {
					LogError("image present", err)
				} else {
					LogInfo("image present", "native result arrived after its request ended")
				}
			}
		})
	})
	return <-answer
}

// refuse refuses each waiting present and each later one. A present whose answer already arrived keeps that answer.
func (p *imagePresents) refuse() {
	p.mu.Lock()
	p.refused = true
	waiting := p.waiting
	p.waiting = nil
	p.mu.Unlock()
	for _, answer := range waiting {
		select {
		case answer <- errors.New(presentsRefused):
		default:
		}
	}
}

// errServiceDisconnected fails each request that waits for an answer of a persistent service when its connection ends.
var errServiceDisconnected = errors.New("persistent service disconnected before close-owner ack")

// lineOrder orders the lines that the host accepts for its sidecars.
var lineOrder atomic.Uint64

// queue stamps line with the moment at, at which it enters the write queue of a sidecar, and with its place in the order of
// acceptance.
func queue(line []byte, at time.Time) queuedLine {
	return queuedLine{bytes: line, queued: at, order: lineOrder.Add(1)}
}

// The waits of a line for a sidecar that the writer records (docs/spec/logging.md#entrances): a second in the queue
// or 10 ms in the write.
const (
	writeQueuedLimit  = time.Second
	writeBlockedLimit = 10 * time.Millisecond
)

// recordWriteWait stores the event `host.sidecar.write_wait` when line waited writeQueuedLimit or more between its queueing
// and the start of its write, or when the write from started to ended took writeBlockedLimit or more.
func recordWriteWait(name string, line queuedLine, started, ended time.Time) {
	queued, written := started.Sub(line.queued), ended.Sub(started)
	if queued < writeQueuedLimit && written < writeBlockedLimit {
		return
	}
	EmitHost(LevelInfo, "host.sidecar.write_wait", map[string]any{
		"name": name, "bytes": len(line.bytes), "queued_us": queued.Microseconds(), "write_us": written.Microseconds(),
	})
}

// ReceiveSidecarMessage records a received body and returns whether native image dispatch consumes it.
func ReceiveSidecarMessage(trace func(), handleImage func() bool) bool {
	trace()
	return handleImage()
}

// errAnswerEnded rejects a call that waits for an answer of a persistent service whose connection ends before the answer
// (docs/spec/persistent-services.md#owned-sessions).
var errAnswerEnded = errors.New("the service connection ended before the answer")

// awaitKey names an awaited reply: the sidecar, the surface of the request and its correlation identifiers as a JSON list, which is the
// list of the reply that the service answers with the same identifiers.
type awaitKey struct {
	sidecar string
	surface string
	cids    string
}

func awaitKeyOf(sidecar, surface string, cids []string) awaitKey {
	raw, _ := json.Marshal(cids) // silent: a list of strings always marshals.
	return awaitKey{sidecar: sidecar, surface: surface, cids: string(raw)}
}

// awaitedReply is the answer of a sidecar to an awaited send: the body of its reply, or the failure that the reply body states or the
// failure of the sidecar that ended the wait.
type awaitedReply struct {
	body json.RawMessage
	err  error
}

// checkSendCids refuses a correlation identifier that a request line cannot hold (docs/spec/persistent-services.md#owned-session-messages).
func checkSendCids(cids []string) error {
	for _, cid := range cids {
		for _, c := range cid {
			if c < 0x20 || c == 0x7f || c == '"' || c == '\\' {
				return fmt.Errorf("sidecarSend cids are refused: %q is empty or holds a quote, a backslash or a control character", cid)
			}
		}
		if cid == "" {
			return fmt.Errorf("sidecarSend cids are refused: %q is empty or holds a quote, a backslash or a control character", cid)
		}
	}
	return nil
}

// Disconnect closes the connection of the host to the persistent service of the sidecar as a lost connection ends it: the reader of
// the connection ends it and revives it as after any lost connection (docs/spec/persistent-services.md#service-transport).
func (c *Sidecars) Disconnect(name string) error {
	if _, persistent, ok := c.declaration(name); !ok {
		return fmt.Errorf("sidecar %s is not declared", name)
	} else if !persistent {
		return fmt.Errorf("sidecar %s is not a persistent service", name)
	}
	c.mu.Lock()
	var conn net.Conn
	if process, running := c.running[name]; running && process.persistent && !process.readEnded {
		conn = process.conn
	}
	c.mu.Unlock()
	if conn == nil {
		return fmt.Errorf("sidecar %s has no connection", name)
	}
	return conn.Close()
}

// IsPersistent tells whether the sidecar is declared as a persistent service.
func (c *Sidecars) IsPersistent(name string) bool {
	c.declarations.RLock()
	defer c.declarations.RUnlock()
	return c.persistent[name]
}

// OwnedSessions returns the owned sessions that the persistent service of the sidecar holds for the client, as the JSON array of the answer
// to the request `sessions` (docs/spec/persistent-services.md#owned-sessions). A sidecar whose service has no endpoint holds none.
func (c *Sidecars) OwnedSessions(name string) (json.RawMessage, error) {
	if name == "" {
		return nil, errors.New("sidecarSessions requires a non-empty sidecar")
	}
	request := fmt.Sprintf("%d", atomic.AddUint64(&c.nextRequest, 1))
	waiter := make(chan error, 1)
	c.mu.Lock()
	if c.stopped {
		c.mu.Unlock()
		return nil, errors.New("sidecars are stopped")
	}
	process, running := c.running[name]
	if !running {
		if !c.IsPersistent(name) {
			c.mu.Unlock()
			return nil, fmt.Errorf("sidecar %s is not a persistent service", name)
		}
		program, _, ok := c.declaration(name)
		if !ok {
			c.mu.Unlock()
			return nil, fmt.Errorf("sidecar %s is not declared", name)
		}
		endpoint := filepath.Join(c.configDir, "services", filepath.Base(program), "endpoint.json")
		if _, err := os.Stat(endpoint); errors.Is(err, os.ErrNotExist) {
			c.mu.Unlock()
			return json.RawMessage("[]"), nil
		} else if err != nil {
			c.mu.Unlock()
			return nil, fmt.Errorf("sidecar %s: read endpoint: %w", name, err)
		}
		started, _, err := c.process(name, nil)
		if err != nil {
			c.mu.Unlock()
			return nil, err
		}
		process = started
	}
	if !process.persistent {
		c.mu.Unlock()
		return nil, fmt.Errorf("sidecar %s is not a persistent service", name)
	}
	if process.readEnded {
		c.mu.Unlock()
		return nil, errAnswerEnded
	}
	process.closeWaiters[request] = waiter
	line, err := json.Marshal(map[string]string{"operation": "sessions", "request": request})
	if err != nil {
		delete(process.closeWaiters, request)
		c.mu.Unlock()
		return nil, err
	}
	line = append(line, '\n')
	select {
	case process.outbox <- queue(line, c.now()):
	default:
		delete(process.closeWaiters, request)
		c.mu.Unlock()
		return nil, fmt.Errorf("sidecar %s is not keeping up", name)
	}
	c.mu.Unlock()
	// The request ends by its answer or by the end of its connection; no time limit ends it, as for retain.
	if err := <-waiter; err != nil {
		c.mu.Lock()
		delete(process.listed, request)
		c.mu.Unlock()
		if errors.Is(err, errServiceDisconnected) {
			return nil, errAnswerEnded
		}
		return nil, err
	}
	c.mu.Lock()
	sessions, answered := process.listed[request]
	delete(process.listed, request)
	c.mu.Unlock()
	checked, err := validateSessions(sessions, answered)
	if err != nil {
		return nil, err
	}
	if err := c.recordServiceRoots(name, checked); err != nil {
		return nil, err
	}
	return checked, nil
}

// recordServiceRoots records the root of each session that the checked sessions answer of the sidecar name lists for a service surface of
// an open window, so the retains keep that session under its root (docs/spec/persistent-services.md#owned-sessions).
func (c *Sidecars) recordServiceRoots(name string, sessions json.RawMessage) error {
	var entries []struct {
		Surface string `json:"surface"`
		Root    string `json:"root"`
	}
	if err := json.Unmarshal(sessions, &entries); err != nil {
		return fmt.Errorf("invalid message: sessions: %w", err)
	}
	open := c.openWindows()
	held := map[string][]string{}
	for _, entry := range entries {
		if open(entry.Surface) {
			held[entry.Surface] = append(held[entry.Surface], entry.Root)
		}
	}
	if len(held) == 0 {
		return nil
	}
	c.mu.Lock()
	defer c.mu.Unlock()
	if c.serviceRoots[name] == nil {
		c.serviceRoots[name] = map[string]map[string]bool{}
	}
	for surface, roots := range held {
		if c.serviceRoots[name][surface] == nil {
			c.serviceRoots[name][surface] = map[string]bool{}
		}
		for _, root := range roots {
			c.serviceRoots[name][surface][root] = true
		}
	}
	return nil
}

// validateSessions checks the entries of an answer to sessions and returns the array (docs/spec/persistent-services.md#owned-sessions).
// An answer whose member sessions is missing is refused as missing.
func validateSessions(sessions json.RawMessage, answered bool) (json.RawMessage, error) {
	if !answered || len(sessions) == 0 {
		return nil, errors.New("invalid message: sessions is missing")
	}
	var list []map[string]json.RawMessage
	if err := json.Unmarshal(sessions, &list); err != nil || list == nil {
		return nil, errors.New("invalid message: sessions is not an array")
	}
	for _, entry := range list {
		for _, member := range []string{"session", "surface", "root", "creation", "plugin"} {
			var text string
			if err := json.Unmarshal(entry[member], &text); err != nil || text == "" {
				return nil, fmt.Errorf("invalid message: sessions %s is not a non-empty string", member)
			}
		}
		var size map[string]json.RawMessage
		if err := json.Unmarshal(entry["size"], &size); err != nil || size == nil {
			return nil, errors.New("invalid message: sessions size is not an object")
		}
		for _, member := range []string{"width", "height", "scale"} {
			var value float64
			if err := json.Unmarshal(size[member], &value); err != nil || !(value > 0) {
				return nil, fmt.Errorf("invalid message: sessions size.%s is not a positive number", member)
			}
		}
		var program *string
		if err := json.Unmarshal(entry["program"], &program); err != nil || (program != nil && !slices.Contains([]string{"idle", "working", "blocked"}, *program)) {
			return nil, errors.New("invalid message: sessions program is not idle, working, blocked or null")
		}
		var params *map[string]json.RawMessage
		if err := json.Unmarshal(entry["params"], &params); err != nil {
			return nil, errors.New("invalid message: sessions params is not an object or null")
		}
		// The input of a session whose open declared it: {steer, sendNow?}, each a non-empty text; an entry without input has none.
		if raw, listed := entry["input"]; listed && !sessionInput(raw) {
			return nil, errors.New("invalid message: sessions input is not {steer, sendNow?} with non-empty texts")
		}
		// A member that is not a JSON boolean is refused; null and a missing member are not booleans (docs/spec/persistent-services.md#owned-sessions).
		for _, flag := range []string{"deferred", "started"} {
			if value := strings.TrimSpace(string(entry[flag])); value != "true" && value != "false" {
				return nil, fmt.Errorf("invalid message: sessions %s is not a boolean", flag)
			}
		}
	}
	return sessions, nil
}

// sessionInput tells whether raw is the input of an owned session: an object of steer and an optional sendNow, each a non-empty
// string, and no other member (docs/spec/persistent-services.md#owned-sessions).
func sessionInput(raw json.RawMessage) bool {
	var members map[string]json.RawMessage
	if err := json.Unmarshal(raw, &members); err != nil || members == nil {
		return false
	}
	if _, steered := members["steer"]; !steered {
		return false
	}
	for name, value := range members {
		var text string
		if (name != "steer" && name != "sendNow") || json.Unmarshal(value, &text) != nil || text == "" {
			return false
		}
	}
	return true
}

// awaitSend sends a request that awaits its reply: it registers the waiter of cids for surface before send queues the line, so a reply
// that comes at once finds it, and it answers with the body of the reply that names the same identifiers. A reply body whose member
// error states a failure rejects the call with it (docs/spec/persistent-services.md#owned-session-messages).
func (c *Sidecars) awaitSend(ctx context.Context, sidecar, surface string, cids []string, send func() error) (json.RawMessage, error) {
	if len(cids) == 0 {
		return nil, errors.New("sidecarSend answer requires cids")
	}
	if err := checkSendCids(cids); err != nil {
		return nil, err
	}
	if !c.IsPersistent(sidecar) {
		return nil, errors.New("sidecarSend answer requires a persistent sidecar")
	}
	key := awaitKeyOf(sidecar, surface, cids)
	waiter, err := c.expectReply(key)
	if err != nil {
		return nil, err
	}
	if err := send(); err != nil {
		c.forgetReply(key)
		return nil, err
	}
	select {
	case answer := <-waiter:
		return answer.body, answer.err
	case <-ctx.Done():
		c.dropReply(key)
		return nil, ctx.Err()
	}
}

// expectReply registers the waiter of key. A waiting request with the same surface, sidecar and identifiers is refused.
func (c *Sidecars) expectReply(key awaitKey) (chan awaitedReply, error) {
	c.mu.Lock()
	defer c.mu.Unlock()
	if _, waiting := c.awaited[key]; waiting {
		return nil, fmt.Errorf("sidecarSend answer cids already wait for surface %s", key.surface)
	}
	waiter := make(chan awaitedReply, 1)
	c.awaited[key] = waiter
	return waiter, nil
}

// forgetReply removes the waiter of key when its send was not queued.
func (c *Sidecars) forgetReply(key awaitKey) {
	c.mu.Lock()
	defer c.mu.Unlock()
	delete(c.awaited, key)
}

// dropReply keeps the reply of key that arrives after the call ended, so that the reply is logged as late.
func (c *Sidecars) dropReply(key awaitKey) {
	c.mu.Lock()
	defer c.mu.Unlock()
	if _, waiting := c.awaited[key]; waiting {
		delete(c.awaited, key)
		c.dropped[key] = true
	}
}

// deliverReply answers the waiter of the reply from sidecar for surface with the identifiers cids.
func (c *Sidecars) deliverReply(sidecar, surface string, cids []string, body json.RawMessage) {
	key := awaitKeyOf(sidecar, surface, cids)
	c.mu.Lock()
	waiter, waiting := c.awaited[key]
	if waiting {
		delete(c.awaited, key)
	}
	late := c.dropped[key]
	if late {
		delete(c.dropped, key)
	}
	c.mu.Unlock()
	if late {
		LogInfo("sidecar "+sidecar, "the sidecarSend reply arrived after its request ended")
	}
	if waiting {
		waiter <- awaitedReply{body: body, err: replyFailure(body)}
	}
}

// replyFailure returns the failure that a reply body states in its member error: a string as it is, another value as its JSON text.
func replyFailure(body json.RawMessage) error {
	var failed struct {
		Error json.RawMessage `json:"error"`
	}
	if err := json.Unmarshal(body, &failed); err != nil || len(failed.Error) == 0 || string(failed.Error) == "null" {
		return nil
	}
	var text string
	if err := json.Unmarshal(failed.Error, &text); err != nil {
		return errors.New(string(failed.Error))
	}
	return errors.New(text)
}

// failAwaited ends the waiters of sidecar with err, because the sidecar failed or its connection ended before the reply.
func (c *Sidecars) failAwaited(sidecar string, err error) {
	c.mu.Lock()
	var waiters []chan awaitedReply
	for key, waiter := range c.awaited {
		if key.sidecar == sidecar {
			delete(c.awaited, key)
			waiters = append(waiters, waiter)
		}
	}
	for key := range c.dropped {
		if key.sidecar == sidecar {
			delete(c.dropped, key)
		}
	}
	c.mu.Unlock()
	for _, waiter := range waiters {
		waiter <- awaitedReply{err: err}
	}
}
