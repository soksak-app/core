import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { directJsonWrites, jsonFloatMembers } from "../check-json-writes.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../..");
const scan = (files) => directJsonWrites(Object.keys(files), (file) => files[file]).map((line) => line.split(": ")[0]);

test("a darwin NSJSONSerialization write outside json_write.m is a finding, and a read, a comment and a test are not", () => {
  assert.deepEqual(scan({
    "packages/native/src/platform/darwin/a.m": [
      "NSData *d = [NSJSONSerialization dataWithJSONObject:v options:0 error:NULL];",
      "// [NSJSONSerialization dataWithJSONObject:v options:0 error:NULL] raises for NaN.",
      "id parsed = [NSJSONSerialization JSONObjectWithData:d options:0 error:NULL];",
      "[NSJSONSerialization writeJSONObject:v toStream:s options:0 error:NULL];",
    ].join("\n"),
    "packages/native/src/platform/darwin/json_write.m": "NSData *d = [NSJSONSerialization dataWithJSONObject:v options:0 error:&e];\n",
    "packages/native/tests/platform/darwin/a_test.m": "NSData *d = [NSJSONSerialization dataWithJSONObject:v options:0 error:NULL];\n",
  }), ["packages/native/src/platform/darwin/a.m:1", "packages/native/src/platform/darwin/a.m:4"]);
});

test("a serde_json write or conversion of Rust product code outside json_write.rs is a finding, and a test and a read are not", () => {
  assert.deepEqual(scan({
    "packages/host/rust/src/a.rs": [
      "let text = serde_json::to_string(&value)?;",
      "let bytes = serde_json::to_vec_pretty(&value)?;",
      "serde_json::to_writer(&mut out, &value)?;",
      "let value = serde_json::to_value(rect)?;",
      "let value: Value = serde_json::from_str(&text)?;",
      "// serde_json::to_string(&value) writes NaN as null.",
    ].join("\n"),
    "packages/host/rust/src/json_write.rs": "serde_json::to_vec(value)\n",
    "packages/host/rust/src/a_test.rs": "serde_json::to_vec(&value).unwrap();\n",
    "packages/sok/rust/src/b.rs": "serde_json::to_vec(&value)?;\n",
    "packages/sok/rust/src/json_write.rs": "serde_json::to_vec(value)\n",
    "packages/sok/rust/tests/b_test.rs": "serde_json::to_vec(&value).unwrap();\n",
    "packages/workbench-gpuikit/src/c.rs": "let value = serde_json::to_value(&next)?;\n",
    "packages/workbench-gpuikit/tests/c_test.rs": "serde_json::to_string(&value).unwrap();\n",
    "packages/host/gpuikit/src/d.rs": "serde_json::to_string(name)?;\n",
    "packages/host/tauriv2/src/e.rs": "serde_json::to_value(reply.clock)?;\n",
  }), [
    "packages/host/rust/src/a.rs:1", "packages/host/rust/src/a.rs:2", "packages/host/rust/src/a.rs:3", "packages/host/rust/src/a.rs:4",
    "packages/sok/rust/src/b.rs:1", "packages/workbench-gpuikit/src/c.rs:1", "packages/host/gpuikit/src/d.rs:1",
    "packages/host/tauriv2/src/e.rs:1",
  ]);
});

const floats = (files) => jsonFloatMembers(Object.keys(files), (file) => files[file]).map((line) => line.split(": ")[0]);

test("a json! member whose binding, parameter or field is declared f32 or f64 is a finding, and Finite, an integer and a test are not", () => {
  assert.deepEqual(floats({
    "packages/workbench-gpuikit/src/a.rs": [
      "struct Rect { x: f32, w: Option<f64>, id: u64 }",
      "struct Size { width: Finite }",
      "fn a(rect: Rect, scale: f64, count: u32, size: Size, place: Finite) -> Result<Value, String> {",
      "    let half = scale / 2.0;",
      '    let a = json!({"x": rect.x});',
      '    let b = json!({"id": rect.id, "count": count, "x": place, "w": size.width, "s": "f64"});',
      '    let c = json!({"scale": scale});',
      '    let d = json!({"half": half});',
      '    let e = json!({"x": f64::from(count)});',
      '    let f = json!({"ms": clock.elapsed().as_secs_f64()});',
      '    let g = json!({"w": json_number("w", rect.w.unwrap_or(0.0))?});',
      '    // json!({"x": rect.x}) turns NaN into null.',
      '    let h = json!({"w": rect.w});',
      "}",
    ].join("\n"),
    "packages/host/rust/src/json_write.rs": "fn a(x: f64) { json!({\"x\": x}) }\n",
    "packages/host/rust/src/a_test.rs": "fn a(x: f64) { json!({\"x\": x}) }\n",
  }), [
    "packages/workbench-gpuikit/src/a.rs:5", "packages/workbench-gpuikit/src/a.rs:7", "packages/workbench-gpuikit/src/a.rs:8",
    "packages/workbench-gpuikit/src/a.rs:9", "packages/workbench-gpuikit/src/a.rs:10", "packages/workbench-gpuikit/src/a.rs:13",
  ]);
});

