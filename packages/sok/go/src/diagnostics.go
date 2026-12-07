//go:build diagnostics

package sok

import (
	"bytes"
	"crypto/tls"
	"crypto/x509"
	"encoding/json"
	"encoding/pem"
	"errors"
	"fmt"
	"io"
	"os"
	"os/signal"
	"sort"
	"strings"
	"syscall"
)

// Commands of the diagnostic build (docs/spec/cli.md). The sok of a regular build has no diagnostic methods.

func init() {
	diagnosticMethods = true
	captureRequest = func(window string) (request, error) {
		return request{method: "diagnostics.capture.still", params: compact("window", window)}, nil
	}
	captureCovered = runCaptureCovered
}

// regionDrawing is the drawing state of one image region in host.window.
type regionDrawing struct {
	Surface   string          `json:"surface"`
	Name      string          `json:"name"`
	Visible   bool            `json:"visible"`
	Drawing   bool            `json:"drawing"`
	Presented json.RawMessage `json:"presented"`
}

// regionsOf reads the image regions of a host.window value by surface and name.
func regionsOf(raw json.RawMessage) (map[[2]string]regionDrawing, error) {
	var window struct {
		Regions []regionDrawing `json:"regions"`
	}
	if err := json.Unmarshal(raw, &window); err != nil {
		return nil, fmt.Errorf("host.window has unexpected regions: %w", err)
	}
	regions := map[[2]string]regionDrawing{}
	for _, region := range window.Regions {
		regions[[2]string{region.Surface, region.Name}] = region
	}
	return regions, nil
}

// presented reports whether a region holds a presented frame.
func (r regionDrawing) presented() bool {
	return len(r.Presented) > 0 && !bytes.Equal(r.Presented, []byte("null"))
}

// regionsWaiting returns each visible image region of the host.window value `now` that has not drawn and presented a frame for the
// covered drawing, as `<surface>/<name> (<reason>)` sorted by surface and name: a region that drew before the drawing started keeps
// its frame, and any other region presents a frame other than the one it held before (docs/spec/cli.md#commands). The regions drew
// when it returns none.
func regionsWaiting(before map[[2]string]regionDrawing, now json.RawMessage) ([]string, error) {
	regions, err := regionsOf(now)
	if err != nil {
		return nil, err
	}
	keys := make([][2]string, 0, len(regions))
	for key := range regions {
		keys = append(keys, key)
	}
	sort.Slice(keys, func(a, b int) bool {
		return keys[a][0] < keys[b][0] || keys[a][0] == keys[b][0] && keys[a][1] < keys[b][1]
	})
	waiting := []string{}
	for _, key := range keys {
		region := regions[key]
		if !region.Visible {
			continue
		}
		reason := ""
		earlier, known := before[key]
		switch {
		case !region.Drawing:
			reason = "it does not draw"
		case !region.presented():
			reason = "it has presented no frame"
		case known && !(earlier.Drawing && earlier.presented()) && bytes.Equal(earlier.Presented, region.Presented):
			var frame struct {
				Sequence *json.Number `json:"sequence"`
			}
			if err := json.Unmarshal(region.Presented, &frame); err != nil || frame.Sequence == nil {
				return nil, fmt.Errorf("host.window has unexpected regions: the presented frame of %s/%s has no sequence", key[0], key[1])
			}
			reason = fmt.Sprintf("it presents the frame of sequence %s that it held before the covered drawing", frame.Sequence.String())
		default:
			continue
		}
		waiting = append(waiting, fmt.Sprintf("%s/%s (%s)", key[0], key[1], reason))
	}
	return waiting, nil
}

// errRegionsDrawn ends the listening of the covered capture once the regions drew.
var errRegionsDrawn = errors.New("the image regions drew")

