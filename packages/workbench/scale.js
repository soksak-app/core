// The scale: the steps that every component takes its space, radius, text, line, height, mix and alpha from
// (docs/spec/host-parity.md#the-scale). scale of workbench.json holds the rules as data; scaleOf derives the steps from the text size and
// the radius that the person set, so the same settings give the same steps, and a setting change gives new steps without a new build.

import declaration from "./workbench.json" with { type: "json" };

/** The rules of the scale, declared in workbench.json. */
export const SCALE = declaration.scale;

/** value rounded to step, after an error of the floating point below 1e-9 is dropped. */
const roundTo = (value, step, round) => round(Number((value / step).toFixed(9))) * step;

/**
 * The steps of the scale at the text size and the radius in pixels, as one object of step names and numbers:
 * u-k (k units), r-k (the radius less k units, not below zero), size-<text> (size times the ratio to the n, rounded to the half pixel),
 * line-<text> (the size times the line ratio, rounded up to the unit), line-loose-<text> (the size times the loose ratio, rounded to the whole
 * pixel, a half up, as every length of the layout is), mix-k (percent), alpha-k (a fraction; a percentage on the page), weight-<name> (regular, medium and strong) and
 * ratio-<name>, a named ratio that is no length (the offset of a sidebar edge), w-<role> and bp-<role>, a width and a container
 * breakpoint named by their role. A role length that is no multiple of the role step is refused by name.
 */
export function scaleOf({ size, radius }, scale = SCALE) {
  const { unit, space, inset, text, line, loose, mix, alpha, weight, ratio } = scale;
  const steps = {};
  for (const k of space) steps[`u-${k}`] = k * unit;
  for (const k of inset) steps[`r-${k}`] = Math.max(0, radius - k * unit);
  for (const [name, n] of Object.entries(text.steps)) steps[`size-${name}`] = roundTo(size * text.ratio ** n, text.round, Math.round);
  for (const name of Object.keys(text.steps)) steps[`line-${name}`] = roundTo(steps[`size-${name}`] * line, unit, Math.ceil);
  for (const name of Object.keys(text.steps)) steps[`line-loose-${name}`] = roundTo(steps[`size-${name}`] * loose, 1, Math.round);
  mix.forEach((value, at) => { steps[`mix-${at + 1}`] = value; });
  alpha.forEach((value, at) => { steps[`alpha-${at + 1}`] = value; });
  for (const [name, value] of Object.entries(weight)) steps[`weight-${name}`] = value;
  for (const [name, value] of Object.entries(ratio)) steps[`ratio-${name}`] = value;
  for (const [name, value] of roleLengths(scale)) steps[name] = value;
  return steps;
}

/**
 * The widths and the breakpoints of the scale as pairs of w-<role> or bp-<role> and a length in pixels. A width or a breakpoint is a
 * length of a role, not a space, and each is a multiple of roleStep units, so it lines up with the space steps; another is refused. A
 * design width of designWidth is a w-<role> outside the role step.
 */
function roleLengths({ unit, roleStep, width = {}, designWidth = {}, breakpoint = {} }) {
  const step = roleStep * unit;
  const out = [];
  for (const [kind, prefix, lengths] of [["width", "w", width], ["breakpoint", "bp", breakpoint]]) {
    for (const [name, value] of Object.entries(lengths)) {
      if (!(value > 0) || value % step !== 0) throw new Error(`workbench.json: scale ${kind} ${name} ${value} is no multiple of ${step}`);
      out.push([`${prefix}-${name}`, value]);
    }
  }
  // A design width is a width that the design draws exactly where a width of the role step would change the drawn control, as the step
  // of a Stepper (26); it is a w-<role> too, of a name that no width of the role step takes.
  for (const [name, value] of Object.entries(designWidth)) {
    if (Object.hasOwn(width, name)) throw new Error(`workbench.json: scale design width ${name} is a width of the role step too`);
    if (!(value > 0)) throw new Error(`workbench.json: scale design width ${name} ${value} is no length`);
    out.push([`w-${name}`, value]);
  }
  return out;
}

