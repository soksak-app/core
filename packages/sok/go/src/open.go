package sok

// `sok open <url>` (docs/spec/cli.md#opening-an-address): runs core.url.open with the address and BROWSER_TARGET in the window of the
// surface that agent.surface answers for the process of sok, so a program opens an address only in its own window. Before it connects
// it checks the address and the grammar of BROWSER_TARGET by the rules of the command. The Rust sok (packages/sok/rust/src/open.rs)
// implements the same command with the same rules and texts.
import (
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"strings"
	"unicode/utf8"
)

// openURLLimit is the longest address that sok open accepts, in characters.
const openURLLimit = 8192

// openSides are the sides of a split place, in the order that the refusal names them.
var openSides = []string{"right", "left", "bottom", "top"}

// openPlace is a place of BROWSER_TARGET: kind is tab, card or split, with the card id of card and the side of split.
type openPlace struct {
	kind, card, side string
}

// openTarget is a parsed BROWSER_TARGET: modal or a place, the place of a modal and the named plugin.
type openTarget struct {
	modal  bool
	where  openPlace
	tab    *openPlace
	plugin string
}

// errNotPlace is the parse failure of a text that is no place.
var errNotPlace = errors.New("not a place")

// sideError is the parse failure of a split place whose side is none of the four.
type sideError struct{ side string }

func (e *sideError) Error() string {
	return fmt.Sprintf("%s is not right, left, bottom or top", e.side)
}

// parseOpenPlace parses tab, card:<id> or split:<side>.
func parseOpenPlace(text string) (openPlace, error) {
	if text == "tab" {
		return openPlace{kind: "tab"}, nil
	}
	if id, ok := strings.CutPrefix(text, "card:"); ok && id != "" {
		return openPlace{kind: "card", card: id}, nil
	}
	if side, ok := strings.CutPrefix(text, "split:"); ok {
		for _, known := range openSides {
			if side == known {
				return openPlace{kind: "split", side: side}, nil
			}
		}
		return openPlace{}, &sideError{side: side}
	}
	return openPlace{}, errNotPlace
}

// parseOpenTarget parses the value of BROWSER_TARGET by the grammar of docs/spec/cli.md#opening-an-address. An empty value is modal.
func parseOpenTarget(value string) (openTarget, error) {
	refuse := func(reason string) error {
		return usage("open: BROWSER_TARGET %s: %s", value, reason)
	}
	if value == "" {
		return openTarget{modal: true}, nil
	}
	parts := strings.Split(value, ",")
	target := openTarget{}
	if parts[0] == "modal" {
		target.modal = true
	} else {
		place, err := parseOpenPlace(parts[0])
		var side *sideError
		if errors.As(err, &side) {
			return target, refuse(side.Error())
		}
		if err != nil {
			return target, refuse(parts[0] + " is not modal, tab, card:<id> or split:<side>")
		}
		target.where = place
	}
	pluginGiven := false
	for _, part := range parts[1:] {
		// default: a part without = names an option without a value, which the cases below refuse by its text.
		name, rest, _ := strings.Cut(part, "=")
		switch {
		case strings.HasPrefix(part, "tab="):
			if target.tab != nil {
				return target, refuse("option " + name + " is given twice")
			}
			place, err := parseOpenPlace(rest)
			var side *sideError
			if errors.As(err, &side) {
				return target, refuse(side.Error())
			}
			if err != nil {
				return target, refuse("option " + part + " is not tab=<place> or plugin=<id>")
			}
			target.tab = &place
		case strings.HasPrefix(part, "plugin=") && rest != "":
			if pluginGiven {
				return target, refuse("option " + name + " is given twice")
			}
			pluginGiven = true
			target.plugin = rest
		default:
			return target, refuse("option " + part + " is not tab=<place> or plugin=<id>")
		}
	}
	if target.tab != nil && !target.modal {
		return target, refuse("tab= applies to modal only")
	}
	return target, nil
}

// checkOpenURL accepts one absolute http or https address of at most openURLLimit characters with a host and no space or control
// character.
func checkOpenURL(text string) bool {
	if utf8.RuneCountInString(text) > openURLLimit || !utf8.ValidString(text) {
		return false
	}
	lower := strings.ToLower(text)
	var rest string
	switch {
	case strings.HasPrefix(lower, "http://"):
		rest = text[len("http://"):]
	case strings.HasPrefix(lower, "https://"):
		rest = text[len("https://"):]
	default:
		return false
	}
	for _, r := range text {
		if r <= 0x20 || r == 0x7f {
			return false
		}
	}
	// The host is the text before the first /, ? or #.
	return strings.IndexAny(rest, "/?#") != 0 && rest != ""
}

// runOpen runs `sok open <url>`; args are the arguments after the word open.
func runOpen(args []string, stdout io.Writer, options Options) error {
	parsed, err := parseAllowed(args, map[string]bool{"help": true}, map[string]bool{"config-dir": true})
	if err != nil {
		return err
	}
	if parsed.flags["help"] {
		_, err := fmt.Fprintln(stdout, Usage)
		return err
	}
	if len(parsed.positionals) != 1 {
		return usage("open takes one http or https address")
	}
	url := parsed.positionals[0]
	if !checkOpenURL(url) {
		return usage("open: %s is not an http or https address", url)
	}
	target := os.Getenv("BROWSER_TARGET")
	if _, err := parseOpenTarget(target); err != nil {
		return err
	}
	client, err := connectTo(parsed.values, options)
	if errors.Is(err, ErrNotRunning) {
		return errors.New("open requires a running application, which answers the surface of this process")
	}
	if err != nil {
		return err
	}
	result, err := openAddress(client.Request, url, target)
	if err = errors.Join(err, client.Close()); err != nil {
		return err
	}
	out, err := indent(result)
	if err != nil {
		return err
	}
	_, err = stdout.Write(out)
	return err
}

// openAddress runs core.url.open with the address and the target in the window of the surface of the process; an empty target is
// omitted, which the command takes as modal.
func openAddress(request requester, url, target string) (json.RawMessage, error) {
	surface, refused, err := ownSurface(request)
	if err != nil {
		return nil, err
	}
	if refused != nil {
		return nil, fmt.Errorf("open: %s", refused.Message)
	}
	home, err := surfaceWindow(request, surface)
	if err != nil {
		return nil, err
	}
	params := map[string]any{"url": url}
	if target != "" {
		params["target"] = target
	}
	return request("command.run", map[string]any{"window": home.Window, "name": "core.url.open", "params": params})
}
