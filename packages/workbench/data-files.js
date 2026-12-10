// The data files of a view (docs/spec/native-surfaces.md#data-files). The page passes the view calls runtime.dataFile.append,
// runtime.dataFile.read and runtime.dataFile.remove to the host commands dataFileAppend, dataFileRead and dataFileRemove with the surface of
// the view, from which the host takes the plugin.

/** The data files of the view surface, where send(name, payload) sends a host command of the surface and resolves with its answer. */
export function createDataFiles(surface, send) {
  return {
    append: (name, text) => send("dataFileAppend", { surface, name, text }),
    read: (name, from, to) => send("dataFileRead", { surface, name, from, to }),
    remove: (name) => send("dataFileRemove", { surface, name }),
  };
}
