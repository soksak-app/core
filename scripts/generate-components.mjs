// Writes the components of docs/spec/components.json into each workbench, so a component is declared once and every workbench draws
// it from that declaration (docs/spec/host-parity.md#components-from-one-spec).
//
// A component of the spec names its parts, its element name, its role, its look in chrome metrics and theme tokens of
// packages/workbench/workbench.json, the look of each state and the behaviors that each target maps once. Each writer turns a component
// into the source of its target, and the source stands in a generated block of the component file of its family:
//
//   page   packages/workbench/components-<family>.js   the factory <name>Element
//          packages/workbench/app.css                  the rules of its class
//   mygo   packages/workbench-mygo/src/components_<family>.go   the draw method <name> of the Shell
//
// A block starts with a line `generated:begin <name>` and ends with a line `generated:end <name>` in the comment syntax of its file. The
// text outside the blocks stays hand-written. scripts/check-generated-copies.mjs compares each block with what the writer gives now and
// fails on a difference, a missing block and a block that no component of the spec names.
//
//   node scripts/generate-components.mjs     writes every block
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("../", import.meta.url));

/** The spec of the components and the declaration whose chrome metrics and theme tokens it reads, from the repository root. */
export const SPEC = "docs/spec/components.json";
export const DECLARATION = "packages/workbench/workbench.json";

const PARAM_KINDS = Object.freeze(["element", "text", "color"]);
const PART_KINDS = Object.freeze(["text", "button"]);
const LOOK_KEYS = Object.freeze(["font", "size", "line", "wrap", "color", "underline"]);
const STATES = Object.freeze(["hover"]);
const BEHAVIORS = Object.freeze(["press"]);
const ROLES = Object.freeze([null, "button"]);
const TARGET_NAMES = Object.freeze(["page", "mygo", "gpuikit"]);
const COMPONENT_KEYS = Object.freeze(["name", "family", "summary", "element", "role", "params", "parts", "look", "states", "behaviors", "targets"]);

/** Fails with the component and what is wrong. */
const refuse = (component, text) => {
  throw new Error(`${SPEC}: component ${component}: ${text}`);
};

/** Refuses a field of object that keys does not name, so the spec holds no field that no writer reads. */
function onlyKeys(component, where, object, keys) {
  for (const key of Object.keys(object)) if (!keys.includes(key)) refuse(component, `${where} has the unknown field ${key}`);
}

/**
 * Reads the spec against the declaration: every field is known, every metric is a chrome metric, every color a parameter of the
 * component or a theme token, and each name is a component once. Returns the components in the order of the spec.
 */