test("a field read through self or a binding of another struct takes the type of that struct's field", () => {
  assert.deepEqual(floats({
    "packages/workbench-gpuikit/src/b.rs": [
      "struct Bar { progress: f32, x: Finite }",
      "struct Grid { x: u32 }",
      "impl Bar {",
      "    fn a(&self, grid: Grid) -> Value {",
      '        json!({"p": self.progress})',
      "    }",
      "    fn b(&self, grid: Grid) -> Value {",
      '        json!({"x": self.x, "g": grid.x})',
      "    }",
      "}",
    ].join("\n"),
  }), ["packages/workbench-gpuikit/src/b.rs:5"]);
});

test("a float taken through Finite::at in the member or in its let binding is not a finding", () => {
  assert.deepEqual(floats({
    "packages/workbench-gpuikit/src/c.rs": [
      "struct Rect { x: f32, w: f32 }",
      "fn a(rect: Rect, scale: f64, x: f64) -> Result<Value, String> {",
      '    let w = Finite::at("rect.w", rect.w)?;',
      '    let s = scale * 2.0;',
      '    let a = json!({"x": Finite::at("rect.x", rect.x)?, "w": w});',
      '    let b = json!({"s": s});',
      '    let v = json!({"x": Finite::at("v.x", rect.x)?});',
      '    let c = json!({"v": v});',
      "}",
    ].join("\n"),
  }), ["packages/workbench-gpuikit/src/c.rs:6"]);
});

test("a let bound to a struct literal takes the type of the struct, not of the floats it holds", () => {
  assert.deepEqual(floats({
    "packages/workbench-gpuikit/src/d.rs": [
      "struct Shape { origin: (f64, f64) }",
      "fn a(x: f32) -> Result<Value, String> {",
      "    let origin = (f64::from(x), 0.0);",
      "    let shape = Shape { origin };",
      '    let a = json!({"frame": shape.frame("a")?});',
      '    let b = json!({"o": origin});',
      "}",
    ].join("\n"),
  }), ["packages/workbench-gpuikit/src/d.rs:6"]);
});

test("structs of one name in several files all count: a field is a float only where every declaration of it is", () => {
  assert.deepEqual(floats({
    "packages/host/rust/src/e.rs": [
      "struct Report { time: String }",
      "struct Toast { time: f32 }",
      "fn a(found: Option<Report>) -> Value {",
      "    let Some(report) = found else { return Value::Null };",
      '    json!({"time": report.time})',
      "}",
      "fn b(report: Report) -> Value {",
      '    json!({"time": report.time})',
      "}",
    ].join("\n"),
    "packages/workbench-gpuikit/src/f.rs": [
      "struct Report { time: f32 }",
      "fn c(toast: Toast) -> Value {",
      '    json!({"time": toast.time})',
      "}",
    ].join("\n"),
  }), ["packages/workbench-gpuikit/src/f.rs:3"]);
});

test("a let takes a float from a float field it reads, from arithmetic with a float literal and from a closure that returns a float", () => {
  assert.deepEqual(floats({
    "packages/workbench-gpuikit/src/g.rs": [
      "struct Plane { width: f64, height: f64, count: u32 }",
      "fn rules(plane: &Plane, along: Vec<f64>) -> Vec<Value> {",
      "    let across = match axis { Axis::X => plane.height, Axis::Y => plane.width };",
      "    let hold = |v: f64| v.max(0.0).min(across);",
      "    let lines = plane.count;",
      "    for (line, place) in along.iter().enumerate() {",
      "        let at = place - 0.5;",
      "        let start = hold(at);",
      '        out.push(json!({"x": at}));',
      '        out.push(json!({"h": across}));',
      '        out.push(json!({"y": start}));',
      '        out.push(json!({"n": lines, "line": line, "y": 0, "w": 1}));',
      "    }",
      "}",
    ].join("\n"),
  }), ["packages/workbench-gpuikit/src/g.rs:9", "packages/workbench-gpuikit/src/g.rs:10", "packages/workbench-gpuikit/src/g.rs:11"]);
});