/**
 * The CSS value of each step of the scale, as scaleOf names them, for the page to set as custom properties of the root: a length of the
 * unit, a radius and a text size computed by the browser from the theme tokens --r and --size, and a line rounded up to the unit, so a
 * change of a token gives the new steps without a script. The page and the view kit read them by var().
 */
export function scaleProperties(scale = SCALE) {
  const { unit, space, inset, text, line, loose, mix, alpha, weight, ratio } = scale;
  const out = {};
  for (const k of space) out[`u-${k}`] = `${k * unit}px`;
  for (const k of inset) out[`r-${k}`] = `max(0px, calc(var(--r) - ${k * unit}px))`;
  for (const [name, n] of Object.entries(text.steps)) out[`size-${name}`] = `round(nearest, calc(var(--size) * ${text.ratio ** n}), ${text.round}px)`;
  for (const name of Object.keys(text.steps)) out[`line-${name}`] = `round(up, calc(var(--size-${name}) * ${line}), ${unit}px)`;
  for (const name of Object.keys(text.steps)) out[`line-loose-${name}`] = `round(nearest, calc(var(--size-${name}) * ${loose}), 1px)`;
  mix.forEach((value, at) => { out[`mix-${at + 1}`] = `${value}%`; });
  // A percentage, so a color-mix reads the step as is; toFixed drops the error of the floating point (0.15 gives 15%).
  alpha.forEach((value, at) => { out[`alpha-${at + 1}`] = `${Number((value * 100).toFixed(9))}%`; });
  for (const [name, value] of Object.entries(weight)) out[`weight-${name}`] = `${value}`;
  for (const [name, value] of Object.entries(ratio)) out[`ratio-${name}`] = `${value}`;
  for (const [name, value] of roleLengths(scale)) out[name] = `${value}px`;
  return out;
}

/**
 * The height of a part: the line of the text step and the space step above and below it, where u-0 is no space. An unknown step is
 * refused by name.
 */
export function heightOf(steps, text, space) {
  const line = steps[`line-${text}`];
  if (line === undefined) throw new Error(`the scale has no text step ${text}`);
  if (space === "u-0") return line;
  if (!/^u-\d+$/.test(space) || steps[space] === undefined) throw new Error(`the scale has no space step ${space}`);
  return line + 2 * steps[space];
}

/**
 * The box of an icon: the size of its text step, the icon size, and the space step around it, where u-0 is no space. An icon box takes
 * no line, because an icon has none, and it lands on the whole pixel, a half up. An unknown step is refused by name.
 */
export function iconBoxOf(steps, text, space) {
  const icon = steps[`size-${text}`];
  if (icon === undefined) throw new Error(`the scale has no text step ${text}`);
  if (space === "u-0") return Math.round(icon);
  if (!/^u-\d+$/.test(space) || steps[space] === undefined) throw new Error(`the scale has no space step ${space}`);
  return Math.round(icon + 2 * steps[space]);
}

/** The kinds of steps whose values nearestStep compares: space, radius, text, line, mix, alpha and weight. */
const KINDS = new Set(["u", "r", "size", "line", "mix", "alpha", "weight"]);

/**
 * The name of the step of kind nearest to value: a value goes to the nearer step, and a value halfway between two steps goes to the
 * larger one (docs/spec/host-parity.md#the-scale). An unknown kind is refused by name.
 */
export function nearestStep(steps, kind, value) {
  if (!KINDS.has(kind)) throw new Error(`the scale has no kind of step ${kind}`);
  let best = null;
  for (const [name, step] of Object.entries(steps)) {
    if (!name.startsWith(`${kind}-`)) continue;
    const distance = Number(Math.abs(step - value).toFixed(9));
    if (best === null || distance < best.distance || (distance === best.distance && step > best.step)) best = { name, step, distance };
  }
  return best.name;
}