export function readSpec(spec, declaration) {
  const chrome = declaration.chrome ?? {};
  const tokens = new Set((declaration.themeTokens ?? []).map((token) => token.replace(/^--/, "")));
  const metric = (name, key, value) => {
    if (!Object.hasOwn(chrome, value)) refuse(name, `look ${key} names ${value}, which is no chrome metric of ${DECLARATION}`);
  };
  const seen = new Set();
  return spec.components.map((component) => {
    const { name } = component;
    if (typeof name !== "string" || !/^[a-z][A-Za-z0-9]*$/.test(name)) throw new Error(`${SPEC}: a component has the name ${name}`);
    if (seen.has(name)) refuse(name, "is declared twice");
    seen.add(name);
    onlyKeys(name, "the component", component, COMPONENT_KEYS);
    if (!/^[a-z]+$/.test(component.family ?? "")) refuse(name, `has the family ${component.family}`);
    if (!ROLES.includes(component.role)) refuse(name, `has the role ${component.role}`);
    const params = new Map();
    for (const param of component.params) {
      onlyKeys(name, `the parameter ${param.name}`, param, ["name", "kind", "optional", "default"]);
      if (!PARAM_KINDS.includes(param.kind)) refuse(name, `the parameter ${param.name} has the kind ${param.kind}`);
      if (param.kind === "color" && param.default !== undefined && !tokens.has(param.default)) {
        refuse(name, `the parameter ${param.name} defaults to ${param.default}, which is no theme token`);
      }
      params.set(param.name, param);
    }
    if (params.get(component.element)?.kind !== "element") refuse(name, `its element ${component.element} is no parameter of the kind element`);
    if (!PART_KINDS.includes(component.parts.kind)) refuse(name, `has the part ${component.parts.kind}`);
    if (params.get(component.parts.text)?.kind !== "text") refuse(name, `its part shows ${component.parts.text}, which is no text parameter`);
    if (component.parts.kind === "button" && component.role !== "button") refuse(name, "a button part needs the role button");
    const color = (where, value) => {
      if (params.get(value)?.kind === "color") return;
      if (!tokens.has(value)) refuse(name, `${where} color ${value} is no color parameter and no theme token`);
    };
    const look = (where, value) => {
      onlyKeys(name, where, value, LOOK_KEYS);
      for (const key of ["font", "size", "line"]) if (value[key] !== undefined) metric(name, key, value[key]);
      if (value.wrap !== undefined && value.wrap !== "none") refuse(name, `${where} wrap ${value.wrap} is not none`);
      if (value.color !== undefined) color(where, value.color);
      if (value.underline !== undefined && typeof value.underline !== "boolean") refuse(name, `${where} underline is not a boolean`);
    };
    look("the look", component.look);
    for (const state of component.states) {
      onlyKeys(name, `the state ${state.state}`, state, ["state", "look", "design"]);
      if (!STATES.includes(state.state)) refuse(name, `has the state ${state.state}`);
      look(`the state ${state.state}`, state.look);
    }
    for (const behavior of component.behaviors) if (!BEHAVIORS.includes(behavior)) refuse(name, `has the behavior ${behavior}`);
    if (component.behaviors.includes("press") !== (component.role === "button")) refuse(name, "a press needs the role button and a button needs press");
    for (const [target, value] of Object.entries(component.targets ?? {})) {
      if (!TARGET_NAMES.includes(target)) refuse(name, `has the target ${target}`);
      onlyKeys(name, `the target ${target}`, value, ["class", "inherits", "reason"]);
      for (const key of value.inherits ?? []) if (!["font"].includes(key)) refuse(name, `the target ${target} inherits ${key}`);
      if (value.inherits !== undefined && typeof value.reason !== "string") refuse(name, `the target ${target} inherits without a reason`);
    }
    if (typeof component.targets?.page?.class !== "string") refuse(name, "names no class of the page");
    return component;
  });
}

/** The parameters of a component of one kind. */
const paramsOf = (component, kind) => component.params.filter((param) => param.kind === kind);

/** The look of a component that a target draws: the look of the spec without what the target inherits. */
function lookOf(component, target) {
  const look = { ...component.look };
  for (const key of component.targets?.[target]?.inherits ?? []) delete look[key];
  return look;
}

// ---- page ----------------------------------------------------------------------------------------------------------------------------

/** The factory of a component on the page and its parameters: doc, the text, then the element name, in the order of the spec. */
function pageFactory(component) {
  const element = component.params.find((param) => param.name === component.element);
  const text = component.params.find((param) => param.name === component.parts.text);
  const arg = (param) => {
    if (param.default !== undefined) return `${param.name} = ${JSON.stringify(param.default)}`;
    if (param.optional) return `${param.name} = null`;
    return param.name;
  };
  const tag = component.parts.kind === "button" ? "button" : "span";
  const exposed = element.optional ? `when ${element.name} is a string` : `as the element ${element.name}`;
  const lines = [
    `/** Creates ${component.summary} in the document doc, showing ${text.name}, exposed ${exposed}. */`,
    `export function ${component.name}Element(doc, ${[text, element].map(arg).join(", ")}) {`,
    `  const el = doc.createElement(${JSON.stringify(tag)});`,
    `  el.className = ${JSON.stringify(component.targets.page.class)};`,
  ];
  if (tag === "button") lines.push(`  el.type = "button";`);
  lines.push(element.optional ? `  if (${element.name} !== null) el.dataset.expose = ${element.name};` : `  el.dataset.expose = ${element.name};`);
  lines.push(`  el.textContent = ${text.name};`, "  return el;", "}");
  return lines.join("\n");
}

