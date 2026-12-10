// The data files of a view (docs/spec/native-surfaces.md#data-files). The page passes the view calls runtime.dataFile.append,
// runtime.dataFile.read and runtime.dataFile.remove to the host commands dataFileAppend, dataFileRead and dataFileRemove with the surface of
// the view, from which the host takes the plugin, and with tab true for a tab file of that surface.

/**
 * The data files of the view surface, where send(name, payload) sends a host command of the surface and resolves with its answer, tabFiles
 * tells whether the surface keeps a tab state, so that its view keeps tab files, and ready() resolves when the folder of its tab files is in
 * place, after a move of the folder of a placed modal to it (tab-files.js).
 */
export function createDataFiles(surface, send, tabFiles = false, ready = () => Promise.resolve()) {
  // A call of a file of the plugin carries no tab and waits for nothing, so the host command holds tab only for a tab file.
  const call = (name, payload, tab) => (tab ? ready().then(() => send(name, { ...payload, tab: true })) : send(name, payload));
  return {
    tabFiles,
    append: (name, text, tab) => call("dataFileAppend", { surface, name, text }, tab),
    read: (name, from, to, tab) => call("dataFileRead", { surface, name, from, to }, tab),
    remove: (name, tab) => call("dataFileRemove", { surface, name }, tab),
  };
}