// runCaptureCovered makes the image regions of the window draw while it is covered (diagnostics.window.draw-covered), waits through a
// watch of host.window until every visible region presented a frame of that drawing, writes the still of the window and prints its
// path. While it waits, it writes to stderr the regions that it waits for and why, when the wait starts and at each change of that
// set, so a wait that a region keeps open names the region. The covered drawing ends when the command ends, also after a failure;
// an interrupt ends it through another connection, because the interrupt closes the connection of the wait. The wait has no time
// limit: it ends by the change of host.window, a failure of the endpoint or an interrupt.
func runCaptureCovered(client *Client, window string, reconnect func() (*Client, error), stdout, stderr io.Writer) (err error) {
	target := map[string]any{"window": window, "name": "host.window"}
	raw, err := client.Request("status.get", target)
	if err != nil {
		return err
	}
	before, err := regionsOf(raw)
	if err != nil {
		return err
	}
	if _, err := client.Request("diagnostics.window.draw-covered", map[string]any{"window": window, "draw": true}); err != nil {
		return err
	}
	stopped := make(chan struct{})
	ended := make(chan struct{})
	signals := make(chan os.Signal, 1)
	signal.Notify(signals, syscall.SIGINT, syscall.SIGTERM)
	Go("interrupt", func() {
		select {
		case <-ended:
			return
		case <-signals:
		}
		close(stopped)
		// The connection of the wait is closed only after another connection ended the covered drawing.
		var failure error
		if other, dialErr := reconnect(); dialErr != nil {
			failure = fmt.Errorf("the covered drawing of window %s did not end: %w", window, dialErr)
		} else {
			if _, offErr := other.Request("diagnostics.window.draw-covered", map[string]any{"window": window, "draw": false}); offErr != nil {
				failure = fmt.Errorf("the covered drawing of window %s did not end: %w", window, offErr)
			}
			if closeErr := other.Close(); closeErr != nil && failure == nil {
				failure = closeErr
			}
		}
		if closeErr := client.Close(); closeErr != nil && failure == nil {
			failure = closeErr
		}
		interrupted(failure)
	})
	defer func() {
		signal.Stop(signals)
		close(ended)
		select {
		case <-stopped:
			// The routine of the interrupt ends the covered drawing and the process.
			select {}
		default:
		}
		client.Notify = nil
		if _, offErr := client.Request("diagnostics.window.draw-covered", map[string]any{"window": window, "draw": false}); offErr != nil && err == nil {
			err = offErr
		}
	}()
	// A change that shows the regions drawn while a request waits for its answer is noted, so the answer is still read; only the
	// listening after the requests ends at such a change.
	listening, drawnSeen := false, false
	// report writes the regions that the wait waits for when they differ from those it wrote last.
	reported := ""
	report := func(waiting []string) error {
		line := "sok: capture waits for image regions " + strings.Join(waiting, ", ") + "\n"
		if line == reported {
			return nil
		}
		reported = line
		_, err := io.WriteString(stderr, line)
		return err
	}
	client.Notify = func(method string, raw json.RawMessage) error {
		if method != "status.changed" && method != "status.ended" {
			return nil
		}
		var notice struct {
			Window  string          `json:"window"`
			Name    string          `json:"name"`
			Surface *string         `json:"surface"`
			Reason  string          `json:"reason"`
			Value   json.RawMessage `json:"value"`
		}
		if err := json.Unmarshal(raw, &notice); err != nil {
			return fmt.Errorf("%s has unexpected params: %w", method, err)
		}
		if notice.Window != window || notice.Name != "host.window" || notice.Surface != nil {
			return nil
		}
		if method == "status.ended" {
			return fmt.Errorf("status host.window ended: %s", notice.Reason)
		}
		waiting, err := regionsWaiting(before, notice.Value)
		if err != nil {
			return err
		}
		if len(waiting) > 0 {
			if listening {
				return report(waiting)
			}
			return nil
		}
		drawnSeen = true
		if listening {
			return errRegionsDrawn
		}
		return nil
	}
	if _, err := client.Request("status.watch", target); err != nil {
		return err
	}
	current, err := client.Request("status.get", target)
	if err != nil {
		return err
	}
	waiting, err := regionsWaiting(before, current)
	if err != nil {
		return err
	}
	if len(waiting) > 0 && !drawnSeen {
		if err := report(waiting); err != nil {
			return err
		}
		listening = true
		if err := client.Listen(); !errors.Is(err, errRegionsDrawn) {
			return err
		}
	}
	client.Notify = nil
	if _, err := client.Request("status.unwatch", target); err != nil {
		return err
	}
	result, err := client.Request("diagnostics.capture.still", map[string]any{"window": window})
	if err != nil {
		return err
	}
	out, err := indent(result)
	if err != nil {
		return err
	}
	_, err = stdout.Write(out)
	return err
}

// UseRegistryAuthorities makes the registry download trust only the certificate authorities that the PEM file at path
// holds. The host of a diagnostic build calls it registry-ca (docs/spec/hosts.md#application-arguments).
func UseRegistryAuthorities(path string) error {
	data, err := os.ReadFile(path)
	if err != nil {
		return fileError(path, err)
	}
	// x509.CertPool.AppendCertsFromPEM skips a block that does not parse without its reason, so each block is parsed here.
	pool := x509.NewCertPool()
	count := 0
	for block, rest := pem.Decode(data); block != nil; block, rest = pem.Decode(rest) {
		if block.Type != "CERTIFICATE" {
			continue
		}
		count++
		certificate, err := x509.ParseCertificate(block.Bytes)
		if err != nil {
			return fmt.Errorf("%s: certificate %d does not parse: %w", path, count, err)
		}
		pool.AddCert(certificate)
	}
	if count == 0 {
		return fmt.Errorf("%s: the file holds no certificate", path)
	}
	DefaultFetcher.TLS = &tls.Config{RootCAs: pool}
	return nil
}
