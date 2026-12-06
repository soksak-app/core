package host

// The `log` call of a document (docs/spec/logging.md#writers): the workbench, and a view page through `runtime.log`, relays a
// batch of events. The host validates the whole batch before it writes any event, then stores every event in the layer of its
// writer or `plugin`, the one that its name starts with, with the member that names the writing document and the clocks and the
// correlation identifiers the document gave it. The document asks for the clocks of the host with the action `clock`, so it
// can convert its own clock to them.

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"slices"
	"strconv"
	"strings"
	"time"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// documentWriter is the writer of a batch: the layer of its own events and the member that names it on each event, with the
// error that a missing member is refused with.
type documentWriter struct {
	layer, member, missing string
}

// workbenchWriter writes the events of the workbench, named by the start of the workbench; viewPageWriter writes the events of
// a view page, named by its page identity (docs/spec/logging.md#event).
var (
	workbenchWriter = documentWriter{layer: "workbench", member: "start", missing: "start must name the start of the workbench that wrote the event"}
	viewPageWriter  = documentWriter{layer: "page", member: "page", missing: "page must name the document that wrote the event"}
)

// writerMembers names the writer that each member names.
var writerMembers = map[string]string{"start": "the workbench", "page": "a view page"}

// relayedEvent is one validated event of a document batch.
type relayedEvent struct {
	tsMicros int64
	monoNs   uint64
	cids     []string
	level    Level
	event    string
	fields   json.RawMessage
	// layer is the layer of the writer or `plugin`, the prefix of the name of the event.
	layer string
	// page is the page identity of the view page and start the start of the workbench that wrote the event; the member of
	// the writer is set and the other is empty (docs/spec/logging.md#event).
	page, start string
	// record is the record of the writer that the event carries, when it is a `<layer>.record.<level>` event.
	record *Entry
}

// ClockReading is the answer to the action `clock`: the clocks of the host at the time of the call.
type ClockReading struct {
	TsMicros int64  `json:"ts_us"`
	MonoNs   uint64 `json:"mono_ns"`
}

// LogReply is the answer of the `log` call: the lines `<level> workbench <where>: <text>` of the records of the workbench in a
// batch or of the transcript line of a `transcript` request, which the host shows in the transcript of the window, the clocks of a `clock`
// request, or the classes of the policy in force of a `policy-read` request.
type LogReply struct {
	Lines   []string
	Clock   *ClockReading
	Classes map[string]string
}

// LogCommand answers a `clock` request with the clocks of the host and stores nothing. It validates a batch request of the
// workbench, queues its events into the writer of the host, and returns the lines of the records of the workbench in it.
func LogCommand(log *EventLog, request map[string]any) (LogReply, error) {
	action, ok := request["action"].(string)
	if !ok {
		return LogReply{}, fmt.Errorf("action must be batch, clock, policy, policy-read or transcript")
	}
	if action == "clock" {
		return LogReply{Clock: &ClockReading{TsMicros: time.Now().UnixMicro(), MonoNs: monotonicNanos()}}, nil
	}
	if action == "policy" {
		return LogReply{}, setLogPolicy(log, request)
	}
	if action == "policy-read" {
		return LogReply{Classes: log.Policy().Classes()}, nil
	}
	if action == "transcript" {
		return transcriptLine(log, request)
	}
	if action != "batch" {
		return LogReply{}, fmt.Errorf("action must be batch, clock, policy, policy-read or transcript, not %q", action)
	}
	lines, err := logBatch(log, request, workbenchWriter)
	return LogReply{Lines: lines}, err
}

