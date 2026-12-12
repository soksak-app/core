import { SECRET_MARK } from "@soksak/plugin-api";

// The members of host calls that carry a secret value (docs/spec/logging.md, docs/spec/settings.md#secret-settings): each path names a
// member from the payload or the answer of a call; the member at the end of a path is replaced, and the others are the objects that hold it.
const SECRET_PAYLOAD_PATHS = { secretSet: [["value"]], accountKeySet: [["value"]], sidecarSend: [["body", "env"]], viewSidecarSend: [["body", "env"]] };
const SECRET_ANSWER_PATHS = { secretGet: [["value"]], accountKeyGet: [["value"]] };

/** The value with the member at path replaced by SECRET_MARK, when each object of the path has the member. */
const markAt = (value, path) => {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return value;
  const [key, ...rest] = path;
  if (!Object.hasOwn(value, key)) return value;
  return { ...value, [key]: rest.length === 0 ? SECRET_MARK : markAt(value[key], rest) };
};

/** The value with each path of paths marked (see markAt). */
const withSecretMarks = (value, paths = []) => paths.reduce(markAt, value);

/**
 * The call recorder. It sends each call and its reply to the application log, one line each.
 *
 * The application can handle the calls of the page on several threads at the same time. If a line were sent
 * as soon as it is received, an earlier line could arrive later, so the next line is sent after the transmission of the previous line ends.
 *
 * send(line) sends one line to the application and returns its completion as a promise.
 */
// default: a rejection value may not be an Error, so the value itself is written.
export function createTranscript(send, reportError = (error) => console.error("transcript send failed:", error?.message ?? error)) {
  let recording = false;
  let sent = Promise.resolve();

  /** Writes a call without a reply in one form. Each framework has a different form of an empty reply. */
  const say = (value) => {
    const empty = value == null ||
      (typeof value === "object" && !Array.isArray(value) && Object.keys(value).length === 0);
    return empty ? "null" : JSON.stringify(value);
  };

  return {
    /** Turns the recording on or off. */
    set(on) {
      recording = on === true;
    },

    /**
     * When the reply answered of the call name appears, it sends a line. Lines are sent in the order the replies appeared.
     * A failed call is reported by the caller, so it is not written.
     */
    record(name, payload, answered) {
      if (!recording) return;
      const shownPayload = withSecretMarks(payload, SECRET_PAYLOAD_PATHS[name]);
      Promise.resolve(answered).then((answer) => {
        const line = `host ${name} ${say(shownPayload)} -> ${say(withSecretMarks(answer, SECRET_ANSWER_PATHS[name]))}`;
        sent = sent.then(() => send(line)).then(undefined, reportError);
      // default: a rejection value may not be an Error, so the value itself is written.
      }, (error) => reportError(new Error(`host ${name} failed before transcript: ${error?.message ?? error}`)));
    },
    /**
     * Resolves when the lines whose replies had appeared before the call are delivered; a reply that appears after the call is not waited for.
     */
    idle: () => sent,
  };
}

/**
 * The send function of the recorder in a document with a host: each line goes to the host call `log` with the action `transcript`
 * and the start of the workbench `start`. The host stores the line as a record cut to its bound and sends the whole line to the connections
 * that enabled the transcript (docs/spec/logging.md#bounds); a line sent as an ordinary record would be cut by the page and split
 * at the first `: ` of its payload.
 *
 * call(name, request) is the host call of the document.
 */
export function transcriptSender(call, start) {
  return (line) => call("log", { action: "transcript", start, line });
}