/** The CSS declarations of a look on the page. A color parameter draws its default token, or the color of the bar when it has none. */
function pageDeclarations(component, look) {
  const out = [];
  if (look.font !== undefined) out.push(`font-family:var(--${look.font})`);
  if (look.size !== undefined) out.push(`font-size:var(--${look.size})`);
  if (look.line !== undefined) out.push(`line-height:var(--${look.line})`);
  if (look.wrap === "none") out.push("flex:none", "white-space:nowrap");
  return out;
}

/** The CSS color of a look on the page, or null when the element takes the color of its bar. */
function pageColor(component, value) {
  if (value === undefined) return null;
  const param = component.params.find((item) => item.name === value && item.kind === "color");
  if (param === undefined) return `var(--${value})`;
  return param.default === undefined ? null : `var(--${param.default})`;
}

/** The rules of a component on the page, one per line as app.css writes them. */
function pageRules(component) {
  const page = component.targets.page;
  const selector = component.parts.kind === "button" ? `button.${page.class}` : `.${page.class}`;
  const declarations = pageDeclarations(component, lookOf(component, "page"));
  // A button part draws no box of the system: no border, no background and no padding, and a press shows the pointer.
  if (component.parts.kind === "button") declarations.push("border:0", "background:none", "padding:0");
  const color = pageColor(component, component.look.color);
  if (color !== null) declarations.push(`color:${color}`);
  if (component.behaviors.includes("press")) declarations.push("cursor:pointer");
  const rules = [`${selector}{${declarations.join(";")}}`];
  for (const state of component.states) {
    const stateDeclarations = [];
    const stateColor = pageColor(component, state.look.color);
    if (stateColor !== null) stateDeclarations.push(`color:${stateColor}`);
    if (state.look.underline === true) stateDeclarations.push("text-decoration:underline");
    rules.push(`${selector}:${state.state}{${stateDeclarations.join(";")}}`);
  }
  return rules.join("\n");
}

// ---- mygo ----------------------------------------------------------------------------------------------------------------------------

/** The Go name of a declared name: statusbar-text is statusbarText, and fg2 with upper is Fg2. */
const goName = (name, upper = false) => {
  const camel = name.replace(/-(\w)/g, (_, ch) => ch.toUpperCase());
  return upper ? camel[0].toUpperCase() + camel.slice(1) : camel;
};

/** Wraps a comment text into lines of at most 140 columns that start with prefix. */
function commentLines(prefix, text) {
  const lines = [];
  let line = prefix;
  for (const word of text.split(" ")) {
    if (line !== prefix && `${line} ${word}`.length > 140) {
      lines.push(line);
      line = prefix;
    }
    line = line === prefix ? `${prefix} ${word}` : `${line} ${word}`;
  }
  lines.push(line);
  return lines;
}

/** The Go color of a look: a color parameter by its name, a theme token from the palette of the shell. */
function goColor(component, value) {
  return component.params.some((param) => param.name === value && param.kind === "color") ? value : `s.palette.${goName(value, true)}`;
}

/** The builder chain of a text of a look in mygo, after ui.Text. */
function goText(component, look) {
  let chain = "";
  if (look.wrap === "none") chain += ".SingleLine()";
  if (look.font !== undefined) chain += `.Font(s.options.Declared.ChromeValue(${JSON.stringify(look.font)}))`;
  if (look.size !== undefined) chain += `.FontSize(s.metrics.${goName(look.size)})`;
  if (look.line !== undefined) chain += `.FixedLineHeight(lineBox(s.metrics.${goName(look.size)}, s.metrics.${goName(look.line)}))`;
  return chain;
}