// transcriptLine stores the transcript line of a host call of the workbench as the record `workbench.record.info` with the place
// `workbench`, cut to RecordTextBytes like every record, and answers the whole line, which the host sends to the connections that
// enabled the diagnostic transcript of the window. A batch record carries only the text that the workbench cut to the bound, so
// the whole line of a long call travels in this request (docs/spec/logging.md#bounds).
func transcriptLine(log *EventLog, request map[string]any) (LogReply, error) {
	start, ok := request["start"].(string)
	if !ok || start == "" {
		return LogReply{}, fmt.Errorf("start must name the start of the workbench that wrote the line")
	}
	line, ok := request["line"].(string)
	if !ok || line == "" {
		return LogReply{}, fmt.Errorf("line must be a non-empty string")
	}
	text, cut := sok.CutText(line, RecordTextBytes)
	record := map[string]any{"where": "workbench", "text": text}
	if cut {
		record["truncated"] = true
	}
	fields, err := json.Marshal(record)
	if err != nil {
		return LogReply{}, fmt.Errorf("the transcript record cannot be serialized: %w", err)
	}
	if _, err := log.EmitRelayed(RelayedEvent{TsMicros: time.Now().UnixMicro(), MonoNs: monotonicNanos(), Layer: "workbench", Start: start,
		Level: LevelInfo, Event: "workbench.record.info", Fields: fields}); err != nil {
		return LogReply{}, err
	}
	return LogReply{Lines: []string{Entry{Level: "info", Layer: "workbench", Where: "workbench", Text: line}.Line()}}, nil
}

func logBatch(log *EventLog, request map[string]any, writer documentWriter) ([]string, error) {
	items, ok := request["events"].([]any)
	if !ok {
		return nil, fmt.Errorf("events must be an array")
	}
	events := make([]relayedEvent, 0, len(items))
	for index, item := range items {
		event, err := relayedEventOf(item, writer)
		if err != nil {
			return nil, fmt.Errorf("events[%d]: %w", index, err)
		}
		events = append(events, event)
	}
	for index, event := range events {
		if _, err := log.EmitRelayed(RelayedEvent{TsMicros: event.tsMicros, MonoNs: event.monoNs, Layer: event.layer, Page: event.page, Start: event.start, Level: event.level,
			Event: event.event, Cids: event.cids, Fields: event.fields}); err != nil {
			// The batch was validated as a whole, so a refusal here is a defect of the validation; nothing is written
			// after it.
			return nil, fmt.Errorf("events[%d]: %w", index, err)
		}
	}
	var lines []string
	for _, event := range events {
		if event.record != nil {
			lines = append(lines, event.record.Line())
		}
	}
	return lines, nil
}

var errBadCids = errors.New("cids must be an array of non-empty strings without a quote, a backslash or a control character")

