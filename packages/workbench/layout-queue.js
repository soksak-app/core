import { errorText } from "./error-text.js";

// Runs layouts one at a time up to their presentation request, and after that lets only the newest layout wait. A layout whose drawing
// is in the document and whose presentation is requested lets the next layout prepare while that presentation waits for the rendering
// update that shows the drawing; the next layout draws only after that presentation ends (drawPrepared).
// One presentation takes at least one screen frame, so pointer input can arrive faster than presentations.
// If every waiting layout ran in turn, the screen would lag behind the pointer by the number of queued layouts.
// The newest layout holds all earlier input, so it replaces the waiting earlier layout, and the
// preparation and drawing of that layout are not run. The replacing layout is reported as superseded.
//
// A failed layout is received and reported by failed, and the reply of run is fulfilled with { status: "failed" }. The requester that received the failure is the queue,
// so the side that scheduled or awaited the layout does not receive the same failure again as a rejection (docs/spec/hosts.md#application-log).
export function createLayoutQueue({ failed, superseded }) {
  let active = null;
  let pending = null;
  let latest = Promise.resolve();
  // The end of the newest requested presentation, fulfilled on failure too: failed reports that failure.
  let presentation = Promise.resolve();

  function start(item) {
    active = item;
    const next = () => {
      if (active !== item) return;
      active = null;
      if (pending) {
        const waiting = pending;
        pending = null;
        start(waiting);
      }
    };
    // work receives the end of the presentation before it (after) and presenting, which it calls with the promise of its own presentation
    // and the promise of its presentation request; the next layout starts when that request is sent.
    const turn = {
      after: presentation,
      presenting(presented, requested) {
        presentation = Promise.resolve(presented).then(() => undefined, () => undefined);
        Promise.resolve(requested).then(next, next);
        return presented;
      },
    };
    Promise.resolve()
      .then(() => item.work(turn))
      .then(item.resolve, (error) => {
        failed(error);
        item.resolve({ status: "failed" });
      })
      .finally(next);
  }

  return {
    run(work) {
      const result = new Promise((resolve) => {
        const item = { work, resolve };
        if (pending) {
          superseded(pending.work);
          pending.resolve({ status: "superseded" });
        }
        pending = item;
        if (!active) {
          const next = pending;
          pending = null;
          start(next);
        }
      });
      latest = result;
      return latest;
    },
    /**
     * Waits until the newest layout ends, and returns true if that layout ran to the end and false if it failed. If a newer layout is scheduled
     * during the wait, it waits for that layout again. A superseded layout ends without drawing, so stopping at its end would leave in the document the slot
     * that layout was going to clear. The failure was already reported by failed (docs/spec/hosts.md#application-log).
     */
    async wait() {
      for (;;) {
        const awaited = latest;
        const outcome = await awaited;
        // default: the reply of a layout that ran to the end is the return value of that work, and drawPrepared returns no value.
        if (awaited === latest) return outcome?.status !== "failed";
      }
    },
  };
}

/**
 * Draws one layout. After the native preparation reply (prepare) confirms the start and the application of the transaction, it draws the DOM (draw). If the preparation were confirmed
 * by the start of the request alone, the new DOM would be shown first under the earlier native region. The drawing runs in the next task after the preparation
 * (frame(work), nextTask). The microtask checkpoint where the preparation reply was fulfilled can belong to a ResizeObserver callback, and
 * a task runs outside the observation round (F43). After drawing, it waits for the host presentation (presented); the next layout draws
 * only after that presentation (after), so it cannot replace the DOM first. If current() differs from epoch while preparing or while waiting to draw, it does not draw and hands the open transaction to the
 * next layout (cancel({ handover: true })). The plane draws its current model, so a layout whose prepared seats no longer name the tab and the
 * dimming that each card shows (held() is false) does not draw either: it would draw other surfaces than the ones it placed, and the change
 * that moved the seats has queued the next layout, which takes over the transaction. A preparation that fails or whose draw fails is
 * cancelled (cancel({ handover: false })), which also ends a transaction that an earlier layout handed over.
 *
 * after and presenting are the turn of the layout queue: the drawing waits for after, the end of the presentation before it, because the
 * presentation before it waits for the rendering update that shows its own drawing; presenting receives the presentation of this layout
 * and its request (requested), so the next layout prepares once the request is sent, while the presentation waits; a preparation that
 * started before the request would delay it by the measurement of the document (docs/spec/native-surfaces.md#placement-sequence).
 */
// default: a layout that seats no surface (the first row of a window without a plane, the empty plane of a switch) always holds its seats.
// default: a layout outside the queue has no presentation before it and nothing to start after its request.
// default: a layout without a presentation request (requested) lets the next layout start when its presentation is called.
export async function drawPrepared({
  epoch, current, held = () => true, prepare, draw, frame, presented, requested = () => undefined, cancel, after = Promise.resolve(),
  presenting = (p) => p,
}) {
  if (epoch !== current()) return;
  const live = () => epoch === current() && held();
  let drawn = false;
  try {
    await prepare();
    await after;
    if (live()) {
      await frame(() => {
        if (!live()) return;
        draw();
        drawn = true;
      });
    }
  } catch (error) {
    // A preparation holds the layout transaction of its window, and other windows wait for that transaction.
    try {
      await cancel({ handover: false });
    } catch (failure) {
      throw new Error(`${errorText(error)}; cancelling layout: ${errorText(failure)}`, { cause: error });
    }
    throw error;
  }
  if (!drawn) {
    // Only a layout epoch change or a seat change skips the draw, and the change has queued the next layout, so that layout takes over the transaction.
    await cancel({ handover: true });
    return;
  }
  const presentation = presented();
  await presenting(presentation, requested());
}

/**
 * Runs work in the next task and ends. If work throws, it fails with that error. A preparation reply can be fulfilled at any microtask
 * checkpoint, and drawing at the checkpoint of a ResizeObserver callback changes the size of an element that the observation round already delivered, so WebKit raises a
 * loop error (F43). A task does not run between a rendering update and its observation round. Unlike an animation frame, it does not wait for a screen update,
 * so the rendering update that the host causes while it waits for the presentation carries this drawing (F92).
 */
export function nextTask(work) {
  return new Promise((resolve, reject) => {
    const channel = new MessageChannel();
    channel.port1.onmessage = () => {
      channel.port1.close();
      try {
        work();
        resolve();
      } catch (error) {
        reject(error);
      }
    };
    channel.port2.postMessage(null);
  });
}