test("a closure is a float closure by the value it returns, not by the floats inside its block", () => {
  assert.deepEqual(floats({
    "packages/workbench-gpuikit/src/h.rs": [
      "fn a(icon: f64) -> Result<Value, String> {",
      "    let column = |depth: usize| {",
      "        let start = icon + depth as f64 * 2.0;",
      '        Ok::<_, String>(json!({"icon": Finite::at("icon", start)?}))',
      "    };",
      "    let width = |depth: usize| {",
      "        let start = icon + depth as f64;",
      "        start * 2.0",
      "    };",
      '    let a = json!({"c": column(1)?});',
      '    let b = json!({"w": width(1)});',
      "}",
    ].join("\n"),
  }), ["packages/workbench-gpuikit/src/h.rs:11"]);
});

test("a binding of if let, while let and let-else over a float Option is a float, and one over an integer Option is not", () => {
  assert.deepEqual(floats({
    "packages/workbench-gpuikit/src/i.rs": [
      "struct Cell { width: Option<f64>, height: Option<f32>, count: Option<u32> }",
      "struct Other { width: u32, height: u32 }",
      "impl Cell {",
      "    fn to_json(&self) -> Value {",
      "        if let Some(width) = self.width {",
      '            card["width"] = json!(width);',
      "        }",
      "        while let Some(height) = self.height {",
      '            card["height"] = json!(height);',
      "        }",
      "        let Some(count) = self.count else { return card };",
      '        card["count"] = json!(count);',
      '        card["w"] = json!(Finite::at("w", width)?);',
      "    }",
      "}",
    ].join("\n"),
  }), ["packages/workbench-gpuikit/src/i.rs:6", "packages/workbench-gpuikit/src/i.rs:9"]);
});

test("a call of a function or method whose every declaration returns a float is a float", () => {
  assert.deepEqual(floats({
    "packages/workbench-gpuikit/src/j.rs": [
      "struct Grid { cols: u32 }",
      "impl Grid {",
      "    pub fn width(&self) -> f64 { 1.0 }",
      "    pub fn gap(&self, at: (u32, u32)) -> Option<f32> { None }",
      "    pub fn count(&self) -> u32 { self.cols }",
      "    pub fn size(&self) -> f64 { 1.0 }",
      "}",
      "fn total<T>(grid: &Grid) -> f32 where T: Copy { 1.0 }",
      "fn a(grid: &Grid) -> Result<Value, String> {",
      '    let w = json!({"w": grid.width()});',
      '    let g = json!({"g": grid.gap((1, 2))});',
      '    let c = json!({"c": grid.count()});',
      '    let t = json!({"t": total::<u8>(grid)});',
      '    let s = json!({"s": Finite::at("s", grid.width())?});',
      '    let z = json!({"z": grid.size()});',
      "}",
    ].join("\n"),
    "packages/host/rust/src/k.rs": [
      "struct Text;",
      "impl Text { fn size(&self) -> usize { 0 } }",
    ].join("\n"),
  }), ["packages/workbench-gpuikit/src/j.rs:10", "packages/workbench-gpuikit/src/j.rs:11", "packages/workbench-gpuikit/src/j.rs:13",
    "packages/workbench-gpuikit/src/j.rs:15",
  ]);
});

test("a call of a function whose every declaration returns Result of a float is a float when ? unwraps it", () => {
  assert.deepEqual(floats({
    "packages/workbench-gpuikit/src/l.rs": [
      "fn factor(name: &str) -> Result<f64, String> { Ok(1.0) }",
      "fn a() -> Result<Value, String> {",
      '    let f = json!({"f": factor("frame")?});',
      '    let ok = json!({"ok": factor("frame").is_ok()});',
      '    let next = factor("card")?;',
      '    let n = json!({"n": next});',
      "}",
    ].join("\n"),
  }), ["packages/workbench-gpuikit/src/l.rs:3", "packages/workbench-gpuikit/src/l.rs:6"]);
});

