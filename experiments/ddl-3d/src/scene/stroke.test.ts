import test from 'node:test';
import assert from 'node:assert/strict';
import { followStroke } from '../viewer/circleAppearance.ts';
import { buildScene, unpackMesh } from './build.ts';
import type { PreparedScene } from './types.ts';

// Failure (2026-11-20, swift's iPhone and the census of 959 works): the core
// gives a line as a straight centre line, the 2D brush wavers off it, and the
// tube stayed transparent wherever the stroke strayed, so lines vanished
// from the front of the solids.
test('a painted line tube moves onto its brush stroke, as wide as the paint', () => {
  const input: PreparedScene = { ok: true, inputDigest: '', schemaDigest: '', mappingVersion: '', engineVersion: 1,
    scene: { canvas: [1, 1], background: '#ffffff', ground: false, diagnostics: [], recoveries: [], marks: [{
      sourceIndex: 0, performedIndex: 0, instanceIndex: 0, primitive: 'line',
      shape: { kind: 'path', points: [[0.1, 0.5], [0.9, 0.5]] }, transform: [1, 0, 0, 1, 0, 0],
      color: '#333333', width: 0.002, filled: false, opacity: 1, dash: [], weight: 'rotring', clips: [],
      appearance: { svg: '<svg/>', bounds: [0, 0.4, 1, 0.2], center: [0.5, 0.5] },
    }] } };
  const packet = buildScene(input), mesh = packet.meshes[0];
  assert.ok(mesh.axis, 'a painted path keeps its ring axes');
  const rings = new Set(Array.from({ length: mesh.axis!.length / 4 }, (_, i) => mesh.axis![i * 4])).size;
  assert.ok(rings >= 40, `${rings} rings along 0.8 of length`);
  // The paint: a band 0.006 wide whose centre runs 0.008 below the line on
  // the paper (canvas y 0.508), i.e. y = -0.008 on the centred plane.
  const width = 1000, height = 200, data = new Uint8ClampedArray(width * height * 4);
  for (let py = 0; py < height; py++) {
    const cy = 0.4 + (py + 0.5) / height * 0.2;
    if (Math.abs(cy - 0.508) <= 0.003) for (let px = 50; px < 950; px++) data[(py * width + px) * 4 + 3] = 255;
  }
  const geometry = unpackMesh(mesh), positions = geometry.getAttribute('position');
  followStroke(positions, mesh.axis!, data, width, height, [0, 0.4, 1, 0.2], [1, 1]);
  const ys = Array.from({ length: positions.count }, (_, i) => positions.getY(i)).filter((_, i) => positions.getX(i) > -0.3 && positions.getX(i) < 0.3);
  const centre = (Math.max(...ys) + Math.min(...ys)) / 2, half = (Math.max(...ys) - Math.min(...ys)) / 2;
  assert.ok(Math.abs(centre - -0.008) < 0.001, `centre ${centre}`);
  assert.ok(Math.abs(half - 0.0035) < 0.001, `half width ${half}`);
  geometry.dispose();
});

test('a line without paint, or a solid, has no ring axes', () => {
  const base = { sourceIndex: 0, performedIndex: 0, instanceIndex: 0, transform: [1, 0, 0, 1, 0, 0] as [number, number, number, number, number, number],
    color: '#333333', width: 0.002, filled: true, opacity: 1, dash: [], weight: 'rotring', clips: [] };
  const packet = buildScene({ ok: true, inputDigest: '', schemaDigest: '', mappingVersion: '', engineVersion: 1,
    scene: { canvas: [1, 1], background: '#ffffff', ground: false, diagnostics: [], recoveries: [], marks: [
      { ...base, primitive: 'line', shape: { kind: 'path', points: [[0.1, 0.5], [0.9, 0.5]] } },
      { ...base, sourceIndex: 1, primitive: 'square', shape: { kind: 'contour', points: [[0.1, 0.1], [0.3, 0.1], [0.3, 0.3], [0.1, 0.3]] } },
    ] } });
  assert.equal(packet.meshes[0].axis, undefined);
  assert.equal(packet.meshes[1].axis, undefined);
});

