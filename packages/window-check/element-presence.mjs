// Reads whether each declared element of a window is drawn, so that the hosts of one state can be compared element by element. Each
// workbench draws the elements that the spec declares for a state, such as the activity icons before the tabs that have an activity
// (docs/spec/activity.md#drawing), so an element that one host draws in a state is drawn by every host in that state.

/** The most elements of one name that one read takes; a name with more is a fault of the reading, not of the hosts. */
const MOST = 200;

/**
 * The answers of a read that holds no element: a host has no element for a name that it does not draw, a page keeps none at a higher
 * index, and a surface that did not register the name holds none (docs/spec/exposure.md#errors).
 */
const UNSHOWN = /has no element|is not registered|has not registered/;

/**
 * Whether one read of name, without surface or with it, finds an element with an area. A page keeps a hidden element in its document
 * with an empty rectangle, and a native workbench holds no element for it, so both are not drawn.
 */
async function drawnIn(s, name, surface) {
  for (let index = 0; index < MOST; index += 1) {
    let rect;
    try {
      rect = await s.rect(name, index, surface);
    } catch (error) {
      if (UNSHOWN.test(error.message)) return false;
      throw error;
    }
    if (rect.width > 0 || rect.height > 0) return true;
  }
  throw new Error(`${name} has more than ${MOST} elements`);
}

/**
 * The surfaces that may hold the elements of each plugin: the mounted section surfaces of core.sidebars, whose section id is
 * `<plugin>.<local>`, and the tabs of core.grid that the person sees now (`visible`), because a tab behind another draws nothing. A section answers only a read that names it (docs/spec/exposure.md#choosing-a-surface),
 * so an element of a section is read on its surface.
 */
function pluginSurfaces(sidebars, grid) {
  const surfaces = new Map();
  const add = (plugin, surface) => {
    if (!surfaces.has(plugin)) surfaces.set(plugin, new Set());
    surfaces.get(plugin).add(surface);
  };
  for (const sidebar of sidebars ?? []) {
    for (const section of sidebar.sections ?? []) if (section.mounted) add(section.id.split(".")[0], section.surfaceId);
  }
  for (const card of grid?.cards ?? []) for (const tab of card.tabs ?? []) if (tab.visible) add(tab.plugin, tab.tab);
  return surfaces;
}

/**
 * The presence of each element that the window s declares (exposure.list), `{name: "drawn" | "absent"}`. A name is drawn when one of
 * its elements has an area in the read without surface or, for an element of a plugin, in the read on one of the surfaces of that
 * plugin; a rectangle of 0x0 and a missing element are both absent, as a hidden element is absent on every host.
 */
export async function presenceOf(s) {
  const names = [...new Set((await s.request("exposure.list")).element.map((entry) => entry.name))].sort();
  const surfaces = pluginSurfaces(await s.get("core.sidebars"), await s.get("core.grid"));
  const presence = {};
  for (const name of names) {
    let drawn = await drawnIn(s, name);
    for (const surface of surfaces.get(name.split(".")[0]) ?? []) {
      if (drawn) break;
      drawn = await drawnIn(s, name, surface);
    }
    presence[name] = drawn ? "drawn" : "absent";
  }
  return presence;
}

/**
 * The names whose presence is not the same on every application of byApp, which maps each application to its presenceOf. A name that
 * an application does not declare is absent there. Each line names the applications of each state in the order of byApp.
 */
export function presenceDifferences(byApp) {
  const apps = Object.keys(byApp);
  const names = [...new Set(apps.flatMap((app) => Object.keys(byApp[app])))].sort();
  const differences = [];
  for (const name of names) {
    const states = apps.map((app) => byApp[app][name] ?? "absent");
    if (states.every((state) => state === states[0])) continue;
    const of = (state) => apps.filter((app, index) => states[index] === state).join(", ");
    differences.push(`${name}: drawn on ${of("drawn")}; absent on ${of("absent")}`);
  }
  return differences;
}

/**
 * How far, in CSS pixels, the width or the height of one element may differ between two hosts that draw the same text in the same
 * declared typography. Each engine places glyphs on its own subpixel grid: WebKit lays out in 1/64 px units and rounds a text run
 * to them, CoreText and the gpuikit text system round glyph origins to device pixels, half a CSS pixel on a 2x display, so the box
 * of one run may differ by up to one device pixel at each of its two edges, 1 CSS px in all. A difference above that is not
 * rounding but another font, size, weight or padding, as the gpuikit status bar items that measured 36 against 32.6 (F2166).
 */
export const SIZE_TOLERANCE = 1;

/** The group key of an owner of a snapshot: a surface by its plugin and kind, whose identifier differs per host, else the owner. */
function ownerOf(group) {
  return group.owner === "surface" ? `${group.plugin}/${group.kind}` : group.owner;
}

/**
 * The drawn size of each element of an exposure.snapshot reply whose text is not empty, `{key: {name, text, nth, width, height}}`.
 * The text of an item is the text that the host reports for it (docs/spec/exposure.md, exposure.snapshot), so two hosts that report
 * the same text show the same content; an element without text, such as an icon, shows nothing that the text compares, and is left
 * out. The key holds the owner, the name, the text and the rank of that text among the items of the name with the same text, so
 * the second "a" of a name is compared with the second "a" of the other host.
 */
export function sizesOf(snapshot) {
  const sizes = {};
  for (const group of snapshot.groups ?? []) {
    for (const entry of group.element ?? []) {
      const seen = new Map();
      for (const item of entry.items ?? []) {
        if (typeof item.text !== "string" || item.text === "") continue;
        const nth = (seen.get(item.text) ?? 0) + 1;
        seen.set(item.text, nth);
        sizes[JSON.stringify([ownerOf(group), entry.name, item.text, nth])] = {
          name: entry.name, text: item.text, nth, width: item.rect.width, height: item.rect.height,
        };
      }
    }
  }
  return sizes;
}

/**
 * The elements of byApp, which maps each application to its sizesOf, that every application draws with the same text and whose
 * width or height differs between two applications by more than SIZE_TOLERANCE. An element that one application does not draw or
 * shows with another text, such as a path that holds the instance name, is not compared: presenceDifferences reports what is not
 * drawn. Each line gives the width and the height on every application in the order of byApp.
 */
export function sizeDifferences(byApp) {
  const apps = Object.keys(byApp);
  if (apps.length < 2) return [];
  const keys = Object.keys(byApp[apps[0]]).filter((key) => apps.every((app) => key in byApp[app])).sort();
  const differences = [];
  for (const key of keys) {
    const sizes = apps.map((app) => byApp[app][key]);
    const spread = (member) => Math.max(...sizes.map((size) => size[member])) - Math.min(...sizes.map((size) => size[member]));
    if (spread("width") <= SIZE_TOLERANCE && spread("height") <= SIZE_TOLERANCE) continue;
    const { name, text, nth } = sizes[0];
    const values = (member) => apps.map((app, index) => `${app} ${+sizes[index][member].toFixed(2)}`).join(", ");
    differences.push(`${name} ${JSON.stringify(text)}${nth > 1 ? ` #${nth}` : ""}: width ${values("width")}; height ${values("height")}`);
  }
  return differences;
}