func relayedEventOf(item any, writer documentWriter) (relayedEvent, error) {
	object, ok := item.(map[string]any)
	if !ok {
		return relayedEvent{}, fmt.Errorf("the event must be an object")
	}
	ts, ok := object["ts_us"].(float64)
	if !ok || ts <= 0 || ts != math.Trunc(ts) {
		return relayedEvent{}, fmt.Errorf("ts_us must be a positive integer")
	}
	mono, ok := object["mono_ns"].(float64)
	if !ok || mono <= 0 || mono != math.Trunc(mono) {
		return relayedEvent{}, fmt.Errorf("mono_ns must be a positive integer")
	}
	level, ok := object["level"].(string)
	if !ok || !slices.Contains([]Level{LevelError, LevelWarn, LevelInfo, LevelDebug, LevelTrace}, Level(level)) {
		return relayedEvent{}, fmt.Errorf("level must be one of error, warn, info, debug, trace")
	}
	name, ok := object["event"].(string)
	if !ok || name == "" {
		return relayedEvent{}, fmt.Errorf("event must be a name")
	}
	fields, ok := object["fields"].(map[string]any)
	if !ok {
		return relayedEvent{}, fmt.Errorf("fields must be an object")
	}
	text, err := json.Marshal(fields)
	if err != nil {
		return relayedEvent{}, fmt.Errorf("fields cannot be serialized: %w", err)
	}
	var cids []string
	if present, found := object["cids"]; found {
		list, isList := present.([]any)
		if !isList {
			return relayedEvent{}, errBadCids
		}
		for _, item := range list {
			cid, isString := item.(string)
			if !isString {
				return relayedEvent{}, errBadCids
			}
			cids = append(cids, cid)
		}
		if sok.CheckCids(cids) != nil {
			return relayedEvent{}, errBadCids
		}
	}
	var layer string
	switch {
	case strings.HasPrefix(name, writer.layer+"."):
		layer = writer.layer
	case strings.HasPrefix(name, "plugin."):
		layer = "plugin"
	default:
		return relayedEvent{}, fmt.Errorf("the event %q does not start with %s. or plugin.", name, writer.layer)
	}
	for _, member := range []string{"page", "start"} {
		if _, present := object[member]; present && member != writer.member {
			return relayedEvent{}, fmt.Errorf("%s is not a member of an event of %s", member, writerMembers[writer.member])
		}
	}
	named, ok := object[writer.member].(string)
	if !ok || named == "" {
		return relayedEvent{}, errors.New(writer.missing)
	}
	var page, start string
	if writer.member == "start" {
		start = named
	} else {
		page = named
	}
	var record *Entry
	if strings.HasPrefix(name, writer.layer+".record.") {
		where, okWhere := fields["where"].(string)
		body, okText := fields["text"].(string)
		if !okWhere || !okText {
			return relayedEvent{}, fmt.Errorf("fields where and text must be strings")
		}
		record = &Entry{Level: level, Layer: writer.layer, Where: where, Text: body}
	}
	return relayedEvent{tsMicros: int64(ts), monoNs: uint64(mono), cids: cids, level: Level(level), event: name, fields: text, layer: layer, page: page, start: start, record: record}, nil
}

// Log relays a batch of events of the workbench to the event writer of the host and shows its records in the transcript of the
// window; it stores the line of a `transcript` request and shows it whole in the transcript. It answers a `clock` request with the clocks of the host, a `policy-read` request with `{classes}` of the policy in force,
// and a batch with nothing.
func (h *Host) Log(ctx context.Context, requestJSON json.RawMessage) (any, error) {
	request, err := argument[map[string]any]("request", requestJSON)
	if err != nil {
		return nil, err
	}
	s, err := h.surface(ctx)
	if err != nil {
		return nil, err
	}
	return h.logOf(s, request)
}

// logOf answers the request of Log of a document of the window s: the main page through its binding or an additional document through
// the native bridge (docs/spec/logging.md#policy).
func (h *Host) logOf(s *Surfaces, request map[string]any) (any, error) {
	if h.events == nil {
		return nil, fmt.Errorf("the event writer is not running")
	}
	reply, err := LogCommand(h.events, request)
	if err != nil {
		return nil, err
	}
	for _, line := range reply.Lines {
		s.log(line)
	}
	if reply.Classes != nil {
		return map[string]any{"classes": reply.Classes}, nil
	}
	if reply.Clock != nil {
		return reply.Clock, nil
	}
	return nil, nil
}

const viewLogFailureCode = -32000

const viewLogFieldsLimitBytes = 65536

// validViewTimeOrigin reports whether value is the performance.timeOrigin of a document: a positive finite number.
func validViewTimeOrigin(value float64) bool {
	return value > 0 && !math.IsNaN(value) && !math.IsInf(value, 0)
}

// viewLogRequest answers the runtime.log call of the view of surface: the host writes the request to its event writer and posts the
// reply to the ready document of the call.
func (s *Surfaces) viewLogRequest(surface, plugin string, generation uint64, call map[string]any) error {
	answer, err := s.answerViewLog(surface, plugin, generation, call)
	if err != nil || answer == nil {
		return err
	}
	return s.postViewLogReply(surface, answer)
}

// viewLogAnswer is the answer to a runtime.log call: the document that made the call, the reply message that goes to it, and the
// failure of the request, which the reply carries as its error.
type viewLogAnswer struct {
	generation uint64
	document   string
	message    map[string]any
	requestErr error
}