/** The draw method of a component on the Shell of mygo: the element name, the command of a press, the texts, then the colors. */
function goMethod(component) {
  const element = component.params.find((param) => param.name === component.element);
  const text = component.params.find((param) => param.name === component.parts.text);
  const press = component.behaviors.includes("press");
  const strings = [element.name, ...(press ? ["command"] : []), ...paramsOf(component, "text").map((param) => param.name)];
  const colors = paramsOf(component, "color").map((param) => param.name);
  const look = lookOf(component, "mygo");
  const hover = component.states.find((state) => state.state === "hover");
  const exposed = element.optional ? `A nonempty ${element.name} exposes the item as the element of that name, whose text the commands read.`
    : press ? `It presses the command command under the element name ${element.name}.` : `It is the element ${element.name}.`;
  const lines = [
    ...commentLines("//", `${component.name} draws ${component.summary}, showing ${text.name} in the color ${look.color}. ${exposed}`),
    `func (s *Shell) ${component.name}(c *ui.Context, ${strings.join(", ")} string, ${colors.join(", ")} ui.Color) {`,
  ];
  const textLine = (at) => `ui.Text(${at}, ${text.name})${goText(component, look)}.TextColor(${goColor(component, look.color)})`;
  if (press) {
    const role = component.role === "button" ? `.Role(ui.RoleButton).Label(${text.name})` : "";
    lines.push(`\tbutton := s.binder.Press(c, ${element.name}, command, "", nil)${role}`);
    if (hover === undefined) {
      lines.push(`\tbutton.Children(func() {`, `\t\t${textLine("c")}`, "\t})");
    } else {
      lines.push(...commentLines("\t//", `The hover draws ${hoverText(hover)} (${hover.design}).`));
      lines.push("\thovered := button.Hovered()");
      if (hover.look.color !== undefined) lines.push("\tif hovered {", `\t\t${look.color} = ${goColor(component, hover.look.color)}`, "\t}");
      lines.push("\tbutton.Children(func() {");
      if (hover.look.underline === true) lines.push(`\t\ttext := ${textLine("c")}`, "\t\tif hovered {", "\t\t\ttext = text.Underline()", "\t\t}");
      else lines.push(`\t\t${textLine("c")}`);
      lines.push("\t})");
    }
  } else if (element.optional) {
    lines.push("\tat := c", `\tif ${element.name} != "" {`, `\t\tat = s.binder.Name(c, ${element.name}, "")`, "\t}", `\t${textLine("at")}`);
  } else {
    lines.push(`\t${textLine(`s.binder.Name(c, ${element.name}, "")`)}`);
  }
  lines.push("}");
  return lines.join("\n");
}

/** What the hover of a component draws, in words. */
function hoverText(hover) {
  const parts = [];
  if (hover.look.color !== undefined) parts.push(`the label in the token ${hover.look.color}`);
  if (hover.look.underline === true) parts.push("underlines it");
  return parts.join(" and ");
}

// ---- targets -------------------------------------------------------------------------------------------------------------------------

/** A comment line in the syntax of a file. */
const commentLine = (style, text) => (style === "css" ? `/* ${text} */` : `// ${text}`);

/**
 * The targets that the writers fill: for each, the file of a family, its comment syntax and the text of a component in it. The order is
 * the order in which the findings name them.
 */
export const TARGETS = Object.freeze([
  { target: "page", file: (family) => `packages/workbench/components-${family}.js`, comment: "js", write: pageFactory },
  { target: "page", file: () => "packages/workbench/app.css", comment: "css", write: pageRules },
  { target: "mygo", file: (family) => `packages/workbench-mygo/src/components_${family}.go`, comment: "go", pad: true, write: goMethod },
]);

const BEGIN = "generated:begin";
const END = "generated:end";
const beginLine = (style, name) => commentLine(style, `${BEGIN} ${name} by scripts/generate-components.mjs from ${SPEC}; edit the spec, not this block`);
const endLine = (style, name) => commentLine(style, `${END} ${name}`);

