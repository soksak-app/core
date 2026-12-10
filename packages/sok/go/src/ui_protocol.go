package sok

// The reader of the plugin UI protocol (docs/spec/plugin-ui.md): it checks the messages ui.state, ui.patch and
// ui.rows.reply of a service and applies them to the surface state that core holds. It holds the rules of the page
// reader (packages/plugin-api/ui-protocol.js) in the same check order with the same texts and reasons; the readers
// replay docs/spec/cases/plugin-ui-protocol.json. A refusal returns a *UIRefusal and leaves the surface state as it
// was. Values are those that encoding/json decodes into any: map[string]any, []any, float64, string, bool and nil.

import (
	"math"
	"regexp"
	"sort"
	"strconv"
	"strings"
)

// UIVocabulary is the vocabulary version of core, `vocabulary` of docs/spec/plugin-ui.json.
const UIVocabulary = "1.0"

// UICaps are the caps of docs/spec/plugin-ui.json.
type UICaps struct {
	Nodes, StateBytes, PatchOps, WindowRows int
}

// DefaultUICaps are the caps of docs/spec/plugin-ui.json.
var DefaultUICaps = UICaps{Nodes: 5000, StateBytes: 4194304, PatchOps: 4096, WindowRows: 512}

// UIRow is a held row of a list: its unique key and its JSON value.
type UIRow struct {
	Key   string
	Value any
}

// UIWindow is the one window that core holds of a list.
type UIWindow struct {
	Length, From int
	Rows         []UIRow
}

// UISurface is the surface state of a mounted spec surface.
type UISurface struct {
	Revision int64
	State    map[string]any
	Lists    map[string]*UIWindow
	Inert    bool
}

// NewUISurface returns a new surface state: revision 0, an empty state, no list, live.
func NewUISurface() *UISurface {
	return &UISurface{State: map[string]any{}, Lists: map[string]*UIWindow{}}
}

// UIReply is the reply {outcome, current} of a message.
type UIReply struct {
	Outcome string
	Current int64
}

// UIRefusal is a refusal of a message: Reason is the key that core.ui.load counts, Text the text of the spec.
type UIRefusal struct {
	Reason, Text string
}

func (r *UIRefusal) Error() string { return r.Text }

func uiRefuse(reason, text string) *UIRefusal { return &UIRefusal{Reason: reason, Text: text} }

// uiOpError is the failure of one patch op; the patch refuses it as `op <index>: <text>`.
type uiOpError string

const (
	uiMaxInteger  = 9007199254740991
	uiStateParams = "view call ui.state params must be {surface, revision, state, lists?}"
	uiPatchParams = "view call ui.patch params must be {surface, base, revision, ops}"
	uiRowsParams  = "view call ui.rows.reply params must be {surface, list, revision, from, rows}"
	uiOpShape     = " must be one of add, remove, replace, move, rows.insert, rows.remove, rows.set with their members"
)

var (
	uiListName  = regexp.MustCompile(`^[a-z0-9][a-z0-9-]{0,63}$`)
	uiOpMembers = map[string][]string{
		"add":         {"op", "path", "value"},
		"remove":      {"op", "path"},
		"replace":     {"op", "path", "value"},
		"move":        {"op", "from", "path"},
		"rows.insert": {"op", "list", "at", "rows"},
		"rows.remove": {"op", "list", "at", "count"},
		"rows.set":    {"op", "list", "key", "value"},
	}
)

func uiItoa(n int64) string { return strconv.FormatInt(n, 10) }

// uiCount reports whether value is an integer from 0 to 2^53 - 1, and returns it.
func uiCount(value any) (int64, bool) {
	f, ok := value.(float64)
	if !ok || math.IsNaN(f) || math.IsInf(f, 0) || f != math.Trunc(f) || f < 0 || f > uiMaxInteger {
		return 0, false
	}
	return int64(f), true
}

func uiHasExactly(value any, required []string, optional ...string) bool {
	object, ok := value.(map[string]any)
	if !ok {
		return false
	}
	for _, name := range required {
		if _, ok := object[name]; !ok {
			return false
		}
	}
	for name := range object {
		known := false
		for _, n := range required {
			if n == name {
				known = true
			}
		}
		for _, n := range optional {
			if n == name {
				known = true
			}
		}
		if !known {
			return false
		}
	}
	return true
}

