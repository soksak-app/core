// The actor of a settings change and its keys in the event log (docs/spec/logging.md#policy). This file starts the page with no other
// test, so the policy of the event log is written by the start of the page, in the order that projects.md#shared-appearance states.
import test, { after } from 'node:test';
import assert from 'node:assert/strict';
import { JSDOM } from 'jsdom';
import { host, selectPageWire } from '@soksak/runtime';
import { HostWorkspaceStore } from '../host-store.js';

const dom = new JSDOM('<body></body>', { url: 'http://localhost/' });
globalThis.document = dom.window.document;
after(() => dom.window.close());

const isSettingsWrite = ({ name, payload }) => name === 'workspace' && payload.kind === 'settings';
const settingsWrites = (wire) => wire.calls.filter(isSettingsWrite);


test('a change of the settings names its actor and its keys, and its identifiers go with the write', async () => {
  const wire = selectPageWire('settings-actor');
  const { installOperationSink } = await import('../operations.js');
  const { emitEvent, flushEvents, recordWorkbenchStart } = await import('../page-log.js');
  const { logGate } = await import('../log-gate.js');
  const { connectSettings, set: change, reset } = await import('../settings.js?test=actor');
  const { orderedCallsAnswered } = await import('../host.js');
  // The sink of the log of the page: it stores the first event of an operation with its identifiers, as page-log.js installs it.
  installOperationSink((event, fields, cids) => emitEvent('info', event, fields, cids));
  try {
    await connectSettings(new HostWorkspaceStore(host));
    await orderedCallsAnswered();
    // The first batch of the page anchors its clock with the clocks of the host, so the batch of the change that follows carries no clock call. The record
    // of the start of the page is that first batch.
    recordWorkbenchStart({ href: 'http://localhost/' }, 1);
    await flushEvents();
    // The policy of the gate stores the event of the operation: its class is call, at the level info.
    logGate.set({ ...logGate.classes(), call: 'info' });
    await change({ gap: 9, radius: 3 }, 'common', 'core.settings.set');
    await orderedCallsAnswered();
    await flushEvents();
    const operations = () => wire.calls
      .filter(({ name, payload }) => name === 'log' && payload.action === 'batch')
      .flatMap(({ payload }) => payload.events)
      .filter(({ event }) => event === 'workbench.settings.change');
    assert.deepEqual(operations().map(({ level, event, fields }) => [level, event, fields]), [
      ['info', 'workbench.settings.change', { scope: 'common', actor: 'core.settings.set', keys: 'gap,radius' }],
    ]);
    const writes = settingsWrites(wire);
    assert.deepEqual(writes.map(({ payload, cids }) => [payload.id, payload.patch, cids]), [[null, { gap: 9, radius: 3 }, operations()[0].cids]]);
    assert.throws(() => change({ gap: 10 }, 'common'), /set requires the actor that changes the settings/);
    assert.throws(() => change({ gap: 10 }, 'common', ''), /set requires the actor that changes the settings/);
    assert.equal(operations().length, 1, 'a refused change started an operation');
    assert.throws(() => reset(['gap']), /set requires the actor/);
    wire.finish();
  } finally {
    installOperationSink(null);
  }
});
