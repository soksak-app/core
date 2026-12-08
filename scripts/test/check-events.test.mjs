import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';

import { auditLogDirectories, catalogCopyFindings, catalogOf, installedSidecarCatalogs } from '../check-events.mjs';

const fieldSchema = (properties = {}, required = Object.keys(properties)) => ({
  $schema: 'https://json-schema.org/draft/2020-12/schema',
  type: 'object',
  properties,
  required,
});
const catalog = {
  schema: 3,
  layers: ['host', 'page'],
  events: {
    'log.open': { layer: 'host', class: 'lifecycle', level: 'info', fields: fieldSchema({'schema': { type: 'number' }, 'pid': { type: 'number' }, 'role': { type: 'string' }, 'boot': { type: 'string' }}, ['schema', 'pid', 'role', 'boot']) },
    'host.window.event': { layer: 'host', class: 'lifecycle', level: 'info', fields: fieldSchema({'window': { type: 'string' }, 'kind': { type: 'string' }}, ['window', 'kind']) },
    'workbench.record.<level>': { layer: 'workbench', class: 'lifecycle', level: ['error', 'info'], fields: fieldSchema({'where': { type: 'string' }, 'text': { type: 'string' }}, ['where', 'text']) },
  },
};

test('the logs of a configuration folder are audited against the catalog and the findings name the file and the line', (t) => {
  const root = mkdtempSync(join(tmpdir(), 'events-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, 'logs'));
  const line = (seq, event, fields, layer = 'host') => JSON.stringify({ ts_us: 1000 + seq, mono_ns: 5_000_000 + seq, seq, level: 'info', class: 'lifecycle', layer, event, fields });
  writeFileSync(join(root, 'logs', 'host-1-2.jsonl'), [
    line(1, 'log.open', { schema: 3, pid: 2, role: 'host', boot: '1-2' }),
    line(2, 'host.window.event', { window: 'main', kind: 'focus' }),
    line(3, 'host.window.event', { window: 'main' }),
    line(4, 'host.surprise', {}),
  ].join('\n') + '\n');
  assert.deepEqual(auditLogDirectories({ ...catalog, layers: [...catalog.layers, 'sidecar'] }, [root]), [
    `${join(root, 'logs', 'host-1-2.jsonl')}:3: fields do not match the schema of host.window.event: data must have required property 'kind'`,
    `${join(root, 'logs', 'host-1-2.jsonl')}:4: event host.surprise is not declared`,
  ]);
  assert.throws(() => auditLogDirectories(catalog, [join(root, 'missing')]), new RegExp(`${RegExp.escape(join('missing', 'logs'))}: ENOENT`));
  mkdirSync(join(root, 'empty', 'logs'), { recursive: true });
  assert.throws(() => auditLogDirectories(catalog, [join(root, 'empty')]), new RegExp(`${RegExp.escape(join('empty', 'logs'))}: no host event file`));
});
test('the audit of a configuration folder reads the files of every layer, generation and the debug file, and reports an error event', (t) => {
  const root = mkdtempSync(join(tmpdir(), 'events-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, 'logs'));
  const line = (seq, event, fields, extra = {}) => JSON.stringify({ ts_us: 1000 + seq, mono_ns: 5_000_000 + seq, seq, level: 'info', class: 'lifecycle', layer: 'host', event, fields, ...extra });
  const open = (seq, role) => line(seq, 'log.open', { schema: 3, pid: 2, role, boot: '1-2' });
  const write = (name, lines) => writeFileSync(join(root, 'logs', name), `${lines.join('\n')}\n`);
  // The generations are numbered in the order of the rotations without an upper bound: the debug file has the generation 10.
  write('host-1-2.jsonl.1', [open(1, 'host'), line(2, 'host.window.event', { window: 'main', kind: 'focus' })]);
  write('host-1-2.jsonl', [open(3, 'host'), line(5, 'workbench.record.error', { where: 'w', text: 't' }, { layer: 'workbench', start: '1791948729050', level: 'error' })]);
  write('host-1-2.debug.jsonl.10', [open(4, 'host'), line(6, 'host.window.event', { window: 'main', kind: 'focus' }, { level: 'debug' })]);
  write('probe-3-4.jsonl', [open(1, 'probe'), line(2, 'host.surprise', {}, { layer: 'sidecar' })]);
  write('notes.txt', ['not an event file']);
  const logs = join(root, 'logs');
  assert.deepEqual(auditLogDirectories({ ...catalog, layers: [...catalog.layers, 'sidecar'] }, [root]), [
    `${join(logs, 'host-1-2.jsonl')}:2: undeclared error w: t`,
    `${join(logs, 'probe-3-4.jsonl')}:2: event host.surprise is not declared`,
  ]);
});

test('the catalog declares the chain of each operation of the page and the first event of each requires identifiers', () => {
  const real = JSON.parse(readFileSync(new URL('../../docs/spec/events.json', import.meta.url), 'utf8'));
  const first = { plugin: 'workbench.plugin.operation', project: 'workbench.project.operation', window: 'workbench.window.operation', settings: 'workbench.settings.change', update: 'workbench.update.operation' };
  for (const [chain, event] of Object.entries(first)) {
    // The close of a window ends its page before the page records the completion of the call (docs/spec/logging.md#operation-chains).
    const call = chain === 'window' ? [] : ['workbench.call'];
    assert.deepEqual(real.chains[chain], [event, ...call, 'host.binding.call'], chain);
    assert.equal(real.events[event].cids, 'required', event);
    assert.equal(real.events[event].layer, 'workbench', event);
  }
  assert.deepEqual(Object.keys(real.events['workbench.settings.change'].fields.properties), ['scope', 'actor', 'keys']);
  assert.deepEqual(Object.keys(real.events['workbench.plugin.operation'].fields.properties), ['action', 'plugin']);
  assert.deepEqual(Object.keys(real.events['workbench.project.operation'].fields.properties), ['action', 'project']);
  assert.deepEqual(Object.keys(real.events['workbench.window.operation'].fields.properties), ['action']);
  assert.deepEqual(Object.keys(real.events['workbench.update.operation'].fields.properties), ['action', 'version']);
});

test('the catalog puts the events that the workbench writes in the layer workbench and keeps the records of a view page in the layer page', () => {
  const real = JSON.parse(readFileSync(new URL('../../docs/spec/events.json', import.meta.url), 'utf8'));
  assert.deepEqual(real.layers, ['native', 'host', 'workbench', 'page', 'sidecar', 'sok']);
  // A view page writes its start, the theme that it applies and the records of its batcher; every other event of a document is
  // written by the workbench.
  assert.deepEqual(Object.keys(real.events).filter((name) => name.startsWith('page.')).sort(),
    ['page.log.clock', 'page.log.dropped', 'page.log.gated', 'page.start', 'page.theme.applied']);
  for (const [name, event] of Object.entries(real.events)) {
    assert.equal(event.layer === 'workbench', name.startsWith('workbench.'), name);
  }
  for (const name of ['workbench.log.clock', 'workbench.log.dropped', 'workbench.log.gated', 'workbench.call', 'workbench.record.<level>', 'workbench.fixture.step']) {
    assert.equal(real.events[name]?.layer, 'workbench', name);
  }
  // The start of the workbench states its start time; the start of a view page keeps the time origin of its document.
  assert.deepEqual(real.events['workbench.start'].fields.required, ['started_at', 'url']);
  assert.deepEqual(Object.keys(real.events['workbench.start'].fields.properties), ['started_at', 'url']);
  assert.deepEqual(real.events['page.start'].fields.required, ['time_origin', 'url']);
  assert.deepEqual(real.chains.input, ['native.input.key_down', 'host.input.relay', 'workbench.call', 'host.sidecar.request']);
  for (const [chain, event] of Object.entries({ plugin: 'workbench.plugin.operation', project: 'workbench.project.operation', window: 'workbench.window.operation', settings: 'workbench.settings.change', update: 'workbench.update.operation' })) {
    assert.equal(real.chains[chain][0], event, chain);
  }
});

const alphaCatalog = JSON.parse(readFileSync(new URL('../../docs/spec/cases/log-contract/extension/alpha.json', import.meta.url), 'utf8'));
const SIDECAR_PATH = 'sidecars/alpha/1.0.0/platform';
const PLUGIN_PATH = 'plugins/probe/1.0.0';
const probeCatalog = {
  schema: 3,
  layers: ['plugin'],
  events: {
    'plugin.probe.frame': { layer: 'plugin', class: 'input', level: 'info', fields: fieldSchema({ kind: { type: 'string' } }) },
  },
};

/** A configuration folder that has installed the sidecar `alpha`, whose `sidecar.json` names the catalog `events.json`. */
function installed(t, { sidecar = { displayName: 'soksak://sidecar/alpha', executable: 'bin/alpha', protocol: 1, events: 'events.json' }, catalog = alphaCatalog, format = 3 } = {}) {
  const root = mkdtempSync(join(tmpdir(), 'events-'));
  t.after(() => rmSync(root, { recursive: true }));
  mkdirSync(join(root, 'plugins'));
  mkdirSync(join(root, SIDECAR_PATH), { recursive: true });
  writeFileSync(join(root, 'plugins', 'installed.json'), JSON.stringify({ format, plugins: {}, sidecars: { alpha: { version: '1.0.0', path: SIDECAR_PATH } } }));
  writeFileSync(join(root, SIDECAR_PATH, 'sidecar.json'), JSON.stringify(sidecar));
  if (catalog !== null) writeFileSync(join(root, SIDECAR_PATH, 'events.json'), JSON.stringify(catalog));
  mkdirSync(join(root, 'logs'));
  return root;
}

/** A configuration folder with one installed plugin whose manifest declares an event catalog. */
function installedPlugin(t, { manifest = { id: 'probe', name: 'Probe', maker: 'soksak fixtures', description: 'Probe plugin', sections: [], events: 'events.json' }, pluginCatalog = probeCatalog } = {}) {
  const root = mkdtempSync(join(tmpdir(), 'events-'));
  t.after(() => rmSync(root, { recursive: true }));
  mkdirSync(join(root, PLUGIN_PATH), { recursive: true });
  mkdirSync(join(root, 'logs'));
  writeFileSync(join(root, 'plugins', 'installed.json'), JSON.stringify({
    format: 3,
    plugins: { probe: { version: '1.0.0', path: PLUGIN_PATH, enabled: false } },
    sidecars: {},
  }));
  writeFileSync(join(root, PLUGIN_PATH, 'plugin.json'), JSON.stringify(manifest));
  if (pluginCatalog !== null) writeFileSync(join(root, PLUGIN_PATH, 'events.json'), JSON.stringify(pluginCatalog));
  writeFileSync(join(root, 'logs', 'host-1-2.jsonl'), [
    JSON.stringify({ ts_us: 1, mono_ns: 1, seq: 1, level: 'info', class: 'lifecycle', layer: 'host', event: 'log.open', fields: { schema: 3, pid: 2, role: 'host', boot: '1-2' } }),
    JSON.stringify({ ts_us: 2, mono_ns: 2, seq: 2, level: 'info', class: 'input', layer: 'plugin', event: 'plugin.probe.frame', page: '123', fields: { kind: 'frame' } }),
  ].join('\n') + '\n');
  return root;
}

test('the audit composes every installed plugin manifest event catalog and its plugin layer', (t) => {
  const root = installedPlugin(t);
  assert.deepEqual(catalogOf(catalog, root).events['plugin.probe.frame'], probeCatalog.events['plugin.probe.frame']);
  assert.deepEqual(auditLogDirectories(catalog, [root]), []);
});

test('an installed plugin manifest or event catalog that cannot be read is an error naming its file', (t) => {
  const invalidManifest = installedPlugin(t, { manifest: { id: 'other', name: 'Probe', maker: 'soksak fixtures', description: 'Probe plugin', sections: [], events: 'events.json' } });
  assert.throws(() => catalogOf(catalog, invalidManifest), /plugin\.json:.*id.*does not match installed plugin probe/);
  const missingCatalog = installedPlugin(t, { pluginCatalog: null });
  assert.throws(() => catalogOf(catalog, missingCatalog), /events\.json: event catalog of plugin probe: ENOENT/);
  const invalidCatalog = installedPlugin(t, { pluginCatalog: { ...probeCatalog, layers: ['sidecar'] } });
  assert.throws(() => catalogOf(catalog, invalidCatalog), /events\.json:.*layers must be \["plugin"\]/);
});

test('the catalogs of the installed sidecars are read from the folders that installed.json records, through the member events of sidecar.json', (t) => {
  const root = installed(t);
  assert.deepEqual(installedSidecarCatalogs(root), [alphaCatalog]);
  const none = mkdtempSync(join(tmpdir(), 'events-'));
  t.after(() => rmSync(none, { recursive: true }));
  assert.deepEqual(installedSidecarCatalogs(none), []);
  const bare = installed(t, { sidecar: { displayName: 'soksak://sidecar/alpha', executable: 'bin/alpha', protocol: 1 }, catalog: null });
  assert.deepEqual(installedSidecarCatalogs(bare), []);
});

test('an installed sidecar whose record or catalog cannot be read is an error that names the file', (t) => {
  assert.throws(() => installedSidecarCatalogs(installed(t, { format: 1 })), /plugins\/installed\.json: format must be 3/);
  assert.throws(() => installedSidecarCatalogs(installed(t, { catalog: null })), new RegExp(`${RegExp.escape(join('platform', 'events.json'))}: the event catalog of the sidecar alpha: ENOENT`));
  assert.throws(() => catalogOf(catalog, installed(t, { catalog: { ...alphaCatalog, sidecar: undefined } })), /the member sidecar must name the sidecar/);
});

test('the events of an installed sidecar are audited against its catalog, and a chain extension finds a request that the sidecar did not follow', (t) => {
  const root = installed(t);
  const base = { schema: 3, layers: ['host', 'sidecar'], chains: { input: ['host.sidecar.request'] },
    events: {
      'log.open': alphaCatalog.events['log.open'],
      'host.sidecar.request': { layer: 'host', class: 'io', level: 'info', cids: 'required', fields: fieldSchema({'name': { type: 'string' }}, ['name']) },
    } };
  // Every line states the class that the catalog declares for its event; an undeclared event has none.
  const classOf = (event) => (base.events[event] ?? alphaCatalog.events[event])?.class;
  const line = (seq, event, fields, layer, extra = {}) => JSON.stringify({ ts_us: 1000 + seq, mono_ns: 5_000_000 + seq, seq, level: 'info', ...(classOf(event) === undefined ? {} : { class: classOf(event) }), layer, event, fields, ...extra });
  writeFileSync(join(root, 'logs', 'host-1-2.jsonl'), [
    line(1, 'log.open', { schema: 3, pid: 2, role: 'host', boot: '1-2' }, 'sidecar'),
    line(2, 'host.sidecar.request', { name: 'alpha' }, 'host', { cids: ['1-2.1'] }),
  ].join('\n') + '\n');
  writeFileSync(join(root, 'logs', 'alpha-3-4.jsonl'), [
    line(1, 'log.open', { schema: 3, pid: 3, role: 'alpha', boot: '3-4' }, 'sidecar'),
    line(2, 'sidecar.alpha.start', { pid: 3 }, 'sidecar'),
    line(3, 'sidecar.alpha.surprise', {}, 'sidecar'),
  ].join('\n') + '\n');
  const logs = join(root, 'logs');
  assert.deepEqual(auditLogDirectories(base, [root]), [
    `${join(logs, 'alpha-3-4.jsonl')}:3: event sidecar.alpha.surprise is not declared`,
    `${join(logs, 'host-1-2.jsonl')}:2: chain input of 1-2.1 lacks sidecar.alpha.write after host.sidecar.request of alpha`,
  ]);
});

test('a host stall record at warn that the gate exception stores is not an audit finding', (t) => {
  const root = mkdtempSync(join(tmpdir(), 'events-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, 'logs'));
  const line = (seq, event, fields, level = 'info') => JSON.stringify({ ts_us: 1000 + seq, mono_ns: 5_000_000 + seq, seq, level, class: 'lifecycle', layer: 'host', event, fields });
  const stall = {
    ...catalog,
    events: {
      ...catalog.events,
      'host.stall': { layer: 'host', class: 'lifecycle', level: 'warn', fields: fieldSchema({'late_ms': { type: 'number' }}, ['late_ms']) },
      'host.stall.sampled': { layer: 'host', class: 'lifecycle', level: 'warn', fields: fieldSchema({'path': { type: 'string' }, 'error': { type: 'string' }}, ['path']) },
    },
  };
  writeFileSync(join(root, 'logs', 'host-1-2.jsonl'), [
    line(1, 'log.open', { schema: 3, pid: 2, role: 'host', boot: '1-2' }),
    line(2, 'host.stall', { late_ms: 1200 }, 'warn'),
    line(3, 'host.stall.sampled', { path: '/logs/stall-host-2-3.txt' }, 'warn'),
  ].join('\n') + '\n');
  assert.deepEqual(auditLogDirectories(stall, [root]), []);
});

test('the event catalog declares the removal of a native local monitor with its fields', () => {
  const { events } = JSON.parse(readFileSync(new URL('../../docs/spec/events.json', import.meta.url), 'utf8'));
  const removed = events['native.observe.removed'];
  assert.ok(removed, 'native.observe.removed is declared');
  assert.equal(removed.layer, 'native');
  assert.equal(removed.class, 'lifecycle');
  assert.equal(removed.level, 'info');
  assert.deepEqual(removed.fields.required, ['source', 'kind', 'mode', 'removals']);
});

test('the copy of the catalog that the window checks read equals the catalog, and a copy that differs is a finding that names the command', (t) => {
  const root = mkdtempSync(join(tmpdir(), 'events-copy-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, 'docs', 'spec'), { recursive: true });
  mkdirSync(join(root, 'packages', 'window-check'), { recursive: true });
  writeFileSync(join(root, 'docs', 'spec', 'events.json'), JSON.stringify(catalog, null, 2));
  writeFileSync(join(root, 'packages', 'window-check', 'core-events.json'), JSON.stringify(catalog, null, 2));
  assert.deepEqual(catalogCopyFindings(root), []);
  const stale = { ...catalog, events: { ...catalog.events } };
  delete stale.events['host.window.event'];
  writeFileSync(join(root, 'packages', 'window-check', 'core-events.json'), JSON.stringify(stale, null, 2));
  assert.deepEqual(catalogCopyFindings(root),
    ['packages/window-check/core-events.json: differs from docs/spec/events.json; run make create-events']);
  assert.deepEqual(catalogCopyFindings(join(import.meta.dirname, '..', '..')), [], 'the copy of this repository');
});