// answerViewLog carries out the runtime.log call of the view of surface and returns its answer. A call whose plugin or generation is not
// the current view of surface is refused with an error that names the plugin and generation of the view that was found, so the records
// it carries are reported rather than dropped.
func (s *Surfaces) answerViewLog(surface, plugin string, generation uint64, call map[string]any) (*viewLogAnswer, error) {
	channel, ok := s.documents.view(surface)
	if !ok {
		return nil, fmt.Errorf("%s: runtime.log of plugin %s generation %d: the surface has no view", surface, plugin, generation)
	}
	if channel.plugin != plugin || channel.generation != generation {
		return nil, fmt.Errorf("%s: runtime.log of plugin %s generation %d: the view of %s has plugin %s generation %d",
			surface, plugin, generation, surface, channel.plugin, channel.generation)
	}
	if channel.document == "" || channel.timeOrigin == 0 {
		return nil, fmt.Errorf("%s: runtime.log has no ready document", surface)
	}
	if s.host == nil || s.host.events == nil {
		return nil, fmt.Errorf("%s: runtime.log event writer is not running", surface)
	}
	id, ok := call["id"].(uint64)
	if !ok {
		return nil, fmt.Errorf("%s: runtime.log call has no integer id", surface)
	}
	params, ok := call["params"].(json.RawMessage)
	if !ok || len(params) == 0 {
		return viewLogReply(surface, generation, channel.document, id, nil,
			fmt.Errorf("runtime.log params must be an object"))
	}
	var request map[string]any
	if err := json.Unmarshal(params, &request); err != nil || request == nil {
		if err == nil {
			err = errors.New("params must be an object")
		}
		return viewLogReply(surface, generation, channel.document, id, nil,
			fmt.Errorf("runtime.log params are invalid: %w", err))
	}
	requestReply, err := viewLogCommand(s.host.events, plugin, surface, channel.document, channel.timeOrigin, request)
	if err != nil {
		return viewLogReply(surface, generation, channel.document, id, nil, err)
	}
	var result any
	if requestReply.Clock != nil {
		result = requestReply.Clock
	}
	return viewLogReply(surface, generation, channel.document, id, result, nil)
}

// viewLogReply returns the answer that carries result as the reply of the call id, or the failure of its request as the error of the
// reply.
func viewLogReply(surface string, generation uint64, document string, id uint64, result any, requestErr error) (*viewLogAnswer, error) {
	var reply ViewReplyRequest
	if requestErr != nil {
		reply = ViewReplyRequest{Page: document, Surface: surface, Generation: generation, ID: id,
			Error: &ViewReplyError{Code: viewLogFailureCode, Message: requestErr.Error()}}
	} else {
		data, err := json.Marshal(result)
		if err != nil {
			return nil, fmt.Errorf("%s: encode runtime.log reply: %w", surface, err)
		}
		reply = ViewReplyRequest{Page: document, Surface: surface, Generation: generation, ID: id, Result: data}
	}
	message, err := ViewReplyMessage(reply)
	if err != nil {
		return nil, err
	}
	return &viewLogAnswer{generation: generation, document: document, message: message, requestErr: requestErr}, nil
}

// postViewLogReply posts the reply of the answer to the document that made the call. A reply of a document that navigated meanwhile is
// not posted.
func (s *Surfaces) postViewLogReply(surface string, answer *viewLogAnswer) error {
	posted, stale, postErr := s.postViewDocumentGeneration(surface, answer.generation, answer.document, answer.message)
	if stale {
		return nil
	}
	if postErr != nil {
		postErr = fmt.Errorf("%s: post runtime.log reply: %w", surface, postErr)
		if answer.requestErr != nil {
			return errors.Join(answer.requestErr, postErr)
		}
		return postErr
	}
	if !posted {
		return fmt.Errorf("%s: runtime.log reply has no ready document", surface)
	}
	return nil
}

