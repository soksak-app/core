package host

// The record of the endpoint methods (docs/spec/logging.md#entrances): every method that a client of the endpoint calls is
// the event `host.endpoint.call`, whether or not the performance trace is on.

import (
	"errors"
	"time"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// refusalReason is the reason of a failed request whose error is an answer that the method gives by design, or "": agent.surface
// refuses a process that belongs to no surface with 1014, which is how a caller learns that it runs outside every surface
// (docs/spec/sidecars.md#process-identity), so the refusal is no failure of the application.
func refusalReason(method string, err error) string {
	var coded *RPCError
	if method == "agent.surface" && errors.As(err, &coded) && coded.Code == codeNoSurfaceOf {
		return "process-of-no-surface"
	}
	return ""
}

// recordEndpointCall stores the event of one request: the method name, the arguments cut to CallTextBytes before they are
// copied, the result and the error text cut the same way, and the microseconds since started. A failed request is at the level
// `warn`, and a refusal that the method gives by design (refusalReason) at the level `info` with its reason.
func recordEndpointCall(req request, started time.Time, err error) {
	micros := time.Since(started).Microseconds()
	// The gate is asked before the arguments are cut and the fields are built: a request that the policy does not store costs one branch.
	level := LevelWarn
	reason := ""
	if err == nil {
		level = LevelDebug
	} else if reason = refusalReason(methodOf(req), err); reason != "" {
		level = LevelInfo
	}
	if !GateEvent(ClassCall, level) {
		return
	}
	// A request without params has the arguments `null`, as one whose params are null.
	args, truncated := "null", false
	if len(req.Params) > 0 {
		args, truncated = sok.CutText(req.Params, CallTextBytes)
	}
	if err == nil {
		EmitHost(LevelDebug, "host.endpoint.call", map[string]any{
			"name": methodOf(req), "args": args, "micros": micros, "ok": true, "truncated": truncated,
		})
		return
	}
	// The text is the code and the message that the client receives.
	text, cut := sok.CutText(resultError(err), CallTextBytes)
	fields := map[string]any{
		"name": methodOf(req), "args": args, "micros": micros, "ok": false, "truncated": truncated || cut, "error": text,
	}
	if reason != "" {
		fields["reason"] = reason
	}
	EmitHost(level, "host.endpoint.call", fields)
}
