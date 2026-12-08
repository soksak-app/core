// The display and the session of an end-to-end run on Windows (docs/operations/examples.md#end-to-end-run). Windows gives the user of
// a logon one interactive desktop, and a process of that user opens its windows there; no program of the system starts a second
// desktop with its own input for a run, as Xvfb does on Linux. The applications of the run therefore open their windows on the desktop
// of the person, as on macOS, and the session starts no process and gives no variable.

/** Opens the session of the run in `folder`: the desktop of the logon, which the run neither starts nor ends. */
export async function openDisplaySession(folder) {
  if (typeof folder !== 'string' || folder === '') throw new Error('the display session needs the folder of the run');
  return { env: {}, end: async () => {} };
}

/** Removes what the session of an ended run left outside its folder: a session of Windows leaves nothing. */
export async function removeEndedDisplaySession() {
  return [];
}