// postViewDocumentGeneration checks the ready document identity and generation in the UI task that posts the reply.
func (s *Surfaces) postViewDocumentGeneration(surface string, generation uint64, document string, message map[string]any) (bool, bool, error) {
	var posted, stale bool
	var postErr error
	s.invoke(func() {
		var post viewPost
		post, stale, postErr = s.planViewDocumentPost(surface, generation, document, message)
		if stale || postErr != nil {
			return
		}
		if viewPostFault() || !system.PostDocument(post.handle, post.text) {
			postErr = fmt.Errorf("the view document refused the message")
			return
		}
		posted = true
	})
	return posted, stale, postErr
}

// planViewDocumentPost returns the post of message to the view of surface when its channel still has generation and the ready
// document, with the field sok 1. stale is true for a view of another generation or document. It runs on the UI thread.
func (s *Surfaces) planViewDocumentPost(surface string, generation uint64, document string, message map[string]any) (post viewPost, stale bool, err error) {
	message["sok"] = viewChannelMarker
	data, err := json.Marshal(message)
	if err != nil {
		return viewPost{}, false, err
	}
	channel, ok := s.documents.view(surface)
	if !ok || channel.generation != generation || channel.document != document {
		return viewPost{}, true, nil
	}
	handle, err := s.documents.Get(DocumentKey{Surface: surface, Name: viewRegionName})
	if err != nil {
		return viewPost{}, false, err
	}
	return viewPost{handle: handle, text: string(data)}, false, nil
}

func viewLogCommand(log *EventLog, plugin, surface, page string, timeOrigin float64, request map[string]any) (LogReply, error) {
	action, ok := request["action"].(string)
	if !ok {
		return LogReply{}, errors.New("runtime.log action must be batch or clock")
	}
	switch action {
	case "clock":
		if len(request) != 1 {
			return LogReply{}, errors.New("runtime.log clock request accepts only action")
		}
	case "batch":
		if len(request) != 2 {
			return LogReply{}, errors.New("runtime.log batch request accepts only action and events")
		}
		if err := validateViewLogBatch(plugin, surface, page, timeOrigin, request); err != nil {
			return LogReply{}, err
		}
		var err error
		request, err = withViewSurface(request, plugin, surface)
		if err != nil {
			return LogReply{}, err
		}
	default:
		return LogReply{}, fmt.Errorf("runtime.log action must be batch or clock, not %q", action)
	}
	return viewPageCommand(log, request)
}

// viewPageCommand answers a validated `runtime.log` request of a view page: a `clock` request with the clocks of the host, and a
// batch by queuing its events in the layer `page` or `plugin` with the page identity of the view page.
func viewPageCommand(log *EventLog, request map[string]any) (LogReply, error) {
	if request["action"] == "clock" {
		return LogReply{Clock: &ClockReading{TsMicros: time.Now().UnixMicro(), MonoNs: monotonicNanos()}}, nil
	}
	lines, err := logBatch(log, request, viewPageWriter)
	return LogReply{Lines: lines}, err
}