/** The generated blocks of a text: name → {start, end}, the line indexes of its two marker lines. Refuses an unpaired marker. */
export function blocksOf(text, path) {
  const lines = text.split("\n");
  const blocks = new Map();
  let open = null;
  lines.forEach((line, index) => {
    const marker = /(?:\/\/|\/\*)\s*generated:(begin|end) (\w+)/.exec(line);
    if (marker === null) return;
    const [, kind, name] = marker;
    if (kind === "begin") {
      if (open !== null) throw new Error(`${path}:${index + 1}: the block ${name} begins inside the block ${open.name}`);
      if (blocks.has(name)) throw new Error(`${path}:${index + 1}: the block ${name} stands twice`);
      open = { name, start: index };
    } else {
      if (open?.name !== name) throw new Error(`${path}:${index + 1}: the block ${name} ends without its begin`);
      blocks.set(name, { start: open.start, end: index });
      open = null;
    }
  });
  if (open !== null) throw new Error(`${path}:${open.start + 1}: the block ${open.name} has no end`);
  return blocks;
}

/** The spec as the repository holds it under root. */
export function repositorySpec(root = ROOT) {
  const read = (path) => JSON.parse(readFileSync(join(root, path), "utf8"));
  return readSpec(read(SPEC), read(DECLARATION));
}

/**
 * Compares the generated blocks of every target file under root with what the writers give for components. Returns {files, findings}:
 * files maps each target file to its text with every block written, and findings names each block that differs, is missing, or stands
 * in a file without a component of that name.
 */
export function componentOutputs(components, root = ROOT) {
  const byFile = new Map();
  for (const target of TARGETS) {
    for (const component of components) {
      const path = target.file(component.family);
      if (!byFile.has(path)) byFile.set(path, { comment: target.comment, pad: target.pad === true, components: [] });
      byFile.get(path).components.push({ component, text: target.write(component) });
    }
  }
  const files = {};
  const findings = [];
  for (const [path, { comment, pad, components: wanted }] of byFile) {
    let text;
    try {
      text = readFileSync(join(root, path), "utf8");
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
      findings.push(`${path}: the file is missing; it holds the generated blocks of ${wanted.map(({ component }) => component.name).join(", ")}`);
      continue;
    }
    const lines = text.split("\n");
    const blocks = blocksOf(text, path);
    // Replaces the blocks from the last to the first, so the line indexes of the earlier blocks stay.
    const replaced = [...lines];
    const order = [...wanted].map((entry) => ({ ...entry, block: blocks.get(entry.component.name) }));
    for (const { component, block } of order) {
      if (block === undefined) findings.push(`${path}: the generated block ${component.name} is missing; mark its place with ${BEGIN} and ${END} lines`);
    }
    for (const name of blocks.keys()) {
      if (!wanted.some(({ component }) => component.name === name)) findings.push(`${path}: the generated block ${name} names no component of ${SPEC}`);
    }
    for (const { component, text: body, block } of order.filter((entry) => entry.block !== undefined).sort((a, b) => b.block.start - a.block.start)) {
      // A block of Go or Rust keeps a blank line inside each marker, so the formatter keeps it and no marker joins a documentation comment.
      const inner = pad ? ["", ...body.split("\n"), ""] : body.split("\n");
      const written = [beginLine(comment, component.name), ...inner, endLine(comment, component.name)];
      const tracked = replaced.slice(block.start, block.end + 1);
      if (tracked.join("\n") !== written.join("\n")) {
        findings.push(`${path}: the generated block ${component.name} differs from ${SPEC}; node scripts/generate-components.mjs writes it`);
      }
      replaced.splice(block.start, block.end - block.start + 1, ...written);
    }
    files[path] = replaced.join("\n");
  }
  return { files, findings };
}

/** One finding per generated block under root that differs from the spec, is missing, or names no component. */
export function componentFindings(root = ROOT) {
  return componentOutputs(repositorySpec(root), root).findings;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const { files, findings } = componentOutputs(repositorySpec());
  const unplaced = findings.filter((finding) => !finding.includes("differs from"));
  if (unplaced.length > 0) {
    for (const finding of unplaced) console.error(`generate-components: ${finding}`);
    process.exit(1);
  }
  for (const [path, text] of Object.entries(files)) writeFileSync(join(ROOT, path), text);
  console.log(`Wrote the generated blocks of ${Object.keys(files).join(", ")}.`);
}