test("a binding of a tuple pattern in a closure, a for, a let or an if let takes its element type from the collection or annotation", () => {
  assert.deepEqual(floats({
    "packages/workbench-gpuikit/src/m.rs": [
      "struct Plan { weights: Vec<(String, f64)>, names: Vec<(String, u32)>, sizes: HashMap<String, f32> }",
      "fn a(plan: &Plan, pairs: &[(u32, f64)]) -> Result<Value, String> {",
      '    let w = plan.weights.iter().map(|(id, factor)| json!({"id": id, "f": factor})).collect();',
      '    let n = plan.names.iter().map(|(id, count)| json!({"id": id, "c": count})).collect();',
      "    for (name, size) in &plan.sizes {",
      '        out.push(json!({"n": name, "s": size}));',
      "    }",
      "    for (index, (at, part)) in pairs.iter().enumerate() {",
      '        out.push(json!({"i": index, "a": at}));',
      '        out.push(json!({"p": part}));',
      "    }",
      "    let (left, right): (u32, f32) = split();",
      '    let l = json!({"l": left});',
      '    let r = json!({"r": right});',
      '    let t = pairs.iter().map(|(at, part): &(u32, f64)| json!({"at": at})).collect();',
      '    let f = plan.weights.iter().map(|(id, factor)| json!({"f": Finite::at("f", *factor)?})).collect();',
      "}",
    ].join("\n"),
  }), [
    "packages/workbench-gpuikit/src/m.rs:3", "packages/workbench-gpuikit/src/m.rs:6", "packages/workbench-gpuikit/src/m.rs:10",
    "packages/workbench-gpuikit/src/m.rs:14",
  ]);
});

test("a binding of an enum variant pattern takes the declared type of the variant's member", () => {
  assert.deepEqual(floats({
    "packages/workbench-gpuikit/src/n.rs": [
      "struct Card { width: f64, id: u64 }",
      "enum Node { Card(Card), Gap(f32), Split { ratio: f64, count: u32 }, Leaf(u32) }",
      "fn a(node: &Node) -> Value {",
      "    match node {",
      '        Node::Card(card) => json!({"w": card.width, "id": card.id}),',
      '        Node::Gap(gap) => json!({"g": gap}),',
      '        Node::Split { ratio, count } => json!({"r": ratio}),',
      '        Node::Split { count, .. } => json!({"c": count}),',
      '        Node::Leaf(leaf) => json!({"l": leaf}),',
      "    }",
      '    if let Node::Split { ratio: share, .. } = node { return json!({"s": share}); }',
      "}",
      "impl Node {",
      "    fn b(&self) -> Value {",
      '        if let Self::Gap(space) = self { return json!({"g": space}); }',
      "    }",
      "}",
    ].join("\n"),
  }), [
    "packages/workbench-gpuikit/src/n.rs:5", "packages/workbench-gpuikit/src/n.rs:6", "packages/workbench-gpuikit/src/n.rs:7",
    "packages/workbench-gpuikit/src/n.rs:11", "packages/workbench-gpuikit/src/n.rs:15",
  ]);
});

test("a method of a receiver of known type returns the type of that impl, and zip pairs the elements of both sides", () => {
  assert.deepEqual(floats({
    "packages/workbench-gpuikit/src/o.rs": [
      "struct Font;",
      "impl Font { fn weight(&self, name: &str) -> FontWeight { FontWeight::Normal } }",
      "enum Shape { Split { children: Vec<Shape> }, Card { id: u64 } }",
      "impl Shape { fn weight(&self) -> f64 { 1.0 } }",
      "fn a(shape: &Shape, font: &Font, members: Vec<String>) -> Value {",
      "    if let Shape::Split { children } = shape {",
      '        let w = members.iter().zip(children).map(|(member, child)| json!({"m": member, "w": child.weight()})).collect();',
      "    }",
      '    let f = json!({"f": font.weight("body")});',
      '    let s = json!({"s": shape.weight()});',
      "}",
    ].join("\n"),
  }), ["packages/workbench-gpuikit/src/o.rs:7", "packages/workbench-gpuikit/src/o.rs:10"]);
});

test("the product code builds no json! float without Finite", () => {
  const files = execFileSync("git", ["ls-files"], { cwd: ROOT, encoding: "utf8" }).split("\n").filter(Boolean);
  assert.deepEqual(jsonFloatMembers(files, (file) => readFileSync(join(ROOT, file), "utf8")), []);
});

test("the product code writes JSON only through the refusing writer of its language", () => {
  const files = execFileSync("git", ["ls-files"], { cwd: ROOT, encoding: "utf8" }).split("\n").filter(Boolean);
  assert.deepEqual(directJsonWrites(files, (file) => readFileSync(join(ROOT, file), "utf8")), []);
});