func uiIsRow(row any) bool {
	if !uiHasExactly(row, []string{"key", "value"}) {
		return false
	}
	_, ok := row.(map[string]any)["key"].(string)
	return ok
}

func uiSortedNames(object map[string]any) []string {
	names := make([]string, 0, len(object))
	for name := range object {
		names = append(names, name)
	}
	sort.Strings(names)
	return names
}

// UIValueSize is the size of a JSON value by the counting rule of plugin-ui.md "Caps".
func UIValueSize(v any) int {
	switch value := v.(type) {
	case nil:
		return 4
	case bool:
		if value {
			return 4
		}
		return 5
	case string:
		return 2 + len(value)
	case []any:
		size := 2 + max(0, len(value)-1)
		for _, element := range value {
			size += UIValueSize(element)
		}
		return size
	case map[string]any:
		size := 2 + max(0, len(value)-1)
		for name, member := range value {
			size += 2 + len(name) + 1 + UIValueSize(member)
		}
		return size
	default:
		return 8
	}
}

// UISurfaceBytes is the bytes of a surface state: its state and the key and value of each held row.
func UISurfaceBytes(s *UISurface) int {
	size := UIValueSize(s.State)
	for _, window := range s.Lists {
		for _, row := range window.Rows {
			size += 2 + len(row.Key) + UIValueSize(row.Value)
		}
	}
	return size
}

func uiFirstTwiceRows(rows []UIRow) (string, bool) {
	seen := map[string]bool{}
	for _, row := range rows {
		if seen[row.Key] {
			return row.Key, true
		}
		seen[row.Key] = true
	}
	return "", false
}

// uiRowsOf copies checked rows ({key, value} objects) into held rows.
func uiRowsOf(rows []any) []UIRow {
	held := make([]UIRow, len(rows))
	for i, row := range rows {
		object := row.(map[string]any)
		held[i] = UIRow{Key: object["key"].(string), Value: object["value"]}
	}
	return held
}

func uiCheckWindow(surface, name string, value any) *UIRefusal {
	if !uiListName.MatchString(name) {
		return uiRefuse("shape", "ui "+surface+": list name "+name+" must match ^[a-z0-9][a-z0-9-]{0,63}$")
	}
	shape := uiRefuse("shape", "ui "+surface+": list "+name+" window must be {length, from, rows}")
	if !uiHasExactly(value, []string{"length", "from", "rows"}) {
		return shape
	}
	window := value.(map[string]any)
	length, ok1 := uiCount(window["length"])
	from, ok2 := uiCount(window["from"])
	rows, ok3 := window["rows"].([]any)
	if !ok1 || !ok2 || !ok3 || from > length {
		return shape
	}
	for index, row := range rows {
		if !uiIsRow(row) {
			return uiRefuse("shape", "ui "+surface+": list "+name+" row "+strconv.Itoa(index)+" must be {key, value}")
		}
	}
	end := from + int64(len(rows))
	if end > length {
		return uiRefuse("shape", "ui "+surface+": list "+name+" rows "+uiItoa(from)+".."+uiItoa(end)+" exceed the length "+uiItoa(length))
	}
	if twice, ok := uiFirstTwiceRows(uiRowsOf(rows)); ok {
		return uiRefuse("shape", "ui "+surface+": list "+name+" holds the key "+twice+" twice")
	}
	return nil
}

func uiCheckBytes(surface *UISurface, name string, maxBytes int) *UIRefusal {
	if bytes := UISurfaceBytes(surface); bytes > maxBytes {
		return uiRefuse("stateBytes", "ui "+name+": state of "+strconv.Itoa(bytes)+" bytes exceeds "+strconv.Itoa(maxBytes))
	}
	return nil
}

// --- the undo log ---

const (
	uiEntrySurface = iota
	uiEntryRevision
	uiEntryList
	uiEntryArrayInserted
	uiEntryArrayRemoved
	uiEntryArraySet
	uiEntryObjectSet
)

type uiEntry struct {
	kind     int
	surface  UISurface // uiEntrySurface: the fields of before
	revision int64     // uiEntryRevision
	window   *UIWindow // uiEntryList
	saved    UIWindow  // uiEntryList: the fields of before
	tokens   []string  // state entries: the container of the changed member
	index    int       // array entries
	key      string    // uiEntryObjectSet
	hasOld   bool      // uiEntryObjectSet: whether the member existed
	old      any
}