// Failure (render engine 114): the paint of a dotted hand-drawn line carries
// its own gaps, and a tube cut at other places showed neither.
test('a hand-drawn broken line is cut where its paint is, and follows it', () => {
  const spans: [number, number][] = Array.from({ length: 20 }, (_, i) => [i / 19.5, (i + 0.5) / 19.5]);
  const input: PreparedScene = { ok: true, inputDigest: '', schemaDigest: '', mappingVersion: '', engineVersion: 1,
    scene: { canvas: [1, 1], background: '#ffffff', ground: false, diagnostics: [], recoveries: [], marks: [{
      sourceIndex: 0, performedIndex: 0, instanceIndex: 0, primitive: 'line',
      shape: { kind: 'path', points: [[0.1, 0.5], [0.4, 0.5], [0.9, 0.5]] }, transform: [1, 0, 0, 1, 0, 0],
      color: '#333333', width: 0.002, filled: false, opacity: 1, dash: [], dashSpans: spans, weight: 'pen', clips: [],
      appearance: { svg: '<svg/>', bounds: [0, 0.4, 1, 0.2], center: [0.5, 0.5] },
    }] } };
  const mesh = buildScene(input).meshes[0];
  const xs = Array.from({ length: mesh.positions.length / 3 }, (_, i) => mesh.positions[i * 3] + 0.5);
  for (const x of xs) {
    const share = (x - 0.1) / 0.8;
    assert.ok(spans.some(([from, to]) => share >= from - 1e-6 && share <= to + 1e-6), `a vertex in a gap at ${share}`);
  }
  // The dashes are painted 0.008 below the line; nothing is painted between them.
  const width = 1000, height = 200, data = new Uint8ClampedArray(width * height * 4);
  for (let py = 0; py < height; py++) if (Math.abs(0.4 + (py + 0.5) / height * 0.2 - 0.508) <= 0.003) {
    for (let px = 0; px < width; px++) {
      const share = ((px + 0.5) / width - 0.1) / 0.8;
      if (spans.some(([from, to]) => share > from + 0.003 && share < to - 0.003)) data[(py * width + px) * 4 + 3] = 255;
    }
  }
  const geometry = unpackMesh(mesh), positions = geometry.getAttribute('position');
  followStroke(positions, mesh.axis!, data, width, height, [0, 0.4, 1, 0.2], [1, 1]);
  for (let i = 0; i < positions.count; i++) assert.ok(Math.abs(positions.getY(i) + 0.008) < 0.0045, `y ${positions.getY(i)}`);
  geometry.dispose();
});

// Failure (seen 2026-12-26): a gouache or watercolor line sways up to 0.05 off
// its straight path, past where the tube looked for it, and its middle was
// missing in Exhibit, solid and broken alike.
test('a tube finds the brush stroke that sways far off a straight line', () => {
  const input: PreparedScene = { ok: true, inputDigest: '', schemaDigest: '', mappingVersion: '', engineVersion: 1,
    scene: { canvas: [1, 1], background: '#ffffff', ground: false, diagnostics: [], recoveries: [], marks: [{
      sourceIndex: 0, performedIndex: 0, instanceIndex: 0, primitive: 'line',
      shape: { kind: 'path', points: [[0.1, 0.5], [0.9, 0.5]] }, transform: [1, 0, 0, 1, 0, 0],
      color: '#333333', width: 0.002, filled: false, opacity: 1, dash: [], weight: 'gouache', clips: [],
      appearance: { svg: '<svg/>', bounds: [0, 0.4, 1, 0.2], center: [0.5, 0.5] },
    }] } };
  const mesh = buildScene(input).meshes[0];
  const width = 1000, height = 200, data = new Uint8ClampedArray(width * height * 4);
  const sway = (x: number) => 0.05 * Math.sin((x - 0.1) / 0.8 * Math.PI);
  for (let px = 0; px < width; px++) for (let py = 0; py < height; py++) {
    if (Math.abs(0.4 + (py + 0.5) / height * 0.2 - 0.5 - sway((px + 0.5) / width)) <= 0.003) data[(py * width + px) * 4 + 3] = 255;
  }
  const geometry = unpackMesh(mesh), positions = geometry.getAttribute('position');
  followStroke(positions, mesh.axis!, data, width, height, [0, 0.4, 1, 0.2], [1, 1]);
  for (let i = 0; i < positions.count; i++) {
    const expected = -sway(positions.getX(i) + 0.5);
    assert.ok(Math.abs(positions.getY(i) - expected) < 0.008, `y ${positions.getY(i)} for ${expected}`);
  }
  geometry.dispose();
});
