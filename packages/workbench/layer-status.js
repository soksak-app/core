// The layers of the status bar (docs/spec/plugins.md#layers, Status bar): a layer that is shown or whose activity is attention, running or
// failed keeps a button of its own, and the other layers, the idle layers, fold into the 대기 button of their room, the home of a layer,
// the layers without a home forming one more room. mygo and gpuikit fold the layers alike (docs/spec/cases/layer-status.json).

/** The activities that keep the button of a hidden layer: a layer that needs the person, runs or failed. */
const BUSY = new Set(["attention", "running", "failed"]);

/** Whether the layer layer, an entry of core.layers, is idle: hidden and with the activity idle or none. */
export const idleLayer = (layer) => !layer.shown && !BUSY.has(layer.activity);

/**
 * Folds layers, the entries of core.layers in their order, into {layers, rooms}: layers are the layers that keep a button of their own,
 * and rooms the rooms of the idle layers, each {room, layers}, the home of its layers or null, in the order in which the first idle layer
 * of each room stands in layers.
 */
export function foldLayers(layers) {
  const rooms = new Map();
  const own = [];
  for (const layer of layers) {
    if (!idleLayer(layer)) {
      own.push(layer);
      continue;
    }
    const room = layer.home ?? null;
    if (!rooms.has(room)) rooms.set(room, []);
    rooms.get(room).push(layer);
  }
  return { layers: own, rooms: [...rooms].map(([room, idle]) => ({ room, layers: idle })) };
}

/**
 * The values layers and rooms of the work status bar from layers, the entries of core.layers with the icon of the plugin of each: the
 * layers with a button of their own, and each room as {room, count}.
 */
export function statusLayers(layers) {
  const folded = foldLayers(layers);
  return { layers: folded.layers, rooms: folded.rooms.map(({ room, layers: idle }) => ({ room, count: idle.length })) };
}
