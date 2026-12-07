// The session of a probe check: a real Session on a client that is connected to the player of the endpoint case
// window-check-open-idle, which a session that sends no request needs. The session reads the event log and the recordings of
// `configDir` (the folder of the player when it is not given), from `eventStart` (the positions of the log in that folder at this
// moment when it is not given).
import { connectThroughSok } from "@soksak/client";
import { builtSok } from "@soksak/client/testing/sok-build";
import { sessionEventStart } from "../../event-log.mjs";
import { Session } from "../../app.mjs";
import { playApplication } from "../endpoint-player.mjs";

// The sok of the session is built before the check starts, so its build does not count toward the time limit of the check.
const sok = builtSok();

export async function probeSession(t, { configDir, eventStart } = {}) {
  const player = await playApplication(t, "window-check-open-idle", "probe");
  const client = await connectThroughSok({ configDir: player.configDir, sok });
  const folder = configDir ?? player.configDir;
  const session = new Session({ name: "probe", configDir: folder }, client);
  session.eventStart = eventStart ?? sessionEventStart(folder);
  return { session, close: () => client.close() };
}
