package host

// The record of the endpoint methods (docs/spec/logging.md#entrances): every method that a client of the endpoint calls is
// the event `host.endpoint.call`, whether or not the performance trace is on.

import (
	"errors"
	"time"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// refusalReason is the reason of a failed request whose error refuses the request itself, or "". Such a refusal is the answer
// that the requester receives for its own fault or for a request that came early, and no failure of the application
// (docs/spec/logging.md#entrances): params that the method refuses (-32602), a name that nothing declares (1001), a declared name
// that no owner has registered yet (1002), and agent.surface for a process of no surface (1014), which is how a caller learns that
// it runs outside every surface (docs/spec/sidecars.md#process-identity). Every other error can come from a failure of the
// application or of its documents and keeps no reason.
func refusalReason(method string, err error) string {
	var coded *RPCError
	if !errors.As(err, &coded) {
		return ""
	}
	switch {
	case coded.Code == codeInvalidParams:
		return "invalid-params"
	case coded.Code == codeUnknownName:
		return "unknown-name"
	case coded.Code == codeUnregistered:
		return "not-registered"
	case method == "agent.surface" && coded.Code == codeNoSurfaceOf:
		return "process-of-no-surface"
	}
	return ""
}

// recordEndpointCall stores the event of one request: the method name, the arguments cut to CallTextBytes before they are
// copied, the result and the error text cut the same way, and the microseconds since started. A failed request is at the level
// `warn`, and a refusal of the request itself (refusalReason) at the level `info` with its reason.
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
