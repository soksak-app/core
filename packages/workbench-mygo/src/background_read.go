package workbench

import (
	"bytes"
	"encoding/json"
	"fmt"
	"math"
	"regexp"
	"strings"
	"unicode"
)

// BackgroundRead is the reply of core.tab.read: the visible rows of the screen of a background session as text, top row first, the cells
// of each of those rows and the zero-based cursor in them (docs/spec/plugins.md#background-sessions).
type BackgroundRead struct {
	Rows   []string               `json:"rows"`
	Cells  [][]BackgroundReadCell `json:"cells"`
	Cursor BackgroundReadCursor   `json:"cursor"`
}

// BackgroundReadCell is a cell of a row of a read, in the form of the rows of terminal.screen.rows: Ch is absent for a blank cell, the
// attributes are booleans and Link is absent without a link. The colors of the screen message are resolved for the theme, so a read gives
// none.
type BackgroundReadCell struct {
	Ch        string `json:"ch,omitempty"`
	Width     int    `json:"width"`
	Bold      bool   `json:"bold"`
	Italic    bool   `json:"italic"`
	Underline bool   `json:"underline"`
	Inverse   bool   `json:"inverse"`
	Dim       bool   `json:"dim"`
	Link      string `json:"link,omitempty"`
}

// BackgroundReadCursor is the row and the column of the cursor in the rows of a read.
type BackgroundReadCursor struct {
	Row    int `json:"row"`
	Column int `json:"column"`
}

// screenColor is a color of the screen hash: null, an integer from 0 to 255 or "#rrggbb" in lowercase.
var screenColor = regexp.MustCompile(`^#[0-9a-f]{6}$`)

// shownValue is the JSON text of a member, as the screen message refusals of plugin-api name it, or undefined for an absent member.
func shownValue(value any, present bool) string {
	if !present {
		return "undefined"
	}
	text, err := json.Marshal(value)
	if err != nil {
		return fmt.Sprint(value)
	}
	return string(text)
}

// screenInteger is the value of a JSON number that is a whole number, as Number.isInteger takes it.
func screenInteger(value any) (float64, bool) {
	number, ok := value.(json.Number)
	if !ok {
		return 0, false
	}
	parsed, err := number.Float64()
	if err != nil || parsed != math.Trunc(parsed) || math.IsInf(parsed, 0) {
		return 0, false
	}
	return parsed, true
}

