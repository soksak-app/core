// The fixture sidecar of the grant window check (docs/spec/sidecars.md#folder-grant). It runs on standard input and output with one
// JSON message per line. Each request names a root: the project directory of the owning window, or, for a grant request, the
// granted folder. The sidecar judges its own operations: `list` and `read` resolve the path against the root and refuse a path
// that leaves it, and `read` returns at most readLimit bytes.
package main

import (
	"bufio"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"sort"
	"strings"
)

// The most bytes that one `read` returns.
const readLimit = 64 << 10

// request is one message of the host: a page request, or a closed notice of the surface.
type request struct {
	Surface string          `json:"surface"`
	Root    string          `json:"root"`
	Grant   bool            `json:"grant"`
	Cids    []string        `json:"cids,omitempty"`
	Closed  bool            `json:"closed"`
	Body    json.RawMessage `json:"body"`
}

// operation is the body of a page request.
type operation struct {
	Operation string `json:"operation"`
	Path      string `json:"path"`
}

// reply is one message of the sidecar; the host routes it to the owning window of the surface.
type reply struct {
	Surface string   `json:"surface"`
	Cids    []string `json:"cids,omitempty"`
	Closed  bool     `json:"closed,omitempty"`
	Body    any      `json:"body,omitempty"`
}

// resolve joins path to root and refuses a result that lies outside root. Joining an absolute path keeps it under root, because
// filepath.Join appends it to root, so only a relative path that climbs out of root is refused.
func resolve(root, path string) (string, error) {
	if root == "" || !filepath.IsAbs(root) {
		return "", fmt.Errorf("the root %q is not an absolute path", root)
	}
	target := filepath.Join(root, path)
	rel, err := filepath.Rel(root, target)
	if err != nil {
		return "", err
	}
	if rel == ".." || strings.HasPrefix(rel, ".."+string(filepath.Separator)) {
		return "", fmt.Errorf("path %q leaves the root", path)
	}
	return target, nil
}

// run answers the operation of one page request with the body of the reply.
func run(req request) (any, error) {
	var op operation
	if err := json.Unmarshal(req.Body, &op); err != nil {
		return nil, fmt.Errorf("the body is not an operation: %w", err)
	}
	target, err := resolve(req.Root, op.Path)
	if err != nil {
		return nil, err
	}
	switch op.Operation {
	case "list":
		entries, err := os.ReadDir(target)
		if err != nil {
			return nil, err
		}
		names := make([]string, 0, len(entries))
		for _, entry := range entries {
			names = append(names, entry.Name())
		}
		sort.Strings(names)
		return map[string]any{"event": "list", "grant": req.Grant, "names": names}, nil
	case "read":
		file, err := os.Open(target)
		if err != nil {
			return nil, err
		}
		defer file.Close()
		buf, err := io.ReadAll(io.LimitReader(file, readLimit))
		if err != nil {
			return nil, err
		}
		return map[string]any{"event": "read", "grant": req.Grant, "text": string(buf)}, nil
	default:
		return nil, errors.New("unknown operation " + op.Operation)
	}
}

func main() {
	in := bufio.NewReader(os.Stdin)
	out := json.NewEncoder(os.Stdout)
	for {
		line, err := in.ReadBytes('\n')
		if len(line) > 0 {
			var req request
			if jerr := json.Unmarshal(line, &req); jerr != nil {
				fmt.Fprintf(os.Stderr, "grantprobe: a message is not JSON: %v\n", jerr)
			} else if req.Closed {
				if encErr := out.Encode(reply{Surface: req.Surface, Closed: true}); encErr != nil {
					fmt.Fprintf(os.Stderr, "grantprobe: %v\n", encErr)
					os.Exit(1)
				}
			} else {
				body, rerr := run(req)
				if rerr != nil {
					body = map[string]any{"error": rerr.Error()}
				}
				if encErr := out.Encode(reply{Surface: req.Surface, Cids: req.Cids, Body: body}); encErr != nil {
					fmt.Fprintf(os.Stderr, "grantprobe: %v\n", encErr)
					os.Exit(1)
				}
			}
		}
		if err == io.EOF {
			return
		}
		if err != nil {
			fmt.Fprintf(os.Stderr, "grantprobe: %v\n", err)
			os.Exit(1)
		}
	}
}
