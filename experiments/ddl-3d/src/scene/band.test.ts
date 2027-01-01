import test from 'node:test';
import assert from 'node:assert/strict';
import { buildScene } from './build.ts';
import type { GeometryMark, XY } from './types.ts';

function band(overrides: Partial<GeometryMark> = {}): GeometryMark {
  return { sourceIndex: 0, performedIndex: 0, instanceIndex: 0, primitive: 'free_line',
    shape: { kind: 'path', points: [[0, 0], [0.25, 0], [0.25, 0.75]] }, transform: [1, 0, 0, 1, 0, 0],
    color: '#333333', width: 0.135, strokeWidth: [0.03, 0.24], filled: false, opacity: 1,
    dash: [], weight: 'pen', clips: [], ...overrides };
}

function scene(...marks: GeometryMark[]) {
  return buildScene({ ok: true, inputDigest: '', schemaDigest: '', mappingVersion: '', engineVersion: 124,
    scene: { canvas: [1, 1], background: '#ffffff', ground: false, diagnostics: [], recoveries: [], marks } });
}

test('band diameters follow distance around the bend, including dash gaps', () => {
  for (const mark of [band(), band({ dash: [0.375, 0.25] }), band({ dashSpans: [[0, 0.375], [0.625, 1]] })]) {
    const { positions, axis } = scene({ ...mark, appearance: { svg: '<svg/>', bounds: [0, 0, 1, 1], center: [0.5, 0.5] } }).meshes[0];
    assert.equal(axis, undefined); // paint fitting must not resize a tapered band
    const diameters = new Map<number, number>();
    for (let i = 0; i < positions.length / 3; i++) {
      // At the top of each ring x,y coincide with the axis. On this L path
      // distance is x + y before centering the canvas and turning y over.
      const z = positions[3 * i + 2];
      if (z <= 0 || (i && positions[3 * i - 1] >= z) || positions[3 * i + 5] >= z) continue;
      const distance = positions[3 * i] - positions[3 * i + 1] + 1;
      diameters.set(distance, 2 * z);
    }
    for (const distance of mark.dash.length || mark.dashSpans ? [0, 0.25, 0.375, 0.625, 1] : [0, 0.25, 1]) {
      const expected = 0.03 + distance * 0.21;
      assert.ok(Math.abs(diameters.get(distance)! / expected - 1) < 0.05, JSON.stringify([...diameters]));
    }
  }
});

test('uniform tubes retain their diameter and thin tubes retain six sides', () => {
  for (const width of [0.009, 0.01, 0.12]) {
    const { positions } = scene(band({ width, strokeWidth: undefined })).meshes[0];
    const sides = (positions.length / 3 - 2) / 3;
    assert.ok(width < 0.01 ? sides === 6 : sides > 6);
    assert.ok(Math.abs(positions[2] * 2 - width) < 1e-6);
  }
});

test('dense bands keep their taper within the original triangle budget', () => {
  const points = Array.from({ length: 6000 }, (_, i): XY => [i / 6000, 0.5]);
  const packet = scene(...[0, 1, 2].map(sourceIndex => band({ sourceIndex, shape: { kind: 'path', points } })));
  assert.equal(packet.triangles, 3 * points.length * 12);
  const { positions } = packet.meshes[0];
  assert.ok(Math.abs(positions[2] * 2 - 0.03) < 1e-6);
  assert.ok(Math.abs(positions[(points.length - 1) * 18 + 2] * 2 - 0.24) < 1e-6);
});