func uiUndo(surface *UISurface, log []uiEntry) {
	for i := len(log) - 1; i >= 0; i-- {
		entry := log[i]
		switch entry.kind {
		case uiEntryList:
			*entry.window = entry.saved
		case uiEntrySurface:
			*surface = entry.surface
		case uiEntryRevision:
			surface.Revision = entry.revision
		default:
			uiUndoState(surface.State, entry)
		}
	}
}

func uiApplyState(surface *UISurface, params any, caps UICaps, maxBytes int) (UIReply, []uiEntry, *UIRefusal) {
	if !uiHasExactly(params, []string{"surface", "revision", "state"}, "lists") {
		return UIReply{}, nil, uiRefuse("shape", uiStateParams)
	}
	object := params.(map[string]any)
	name, ok := object["surface"].(string)
	revision, okRevision := uiCount(object["revision"])
	state, okState := object["state"].(map[string]any)
	lists := map[string]any{}
	okLists := true
	if raw, present := object["lists"]; present {
		lists, okLists = raw.(map[string]any)
	}
	if !ok || name == "" || !okRevision || !okState || !okLists {
		return UIReply{}, nil, uiRefuse("shape", uiStateParams)
	}
	names := uiSortedNames(lists)
	for _, list := range names {
		if refusal := uiCheckWindow(name, list, lists[list]); refusal != nil {
			return UIReply{}, nil, refusal
		}
	}
	if revision <= surface.Revision {
		return UIReply{Outcome: "unchanged", Current: surface.Revision}, nil, nil
	}
	for _, list := range names {
		count := len(lists[list].(map[string]any)["rows"].([]any))
		if count > caps.WindowRows {
			return UIReply{}, nil, uiRefuse("windowRows", "ui "+name+": list "+list+" window of "+strconv.Itoa(count)+" rows exceeds "+strconv.Itoa(caps.WindowRows))
		}
	}
	next := UISurface{Revision: revision, State: state, Lists: map[string]*UIWindow{}}
	for _, list := range names {
		window := lists[list].(map[string]any)
		// default: uiCheckSurface accepted the window, so length is a count.
		length, _ := uiCount(window["length"])
		// default: uiCheckSurface accepted the window, so from is a count.
		from, _ := uiCount(window["from"])
		next.Lists[list] = &UIWindow{Length: int(length), From: int(from), Rows: uiRowsOf(window["rows"].([]any))}
	}
	if refusal := uiCheckBytes(&next, name, maxBytes); refusal != nil {
		return UIReply{}, nil, refusal
	}
	log := []uiEntry{{kind: uiEntrySurface, surface: *surface}}
	*surface = next
	return UIReply{Outcome: "applied", Current: surface.Revision}, log, nil
}

// --- JSON pointer ops on the state, with an undo log ---

func uiPointer(path string) ([]string, bool) {
	if !strings.HasPrefix(path, "/") {
		return nil, false
	}
	var tokens []string
	for _, raw := range strings.Split(path[1:], "/") {
		for i := 0; i < len(raw); i++ {
			if raw[i] == '~' && (i+1 == len(raw) || (raw[i+1] != '0' && raw[i+1] != '1')) {
				return nil, false
			}
		}
		tokens = append(tokens, strings.ReplaceAll(strings.ReplaceAll(raw, "~1", "/"), "~0", "~"))
	}
	return tokens, true
}

// uiIndex reads an array index token (0 or a digit run without a leading zero); a too large one reads as MaxInt.
func uiIndex(token string) (int, bool) {
	if token == "" || (token[0] == '0' && len(token) > 1) {
		return 0, false
	}
	for i := 0; i < len(token); i++ {
		if token[i] < '0' || token[i] > '9' {
			return 0, false
		}
	}
	n, err := strconv.Atoi(token)
	if err != nil {
		return math.MaxInt, true
	}
	return n, true
}

