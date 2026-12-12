// Verifies that the three readers of the parity facts (docs/spec/host-parity.md#parity-facts) give the same facts for sources of the
// same meaning: acorn for JavaScript (scripts/parity/facts-js.mjs), go/parser for Go (scripts/parity-go.go) and syn for Rust
// (scripts/rust-syntax --parity). The Go and the Rust reader run through go run and cargo run, as scripts/check-parity.mjs runs them.
import assert from "node:assert/strict";
import test from "node:test";
import { javascriptRawFacts } from "../parity/facts-js.mjs";
import { generatedBlocks, rawFacts, runTool } from "../parity/facts.mjs";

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
  // ui.Box() sets nothing of its look, so it places and draws nothing (docs/spec/host-parity.md rule 3).
  assert.deepEqual(result.drawing, []);
});

test("the native readers count builders, not utilities that only compute values", { timeout: 600000 }, () => {
  const go = `package bench\nfunc parse() { _ = ui.Hex(\"#fff\"); ui.Box(c).Radius(4) }`;
  const [goFacts] = rawFacts("Go", [{ file: "packages/bench/src/components_card.go", text: go, router: false, test: false }]);
  assert.deepEqual(goFacts.drawing.map(({ where, call }) => `${where} ${call}`), ["parse ui.Box"]);

  const rust = `fn list() -> Result<Vec<String>, String> { Ok(Vec::new()) }\nfn draw() { let _ = list(); gpui_kit::list("menu", anchor, rows).bg(look.card); div().rounded_md(); }`;
  const [rustFacts] = rawFacts("Rust", [{ file: "packages/bench/src/components_card.rs", text: rust, router: false, test: false }]);
  assert.deepEqual(rustFacts.drawing.map(({ where, call }) => `${where} ${call}`), ["draw list", "draw div"]);
});

test("the Rust reader gives the facts of the shared sources, and the listener of a function without a binder element", { timeout: 600000 }, () => {
  const [result] = rawFacts("Rust", [{ file: "packages/bench/src/components_card.rs", text: RUST, router: true, test: false }]);
  assert.equal(result.error, undefined);
  assert.deepEqual(facts(result), expected);
  assert.deepEqual(result.listeners.map(({ where }) => where), ["Card::render"]);
  // div().on_click(...) only takes a pointer, so it draws nothing (docs/spec/host-parity.md rule 3).
  assert.deepEqual(result.drawing, []);
});

// A drawing site of a native workbench is one element-builder chain: the root call (ui.<Name> of mygo, an element builder of GPUI) with
// the methods chained on it, on a variable that holds it, and on the parameter of a closure of when, when_some or map of it. The chain
// draws when one of its methods is a drawing setter of scripts/parity/drawing-setters.json; a chain of placement methods only (size,
// gap, padding, children, handlers, ...) draws nothing. The site stands at the line of the root call. The Go and the Rust fixture have
// the same meaning, function by function. An icon or an image draws its source: ui.Icon and ui.Image of mygo, img and svg().path of GPUI.
const GO_CHAINS = `package bench

func placed(c *ui.Context) ui.Element {
	return ui.Row(c).Gap(4).Padding(1, 2, 3, 4).Size(10, 10).OnClick(func() {}).Children(func() {})
}

func filled(c *ui.Context) ui.Element {
	return ui.Box(c).
		Size(4, 4).
		Background(look.Card)
}

func nested(c *ui.Context) ui.Element {
	return ui.Row(c).Background(look.Card).Gap(2).Children(func() {
		ui.Text(c, "x").
			TextColor(look.Muted)
	})
}

func held(c *ui.Context) ui.Element {
	row := ui.Row(c)
	row.Gap(2)
	row.Radius(4)
	plain := ui.Column(c)
	plain.Gap(2).Grow(1)
	return row
}

// generated:begin chip by scripts/generate-components.mjs
func chip(c *ui.Context) ui.Element {
	return ui.Box(c).Radius(4)
}
// generated:end chip

func pictured(c *ui.Context) {
	ui.Icon(c, mark).Size(4, 4)
	ui.Image(c, picture).Size(4, 4)
}
`;

const RUST_CHAINS = `fn placed() -> Div {
    div().gap(px(4.)).p(px(1.)).size(px(10.)).on_click(|_, _, _| {}).child("x")
}

fn filled() -> Div {
    div()
        .size(px(4.))
        .bg(look.card)
}

fn nested() -> Div {
    div().bg(look.card).gap(px(2.)).child(
        div()
            .text_color(look.muted)
            .child("x"),
    )
}

fn held(on: bool) -> Div {
    let mut row = div();
    row = row.gap(px(2.));
    let row = row.when(on, |this| this.rounded(px(4.)));
    let plain = div().gap(px(2.));
    let _ = plain.flex_grow();
    row
}

// generated:begin chip by scripts/generate-components.mjs
fn chip() -> Div {
    div().rounded(px(4.))
}
// generated:end chip

fn pictured() {
    svg().path("mark.svg").size(px(4.));
    img(picture).size(px(4.));
}
`;

/** The drawing sites of raw facts as `<where> <call> <line> <generated block or ->`. */
const sites = (text, result) => {
  const generated = generatedBlocks(text);
  return result.drawing.map(({ where, call, line }) => `${where} ${call} ${line} ${generated(line) ?? "-"}`);
};

test("a Go drawing site is a ui builder chain that sets a look, at the line of its root", { timeout: 300000 }, () => {
  const [result] = rawFacts("Go", [{ file: "packages/bench/src/components_chain.go", text: GO_CHAINS, router: false, test: false }]);
  assert.equal(result.error, undefined);
  assert.deepEqual(sites(GO_CHAINS, result), [
    "filled ui.Box 8 -", "nested ui.Row 14 -", "nested ui.Text 15 -", "held ui.Row 21 -", "chip ui.Box 31 chip", "pictured ui.Icon 36 -", "pictured ui.Image 37 -",
  ]);
});

test("a Rust drawing site is a GPUI builder chain that sets a look, at the line of its root", { timeout: 600000 }, () => {
  const [result] = rawFacts("Rust", [{ file: "packages/bench/src/components_chain.rs", text: RUST_CHAINS, router: false, test: false }]);
  assert.equal(result.error, undefined);
  assert.deepEqual(sites(RUST_CHAINS, result), [
    "filled div 6 -", "nested div 12 -", "nested div 13 -", "held div 20 -", "chip div 30 chip", "pictured svg 35 -", "pictured img 36 -",
  ]);
});

// A tool reads its input from a file, not from a pipe that node writes during spawnSync: on macOS that write can stall in kqueue
// while the reader waits, which left go run scripts/parity-go.go waiting on its input with the build lock held.
test("runTool gives the tool its input as a file on its standard input", () => {
  assert.equal(runTool("sh", ["-c", "test -f /dev/stdin && cat"], "the sources"), "the sources");
});
