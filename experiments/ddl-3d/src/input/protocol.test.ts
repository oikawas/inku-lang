import test from 'node:test';
import assert from 'node:assert/strict';
import { PROTOCOL, resolveViewMode, validLoad, validState } from './protocol.ts';

const base = { position: [0, 0, 20], target: [0, 0, 0], zoom: 1, projection: 'orthographic', depth: 1, orthoHeight: 2 };
const glass = { angle: 1, leaf: 0.6, light: 0, glassColor: 'none', frictionless: true };

test('load-work accepts the host mode and defaults to Solids', () => {
  const load = { protocol: PROTOCOL, type: 'load-work', requestId: 1, mountId: 'test', inputJson: '{}', locale: 'en', theme: 'light' };
  for (const viewMode of ['glass', 'solids']) {
    const message = { ...load, viewMode };
    assert.ok(validLoad(message));
    assert.equal(resolveViewMode(message), viewMode);
  }
  assert.equal(validLoad({ ...load, viewMode: 'mirror' }), false);
  assert.ok(validLoad(load));
  assert.equal(resolveViewMode(load), 'solids');
  const remembered = { ...load, viewState: { ...base, viewMode: 'glass' } };
  assert.ok(validLoad(remembered));
  assert.equal(resolveViewMode(remembered), 'glass');
  assert.equal(resolveViewMode({ ...remembered, viewMode: 'solids' }), 'solids');
});

test('a view state may name its view and carry the glass settings in their ranges', () => {
  assert.equal(validState(base), true);
  assert.equal(validState({ ...base, viewMode: 'solids' }), true);
  assert.equal(validState({ ...base, viewMode: 'glass', glass }), true);
  assert.equal(validState({ ...base, viewMode: 'glass', glass: { ...glass, angle: 2, leaf: 0, light: -1, glassColor: 'layers', frictionless: false } }), true);
});

test('an unknown view or a glass setting out of its range is refused', () => {
  assert.equal(validState({ ...base, viewMode: 'mirror' }), false);
  for (const change of [{ angle: 2.01 }, { leaf: -0.1 }, { light: 1.5 }, { light: Number.NaN }, { glassColor: 'red' }, { frictionless: 1 }]) {
    assert.equal(validState({ ...base, viewMode: 'glass', glass: { ...glass, ...change } }), false, JSON.stringify(change));
  }
  const { angle: _angle, ...missing } = glass;
  assert.equal(validState({ ...base, glass: missing }), false);
});

test('the solids settings are kept in their ranges', () => {
  const solids = { frictionless: true, light: 0, open: true };
  assert.equal(validState({ ...base, viewMode: 'solids', solids }), true);
  assert.equal(validState({ ...base, viewMode: 'solids', solids: { frictionless: false, light: -1, open: false } }), true);
  for (const change of [{ light: 1.01 }, { light: Number.NaN }, { open: 'yes' }, { frictionless: 0 }]) {
    assert.equal(validState({ ...base, viewMode: 'solids', solids: { ...solids, ...change } }), false, JSON.stringify(change));
  }
  assert.equal(validState({ ...base, solids: { frictionless: true, light: 0 } }), false);
});