// uiParentOf walks to the parent of the last token; missing is the text of a missing step.
func uiParentOf(root map[string]any, tokens []string, path, missing string) (any, error) {
	var current any = root
	for _, token := range tokens[:len(tokens)-1] {
		switch c := current.(type) {
		case []any:
			index, ok := uiIndex(token)
			if !ok || index >= len(c) {
				return nil, uiOpError("index out of range at " + path)
			}
			current = c[index]
		case map[string]any:
			value, ok := c[token]
			if !ok {
				return nil, uiOpError(missing + " " + path)
			}
			current = value
		default:
			return nil, uiOpError(missing + " " + path)
		}
	}
	return current, nil
}

func uiContainerAt(root map[string]any, tokens []string) any {
	var current any = root
	for _, token := range tokens {
		switch c := current.(type) {
		case []any:
			// default: the patch check accepted the pointer, so the token indexes the array.
			index, _ := uiIndex(token)
			current = c[index]
		case map[string]any:
			current = c[token]
		}
	}
	return current
}

// uiWriteBack stores a new array at the container path tokens (never the root, which is an object).
func uiWriteBack(root map[string]any, tokens []string, array []any) {
	last := tokens[len(tokens)-1]
	switch c := uiContainerAt(root, tokens[:len(tokens)-1]).(type) {
	case []any:
		// default: the patch check accepted the pointer, so the last token indexes the array.
		index, _ := uiIndex(last)
		c[index] = array
	case map[string]any:
		c[last] = array
	}
}

func uiInserted(array []any, index int, value any) []any {
	next := make([]any, 0, len(array)+1)
	next = append(next, array[:index]...)
	next = append(next, value)
	return append(next, array[index:]...)
}

func uiRemoved(array []any, index int) []any {
	next := make([]any, 0, len(array)-1)
	next = append(next, array[:index]...)
	return append(next, array[index+1:]...)
}

// uiSlot is a present member: an array element (array != nil or isArray) or an object member.
type uiSlot struct {
	isArray bool
	array   []any
	index   int
	object  map[string]any
	key     string
}

func uiReadValue(root map[string]any, tokens []string, path string) (uiSlot, error) {
	parent, err := uiParentOf(root, tokens, path, "no value at")
	if err != nil {
		return uiSlot{}, err
	}
	last := tokens[len(tokens)-1]
	switch p := parent.(type) {
	case []any:
		index, ok := uiIndex(last)
		if !ok || index >= len(p) {
			return uiSlot{}, uiOpError("index out of range at " + path)
		}
		return uiSlot{isArray: true, array: p, index: index}, nil
	case map[string]any:
		if _, ok := p[last]; ok {
			return uiSlot{object: p, key: last}, nil
		}
	}
	return uiSlot{}, uiOpError("no value at " + path)
}

func uiRemoveAt(root map[string]any, tokens []string, path string, log *[]uiEntry) (any, error) {
	slot, err := uiReadValue(root, tokens, path)
	if err != nil {
		return nil, err
	}
	container := tokens[:len(tokens)-1]
	if slot.isArray {
		value := slot.array[slot.index]
		uiWriteBack(root, container, uiRemoved(slot.array, slot.index))
		*log = append(*log, uiEntry{kind: uiEntryArrayRemoved, tokens: container, index: slot.index, old: value})
		return value, nil
	}
	value := slot.object[slot.key]
	delete(slot.object, slot.key)
	*log = append(*log, uiEntry{kind: uiEntryObjectSet, tokens: container, key: slot.key, hasOld: true, old: value})
	return value, nil
}

func uiAddAt(root map[string]any, tokens []string, path string, value any, log *[]uiEntry) error {
	parent, err := uiParentOf(root, tokens, path, "no container for")
	if err != nil {
		return err
	}
	last := tokens[len(tokens)-1]
	container := tokens[:len(tokens)-1]
	switch p := parent.(type) {
	case []any:
		index := -1
		if last == "-" {
			index = len(p)
		} else if n, ok := uiIndex(last); ok {
			index = n
		}
		if index < 0 || index > len(p) {
			return uiOpError("index out of range at " + path)
		}
		uiWriteBack(root, container, uiInserted(p, index, value))
		*log = append(*log, uiEntry{kind: uiEntryArrayInserted, tokens: container, index: index})
	case map[string]any:
		old, hasOld := p[last]
		*log = append(*log, uiEntry{kind: uiEntryObjectSet, tokens: container, key: last, hasOld: hasOld, old: old})
		p[last] = value
	default:
		return uiOpError("no container for " + path)
	}
	return nil
}