// ScreenRead reads the full form of a screen message (docs/spec/persistent-services.md#screen-message) as the rows of text and the cells
// of core.tab.read: the text of a row is the graphemes of its cells whose width is not 0, a cell whose grapheme is empty read as a space,
// without the spaces at its end, and a row of cells ends at its last cell that is not a blank of the default colors without attribute. It refuses a message with the texts of applyScreenMessage of @soksak/plugin-api/screen-hash, whose
// shared cases are docs/spec/cases/log-contract/replay/screen-message.json.
func ScreenRead(reply json.RawMessage) (*BackgroundRead, error) {
	message := func(format string, args ...any) error { return fmt.Errorf("screen message: "+format, args...) }
	hash := func(format string, args ...any) error { return fmt.Errorf("screen hash: "+format, args...) }
	decoder := json.NewDecoder(bytes.NewReader(reply))
	decoder.UseNumber()
	var value any
	if err := decoder.Decode(&value); err != nil {
		return nil, message("message must be an object, found %s", reply)
	}
	object, isObject := value.(map[string]any)
	if !isObject {
		return nil, message("message must be an object, found %s", shownValue(value, true))
	}
	member := func(name string) (any, bool) {
		item, present := object[name]
		return item, present
	}
	if event, present := member("event"); event != "screen" {
		return nil, message(`event must be "screen", found %s`, shownValue(event, present))
	}
	sequence, present := member("sequence")
	if number, whole := screenInteger(sequence); !whole || number < 1 {
		return nil, message("sequence must be an integer from 1, found %s", shownValue(sequence, present))
	}
	segmentValue, present := member("segment")
	if segment, isText := segmentValue.(string); !isText || segment == "" {
		return nil, message("segment must be a non-empty string, found %s", shownValue(segmentValue, present))
	}
	numberValue, present := member("number")
	if number, whole := screenInteger(numberValue); !whole || number < 1 {
		return nil, message("number must be an integer from 1, found %s", shownValue(numberValue, present))
	}
	base, present := member("base")
	full, isBoolean := base.(bool)
	if !isBoolean {
		return nil, message("base must be true or false, found %s", shownValue(base, present))
	}
	cursorValue, present := member("cursor")
	cursor, isCursor := cursorValue.(map[string]any)
	if !isCursor {
		return nil, message("cursor must be an object, found %s", shownValue(cursorValue, present))
	}
	if !full {
		previous, present := member("previous")
		return nil, message("a change needs the screen of number %s, found none", shownValue(previous, present))
	}
	cellsValue, present := member("cells")
	cells, isArray := cellsValue.([]any)
	if !isArray {
		return nil, message("cells must be an array, found %s", shownValue(cellsValue, present))
	}
	for index, item := range cells {
		at := fmt.Sprintf("cells[%d]", index)
		cell, isCell := item.(map[string]any)
		if !isCell {
			return nil, message("%s must be an object, found %s", at, shownValue(item, true))
		}
		for _, name := range []string{"fg", "bg"} {
			color, present := cell[name]
			switch color.(type) {
			case nil:
				if !present {
					return nil, message(`%s.%s must be a resolved color (null, an integer from 0 to 255 or "#rrggbb"), found undefined`, at, name)
				}
			case string:
			case json.Number:
				// silent: this pass takes the type of a color as the page does; the screen hash below checks that the number lies in 0 to 255.
				if _, whole := screenInteger(color); !whole {
					return nil, message(`%s.%s must be a resolved color (null, an integer from 0 to 255 or "#rrggbb"), found %s`, at, name, shownValue(color, true))
				}
			default:
				return nil, message(`%s.%s must be a resolved color (null, an integer from 0 to 255 or "#rrggbb"), found %s`, at, name, shownValue(color, true))
			}
		}
		attributes, present := cell["attributes"]
		// silent: this pass takes the attributes as a whole number; the screen hash below checks their range 0 to 255.
		if _, whole := screenInteger(attributes); !whole {
			return nil, message("%s.attributes must be an integer from 0 to 255, found %s", at, shownValue(attributes, present))
		}
	}
	// The checks of the screen hash, which applyScreenMessage applies to the screen that it builds.
	size := map[string]int{}
	for _, name := range []string{"rows", "cols"} {
		item, present := member(name)
		number, whole := screenInteger(item)
		if !whole || number < 1 || number > 0xffffffff {
			return nil, hash("%s must be a positive integer, found %s", name, shownValue(item, present))
		}
		size[name] = int(number)
	}
	rows, cols := size["rows"], size["cols"]
	visible, present := cursor["visible"]
	if _, isBoolean := visible.(bool); !isBoolean {
		return nil, hash("cursor.visible must be true or false, found %s", shownValue(visible, present))
	}
	position := map[string]int{}
	for _, name := range []string{"row", "col"} {
		limit := rows - 1
		if name == "col" {
			limit = cols - 1
		}
		item, present := cursor[name]
		number, whole := screenInteger(item)
		if !whole || number < 0 || number > float64(limit) {
			return nil, hash("cursor.%s must be an integer from 0 to %d, found %s", name, limit, shownValue(item, present))
		}
		position[name] = int(number)
	}
	if len(cells) != rows*cols {
		return nil, hash("cells must hold %d cells (rows %d × cols %d), found %d", rows*cols, rows, cols, len(cells))
	}
	read := &BackgroundRead{Rows: make([]string, 0, rows), Cells: make([][]BackgroundReadCell, 0, rows),
		Cursor: BackgroundReadCursor{Row: position["row"], Column: position["col"]}}
	var text strings.Builder
	line := make([]BackgroundReadCell, 0, cols)
	// written is the length of line up to its last cell that is not a blank of the default colors without attribute and link.
	written := 0
	for index, item := range cells {
		at := fmt.Sprintf("cells[%d]", index)
		cell := item.(map[string]any)
		grapheme, isText := cell["grapheme"].(string)
		if !isText {
			value, present := cell["grapheme"]
			return nil, hash("%s.grapheme must be a string, found %s", at, shownValue(value, present))
		}
		width, whole := screenInteger(cell["width"])
		if !whole || (width != 0 && width != 1 && width != 2) {
			value, present := cell["width"]
			return nil, hash("%s.width must be 0, 1 or 2, found %s", at, shownValue(value, present))
		}
		for _, name := range []string{"fg", "bg"} {
			color := cell[name]
			valid := color == nil
			if number, whole := screenInteger(color); whole {
				valid = number >= 0 && number <= 255
			} else if code, isCode := color.(string); isCode {
				valid = screenColor.MatchString(code)
			}
			if !valid {
				return nil, hash(`%s.%s must be null, an integer from 0 to 255 or "#rrggbb", found %s`, at, name, shownValue(color, true))
			}
		}
		// silent: the first pass refused every cell whose attributes is not a whole number, so only the range is checked here.
		if attributes, _ := screenInteger(cell["attributes"]); attributes < 0 || attributes > 255 {
			return nil, hash("%s.attributes must be an integer from 0 to 255, found %s", at, shownValue(cell["attributes"], true))
		}
		if width != 0 {
			if grapheme == "" {
				text.WriteString(" ")
			} else {
				text.WriteString(grapheme)
			}
		}
		// silent: the first pass refused every cell whose attributes is not a whole number from 0 to 255.
		flags, _ := screenInteger(cell["attributes"])
		attributes := int(flags)
		// default: a cell without a link, or with a link that is not a text, gives no link; the link is a part of the style of the cell only.
		link, _ := cell["link"].(string)
		line = append(line, BackgroundReadCell{Ch: grapheme, Width: int(width), Bold: attributes&0x01 != 0, Italic: attributes&0x04 != 0,
			Underline: attributes&0x08 != 0, Inverse: attributes&0x20 != 0, Dim: attributes&0x02 != 0, Link: link})
		if grapheme != "" || width != 1 || attributes != 0 || link != "" || cell["fg"] != nil || cell["bg"] != nil {
			written = len(line)
		}
		if (index+1)%cols == 0 {
			read.Rows = append(read.Rows, strings.TrimRightFunc(text.String(), unicode.IsSpace))
			text.Reset()
			read.Cells = append(read.Cells, append(make([]BackgroundReadCell, 0, written), line[:written]...))
			line, written = line[:0], 0
		}
	}
	return read, nil
}
