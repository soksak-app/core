// Verifies that the three readers of the parity facts (docs/spec/host-parity.md#parity-facts) give the same facts for sources of the
// same meaning: acorn for JavaScript (scripts/parity/facts-js.mjs), go/parser for Go (scripts/parity-go.go) and syn for Rust
// (scripts/rust-syntax --parity). The Go and the Rust reader run through go run and cargo run, as scripts/check-parity.mjs runs them.
import assert from "node:assert/strict";
import test from "node:test";
import { javascriptRawFacts } from "../parity/facts-js.mjs";
import { rawFacts, runTool } from "../parity/facts.mjs";

const JS = `function run(command) {
  switch (command) {
    case "tab.title":
    case "page.done":
      return 1;
    case "runtime.x":
      throw new Error("x");
  }
}
host.on("view-call", f);
if (body.event === "program.state") {}
registry.method("surface.window", f);
if (method === "exposure.list") {}
manifest.surface;
loaded.exposes.commands;
function card() { element("div"); }
`;

const GO = `package bench

func (s *Shell) runViewCall(call viewCallEvent) error {
	switch call.Command {
	case "tab.title", "page.done":
		return nil
	case "runtime.x":
		return fmt.Errorf("view call %s is refused", call.Command)
	}
	return nil
}

func (s *Shell) event(name string, data []any) {
	switch name {
	case "view-call":
		s.viewCall(data)
	}
}

func (s *Shell) read(message message) {
	if message.Event == "program.state" {
		return
	}
	s.registry.Method("surface.window", s.surfaceSpace)
	_ = loaded.Exposes["commands"]
	if request.Method == "exposure.list" {
		return
	}
}

type PluginManifest struct {
	Surface any \`json:"surface"\`
}

func token(name string) int {
	switch name {
	case "bg":
		return 1
	}
	return 0
}

func (s *Shell) card() { ui.Box() }
`;

const RUST = `pub fn route(command: &str) -> Route {
    match command {
        "tab.title" | "page.done" => Route::Page,
        "runtime.x" => Route::Refused(format!("view call {command} is refused")),
        _ => Route::Refused(String::new()),
    }
}

impl App {
    pub fn emit(&self, name: &str, payload: &Value) -> Result<(), String> {
        match name {
            "view-call" => Ok(()),
            _ => Err(String::new()),
        }
    }
}

fn read(members: &Map<String, Value>, request: &Request, manifest: &Value) {
    let _ = match members.get("event").and_then(Value::as_str) {
        Some(event @ ("program.state")) => event,
        _ => return,
    };
    if request.method == "exposure.list" {}
    if request.method.as_str() == "surface.window" {}
    let _ = manifest["surface"].clone();
    let _ = loaded.exposes.get("commands");
}

// A function of a name that takes no payload is no event handler, so its arms name no host event.
fn token(look: &Look, name: &str) -> u8 {
    match name {
        "bg" => 1,
        _ => 0,
    }
}

impl Card {
    fn render(&self) -> Div {
        div().on_click(|_, _, _| {})
    }
}
`;

const facts = (result) => ({
  routed: [...result.routed].sort(), refused: [...result.refused].sort(), hostEvents: [...result.hostEvents].sort(),
  sidecarEvents: [...result.sidecarEvents].sort(), requests: [...result.requests].sort(), members: [...result.members].sort(),
});
const expected = {
  routed: ["page.done", "tab.title"], refused: ["runtime.x"], hostEvents: ["view-call"], sidecarEvents: ["program.state"],
  requests: ["exposure.list", "surface.window"], members: ["exposes.commands", "surface"],
};

test("the JavaScript reader gives the facts of the shared sources", () => {
  assert.deepEqual(facts(javascriptRawFacts({ file: "answer.js", text: JS, router: true })), expected);
});

test("the Go reader gives the facts of the shared sources", { timeout: 300000 }, () => {
  const [result] = rawFacts("Go", [{ file: "packages/bench/src/view_calls.go", text: GO, router: true, test: false }]);
  assert.equal(result.error, undefined);
  assert.deepEqual(facts(result), expected);
  assert.deepEqual(result.drawing.map(({ where, call }) => `${where} ${call}`), ["Shell.card ui.Box"]);
});

test("the native readers count builders, not utilities that only compute values", { timeout: 600000 }, () => {
  const go = `package bench\nfunc parse() { _ = ui.Hex(\"#fff\"); ui.Box() }`;
  const [goFacts] = rawFacts("Go", [{ file: "packages/bench/src/components_card.go", text: go, router: false, test: false }]);
  assert.deepEqual(goFacts.drawing.map(({ where, call }) => `${where} ${call}`), ["parse ui.Box"]);

  const rust = `fn list() -> Result<Vec<String>, String> { Ok(Vec::new()) }\nfn draw() { let _ = list(); gpui_kit::list("menu", anchor, rows); div(); }`;
  const [rustFacts] = rawFacts("Rust", [{ file: "packages/bench/src/components_card.rs", text: rust, router: false, test: false }]);
  assert.deepEqual(rustFacts.drawing.map(({ where, call }) => `${where} ${call}`), ["draw list", "draw div"]);
});

test("the Rust reader gives the facts of the shared sources, and the listener of a function without a binder element", { timeout: 600000 }, () => {
  const [result] = rawFacts("Rust", [{ file: "packages/bench/src/components_card.rs", text: RUST, router: true, test: false }]);
  assert.equal(result.error, undefined);
  assert.deepEqual(facts(result), expected);
  assert.deepEqual(result.listeners.map(({ where }) => where), ["Card::render"]);
  assert.deepEqual(result.drawing.map(({ where, call }) => `${where} ${call}`), ["Card::render div"]);
});

// A tool reads its input from a file, not from a pipe that node writes during spawnSync: on macOS that write can stall in kqueue
// while the reader waits, which left go run scripts/parity-go.go waiting on its input with the build lock held.
test("runTool gives the tool its input as a file on its standard input", () => {
  assert.equal(runTool("sh", ["-c", "test -f /dev/stdin && cat"], "the sources"), "the sources");
});