func uiReplaceAt(root map[string]any, tokens []string, path string, value any, log *[]uiEntry) error {
	slot, err := uiReadValue(root, tokens, path)
	if err != nil {
		return err
	}
	container := tokens[:len(tokens)-1]
	if slot.isArray {
		*log = append(*log, uiEntry{kind: uiEntryArraySet, tokens: container, index: slot.index, old: slot.array[slot.index]})
		slot.array[slot.index] = value
		return nil
	}
	*log = append(*log, uiEntry{kind: uiEntryObjectSet, tokens: container, key: slot.key, hasOld: true, old: slot.object[slot.key]})
	slot.object[slot.key] = value
	return nil
}

func uiUndoState(root map[string]any, entry uiEntry) {
	parent := uiContainerAt(root, entry.tokens)
	switch entry.kind {
	case uiEntryArrayInserted:
		uiWriteBack(root, entry.tokens, uiRemoved(parent.([]any), entry.index))
	case uiEntryArrayRemoved:
		uiWriteBack(root, entry.tokens, uiInserted(parent.([]any), entry.index, entry.old))
	case uiEntryArraySet:
		parent.([]any)[entry.index] = entry.old
	default:
		object := parent.(map[string]any)
		if entry.hasOld {
			object[entry.key] = entry.old
		} else {
			delete(object, entry.key)
		}
	}
}

// --- list ops on windows ---

func uiInsertRows(window *UIWindow, list string, at int64, rows []UIRow, cap int) error {
	if at > int64(window.Length) {
		return uiOpError("index " + uiItoa(at) + " out of range of list " + list)
	}
	position := int(at)
	end := window.From + len(window.Rows)
	window.Length += len(rows)
	if position < window.From {
		window.From += len(rows)
		return nil
	}
	if position > end {
		return nil
	}
	offset := position - window.From
	held := make([]UIRow, 0, len(window.Rows)+len(rows))
	held = append(held, window.Rows[:offset]...)
	held = append(held, rows...)
	held = append(held, window.Rows[offset:]...)
	if twice, ok := uiFirstTwiceRows(held); ok {
		return uiOpError("list " + list + " holds the key " + twice + " twice")
	}
	if over := len(held) - cap; over > 0 {
		if position-window.From >= end-position {
			held = held[over:]
			window.From += over
		} else {
			held = held[:len(held)-over]
		}
	}
	window.Rows = held
	return nil
}

func uiRemoveRows(window *UIWindow, list string, at, count int64) error {
	if at+count > int64(window.Length) {
		return uiOpError("index " + uiItoa(at) + " out of range of list " + list)
	}
	a, n := int(at), int(count)
	start := max(a, window.From) - window.From
	stop := min(a+n, window.From+len(window.Rows)) - window.From
	if stop > start {
		rows := make([]UIRow, 0, len(window.Rows)-(stop-start))
		rows = append(rows, window.Rows[:start]...)
		window.Rows = append(rows, window.Rows[stop:]...)
	}
	window.From -= max(0, min(a+n, window.From)-a)
	window.Length -= n
	return nil
}

func uiCheckOp(value any, index int) *UIRefusal {
	fine := false
	if op, ok := value.(map[string]any); ok {
		// default: an op without a text op is no known kind and is refused below.
		kind, _ := op["op"].(string)
		if members, known := uiOpMembers[kind]; known && uiHasExactly(op, members) {
			isText := func(name string) bool { _, ok := op[name].(string); return ok }
			_, atOK := uiCount(op["at"])
			switch kind {
			case "add", "remove", "replace":
				fine = isText("path")
			case "move":
				fine = isText("from") && isText("path")
			case "rows.insert":
				rows, isArray := op["rows"].([]any)
				fine = isText("list") && atOK && isArray
				for _, row := range rows {
					fine = fine && uiIsRow(row)
				}
			case "rows.remove":
				count, countOK := uiCount(op["count"])
				fine = isText("list") && atOK && countOK && count >= 1
			default:
				fine = isText("list") && isText("key")
			}
		}
	}
	if !fine {
		return uiRefuse("shape", "view call ui.patch op "+strconv.Itoa(index)+uiOpShape)
	}
	return nil
}