func validateViewLogBatch(plugin, surface, page string, timeOrigin float64, request map[string]any) error {
	items, ok := request["events"].([]any)
	if !ok {
		return errors.New("events must be an array")
	}
	if page == "" || !validViewTimeOrigin(timeOrigin) {
		return errors.New("the registered view document has no page identity and positive finite time origin")
	}
	for index, item := range items {
		event, ok := item.(map[string]any)
		if !ok {
			return fmt.Errorf("events[%d]: the event must be an object", index)
		}
		eventPage, ok := event["page"].(string)
		if !ok {
			return fmt.Errorf("events[%d]: page must name the document that wrote the event", index)
		}
		if eventPage != page {
			return fmt.Errorf("events[%d]: page %s does not match the ready view page %s", index, strconv.Quote(eventPage), strconv.Quote(page))
		}
		name, ok := event["event"].(string)
		if !ok || name == "" {
			return fmt.Errorf("events[%d]: event must be a name", index)
		}
		fields, ok := event["fields"].(map[string]any)
		if !ok {
			return fmt.Errorf("events[%d]: fields must be an object", index)
		}
		switch name {
		case "page.start":
			started, ok := fields["time_origin"].(float64)
			if !ok {
				return fmt.Errorf("events[%d]: page.start time_origin must be a number", index)
			}
			if started != timeOrigin {
				return fmt.Errorf("events[%d]: page.start time_origin %s does not match the time origin %s of the ready view document %s", index,
					strconv.FormatFloat(started, 'f', -1, 64), strconv.FormatFloat(timeOrigin, 'f', -1, 64), strconv.Quote(page))
			}
			if url, ok := fields["url"].(string); !ok || url == "" {
				return fmt.Errorf("events[%d]: page.start url must be non-empty text", index)
			}
		case "page.log.clock", "page.log.dropped":
		case "page.theme.applied":
			// The record names the scheme that the view applied and its source; the host adds the surface of the view.
			if scheme, ok := fields["scheme"].(string); !ok || scheme == "" {
				return fmt.Errorf("events[%d]: page.theme.applied scheme must be non-empty text", index)
			}
			if source := fields["source"]; source != "start" && source != "host" {
				return fmt.Errorf("events[%d]: page.theme.applied source must be start or host, not %s", index, jsonTextOf(source))
			}
			if _, present := fields["surface"]; present {
				return fmt.Errorf("events[%d]: page.theme.applied cannot set its owning surface", index)
			}
		default:
			prefix := "plugin." + plugin + "."
			if !strings.HasPrefix(name, prefix) || len(name) == len(prefix) {
				return fmt.Errorf("events[%d]: event %q is not a record of plugin %q or an allowed page record", index, name, plugin)
			}
			if _, present := fields["surface"]; present {
				return fmt.Errorf("events[%d]: plugin event %q cannot set its owning surface", index, name)
			}
		}
	}
	return nil
}

func withViewSurface(request map[string]any, plugin, surface string) (map[string]any, error) {
	copyRequest := make(map[string]any, len(request))
	for key, value := range request {
		copyRequest[key] = value
	}
	items := request["events"].([]any)
	copyEvents := make([]any, len(items))
	for index, item := range items {
		event := item.(map[string]any)
		copyEvent := make(map[string]any, len(event))
		for key, value := range event {
			copyEvent[key] = value
		}
		name := event["event"].(string)
		prefix := "plugin." + plugin + "."
		if name == "page.theme.applied" {
			copyFields := map[string]any{"surface": surface}
			for key, value := range event["fields"].(map[string]any) {
				copyFields[key] = value
			}
			copyEvent["fields"] = copyFields
		} else if strings.HasPrefix(name, prefix) && len(name) > len(prefix) {
			fields := event["fields"].(map[string]any)
			copyFields := make(map[string]any, len(fields)+1)
			for key, value := range fields {
				copyFields[key] = value
			}
			copyFields["surface"] = surface
			text, produced, err := sok.BoundedMarshal(copyFields, viewLogFieldsLimitBytes)
			if err != nil {
				return nil, fmt.Errorf("events[%d].fields cannot be serialized: %w", index, err)
			}
			if produced > 0 {
				// silent: truncated already reports field loss; the additional head cut count is not part of the event contract.
				head, _ := sok.CutText(text, EventHeadBytes)
				copyFields = map[string]any{"head": head, "truncated": true, "surface": surface}
			}
			copyEvent["fields"] = copyFields
		}
		copyEvents[index] = copyEvent
	}
	copyRequest["events"] = copyEvents
	return copyRequest, nil
}

// viewTimeOriginText is the time origin of a view.ready message for an error: the number, or absent.
func viewTimeOriginText(value *float64) string {
	if value == nil {
		return "absent"
	}
	return strconv.FormatFloat(*value, 'g', -1, 64)
}
