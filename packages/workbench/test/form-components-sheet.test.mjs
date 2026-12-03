// The design sheet of the form components (docs/spec/cases/form-components-sheet.json, from the design file's form-component section).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const SHEET = JSON.parse(readFileSync(new URL('../../../docs/spec/cases/form-components-sheet.json', import.meta.url), 'utf8'));

// The rows of the dark and light panels of the design, in their order.
const ROWS = ['Button', 'Toggle', 'Segmented', 'Select', 'Text', 'Number', 'Slider', 'Search', 'Badge', 'Chip', 'Order', 'Theme', 'Status'];

test('the design sheet has one record per panel row of the form-component section, in the design order', () => {
  assert.deepEqual(SHEET.components.map(({ name }) => name), ROWS);
});

test('every measure of a component is a number in px or a ratio and names the design line it comes from', () => {
  for (const component of SHEET.components) {
    assert.ok(component.measures.length > 0, `${component.name} has no measures`);
    for (const measure of component.measures) {
      assert.equal(typeof measure.value, 'number', `${component.name}.${measure.name}`);
      assert.ok(['px', 'ratio'].includes(measure.unit), `${component.name}.${measure.name}`);
      assert.match(measure.source, /^docs\/design\/settings-projects-plugins\.html:\d+/, `${component.name}.${measure.name} has no design line`);
    }
  }
});

test('the sheet states the condition of the comparison: window 1200 by 800, zoom 1, light and dark', () => {
  assert.deepEqual(SHEET.condition, { window: { width: 1200, height: 800 }, zoom: 1, modes: ['light', 'dark'] });
});