func uiRunOp(surface *UISurface, op map[string]any, caps UICaps, log *[]uiEntry) error {
	root := surface.State
	tokensOf := func(path string) ([]string, error) {
		tokens, ok := uiPointer(path)
		if !ok {
			return nil, uiOpError(path + " is not a JSON pointer")
		}
		return tokens, nil
	}
	kind := op["op"].(string)
	switch kind {
	case "add", "remove", "replace":
		path := op["path"].(string)
		tokens, err := tokensOf(path)
		if err != nil {
			return err
		}
		switch kind {
		case "add":
			return uiAddAt(root, tokens, path, op["value"], log)
		case "remove":
			_, err := uiRemoveAt(root, tokens, path, log)
			return err
		default:
			return uiReplaceAt(root, tokens, path, op["value"], log)
		}
	case "move":
		fromPath := op["from"].(string)
		path := op["path"].(string)
		from, err := tokensOf(fromPath)
		if err != nil {
			return err
		}
		to, err := tokensOf(path)
		if err != nil {
			return err
		}
		if strings.HasPrefix(path, fromPath+"/") {
			return uiOpError("cannot move " + fromPath + " into itself")
		}
		if _, err := uiReadValue(root, from, fromPath); err != nil {
			return err
		}
		if path == fromPath {
			return nil
		}
		value, err := uiRemoveAt(root, from, fromPath, log)
		if err != nil {
			return err
		}
		return uiAddAt(root, to, path, value, log)
	default:
		list := op["list"].(string)
		window, ok := surface.Lists[list]
		if !ok {
			return uiOpError("no list " + list)
		}
		*log = append(*log, uiEntry{kind: uiEntryList, window: window, saved: *window})
		switch kind {
		case "rows.insert":
			// default: uiCheckOp accepted the op, so at is a count.
			at, _ := uiCount(op["at"])
			return uiInsertRows(window, list, at, uiRowsOf(op["rows"].([]any)), caps.WindowRows)
		case "rows.remove":
			// default: uiCheckOp accepted the op, so at is a count.
			at, _ := uiCount(op["at"])
			// default: uiCheckOp accepted the op, so count is a count.
			count, _ := uiCount(op["count"])
			return uiRemoveRows(window, list, at, count)
		default:
			key := op["key"].(string)
			for i, row := range window.Rows {
				if row.Key == key {
					rows := make([]UIRow, len(window.Rows))
					copy(rows, window.Rows)
					rows[i] = UIRow{Key: row.Key, Value: op["value"]}
					window.Rows = rows
					break
				}
			}
			return nil
		}
	}
}

func (e uiOpError) Error() string { return string(e) }

func uiApplyPatch(surface *UISurface, params any, caps UICaps, maxBytes int) (UIReply, []uiEntry, *UIRefusal) {
	if !uiHasExactly(params, []string{"surface", "base", "revision", "ops"}) {
		return UIReply{}, nil, uiRefuse("shape", uiPatchParams)
	}
	object := params.(map[string]any)
	name, ok := object["surface"].(string)
	base, okBase := uiCount(object["base"])
	revision, okRevision := uiCount(object["revision"])
	ops, okOps := object["ops"].([]any)
	if !ok || name == "" || !okBase || !okRevision || !okOps {
		return UIReply{}, nil, uiRefuse("shape", uiPatchParams)
	}
	for index, op := range ops {
		if refusal := uiCheckOp(op, index); refusal != nil {
			return UIReply{}, nil, refusal
		}
	}
	if revision <= base {
		return UIReply{}, nil, uiRefuse("revision", "ui "+name+": patch revision "+uiItoa(revision)+" must be above its base "+uiItoa(base))
	}
	if surface.Inert || base != surface.Revision {
		return UIReply{Outcome: "need-state", Current: surface.Revision}, nil, nil
	}
	if len(ops) > caps.PatchOps {
		return UIReply{}, nil, uiRefuse("patchOps", "ui "+name+": patch of "+strconv.Itoa(len(ops))+" ops exceeds "+strconv.Itoa(caps.PatchOps))
	}
	var log []uiEntry
	for index, op := range ops {
		if err := uiRunOp(surface, op.(map[string]any), caps, &log); err != nil {
			uiUndo(surface, log)
			return UIReply{}, nil, uiRefuse("op", "ui "+name+": op "+strconv.Itoa(index)+": "+err.Error())
		}
	}
	if refusal := uiCheckBytes(surface, name, maxBytes); refusal != nil {
		uiUndo(surface, log)
		return UIReply{}, nil, refusal
	}
	log = append(log, uiEntry{kind: uiEntryRevision, revision: surface.Revision})
	surface.Revision = revision
	return UIReply{Outcome: "applied", Current: surface.Revision}, log, nil
}

