// The data files of a view (docs/spec/native-surfaces.md#data-files). The page passes the view calls runtime.dataFile.append and
// runtime.dataFile.read and runtime.dataFile.remove to the host commands dataFileAppend, dataFileRead and dataFileRemove with the surface of the view, from which the host takes the
// plugin. F2043 Red: the module names its form; the host commands are not sent yet.

/** The data files of the view surface, where send(name, payload) sends a host command of the surface and resolves with its answer. */
export function createDataFiles(surface, send) {
  void surface;
  void send;
  return {
    append: () => Promise.reject(new Error("data files are not implemented")),
    read: () => Promise.reject(new Error("data files are not implemented")),
    remove: () => Promise.reject(new Error("data files are not implemented")),
  };
}