func uiApplyRows(surface *UISurface, params any, caps UICaps, maxBytes int) (UIReply, []uiEntry, *UIRefusal) {
	if !uiHasExactly(params, []string{"surface", "list", "revision", "from", "rows"}) {
		return UIReply{}, nil, uiRefuse("shape", uiRowsParams)
	}
	object := params.(map[string]any)
	name, ok := object["surface"].(string)
	list, okList := object["list"].(string)
	revision, okRevision := uiCount(object["revision"])
	from, okFrom := uiCount(object["from"])
	raw, okRows := object["rows"].([]any)
	if !ok || name == "" || !okList || !okRevision || !okFrom || !okRows {
		return UIReply{}, nil, uiRefuse("shape", uiRowsParams)
	}
	for index, row := range raw {
		if !uiIsRow(row) {
			return UIReply{}, nil, uiRefuse("shape", "ui "+name+": list "+list+" row "+strconv.Itoa(index)+" must be {key, value}")
		}
	}
	if revision < surface.Revision {
		return UIReply{Outcome: "stale", Current: surface.Revision}, nil, nil
	}
	if revision > surface.Revision {
		return UIReply{Outcome: "need-state", Current: surface.Revision}, nil, nil
	}
	window, ok := surface.Lists[list]
	if !ok {
		return UIReply{}, nil, uiRefuse("shape", "ui "+name+": no list "+list)
	}
	end := from + int64(len(raw))
	if end > int64(window.Length) {
		return UIReply{}, nil, uiRefuse("shape", "ui "+name+": list "+list+" rows "+uiItoa(from)+".."+uiItoa(end)+" exceed the length "+strconv.Itoa(window.Length))
	}
	rows := uiRowsOf(raw)
	if twice, ok := uiFirstTwiceRows(rows); ok {
		return UIReply{}, nil, uiRefuse("shape", "ui "+name+": list "+list+" holds the key "+twice+" twice")
	}
	if len(rows) > caps.WindowRows {
		return UIReply{}, nil, uiRefuse("windowRows", "ui "+name+": rows reply of "+strconv.Itoa(len(rows))+" exceeds "+strconv.Itoa(caps.WindowRows))
	}
	saved := *window
	window.From = int(from)
	window.Rows = rows
	if refusal := uiCheckBytes(surface, name, maxBytes); refusal != nil {
		*window = saved
		return UIReply{}, nil, refusal
	}
	return UIReply{Outcome: "applied", Current: surface.Revision}, []uiEntry{{kind: uiEntryList, window: window, saved: saved}}, nil
}

// ApplyUIMessage applies one message of a service to the surface state and returns its reply {outcome, current} and
// an undo func that restores the surface state of before the message, so a renderer that refuses the tree of a frame
// (the cap nodes) undoes the messages of that frame in reverse order without copying the state. params is the value
// that encoding/json decodes into any; maxBytes <= 0 means caps.StateBytes. A refusal returns a *UIRefusal with the
// text of the spec and changes nothing.
func ApplyUIMessage(surface *UISurface, command string, params any, caps UICaps, maxBytes int) (UIReply, func(), error) {
	if maxBytes <= 0 {
		maxBytes = caps.StateBytes
	}
	var (
		reply   UIReply
		log     []uiEntry
		refusal *UIRefusal
	)
	switch command {
	case "ui.state":
		reply, log, refusal = uiApplyState(surface, params, caps, maxBytes)
	case "ui.patch":
		reply, log, refusal = uiApplyPatch(surface, params, caps, maxBytes)
	case "ui.rows.reply":
		reply, log, refusal = uiApplyRows(surface, params, caps, maxBytes)
	default:
		refusal = uiRefuse("shape", "view call "+command+" is not a message of the plugin UI protocol")
	}
	if refusal != nil {
		return UIReply{}, nil, refusal
	}
	return reply, func() { uiUndo(surface, log) }, nil
}
