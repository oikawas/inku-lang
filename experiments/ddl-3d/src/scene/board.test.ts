import test from 'node:test';
import assert from 'node:assert/strict';
import { BOARD, boardShare, buildScene, canvasCoverage, unpackMesh } from './build.ts';
import type { PreparedScene } from './types.ts';

const square = (size: [number, number], filled = true, primitive = 'square'): PreparedScene => ({
  ok: true, inputDigest: '', schemaDigest: '', mappingVersion: '', engineVersion: 1,
  scene: { canvas: [1, 1], background: '#ffffff', ground: false, diagnostics: [], recoveries: [], marks: [{
    sourceIndex: 0, performedIndex: 0, instanceIndex: 0, primitive,
    shape: { kind: 'contour', points: [[0, 0], [size[0], 0], [size[0], size[1]], [0, size[1]]] }, transform: [1, 0, 0, 1, 0, 0],
    color: '#333333', width: 0.004, filled, opacity: 1, dash: [], weight: 'rotring', clips: [],
  }] },
});
const depth = (input: PreparedScene) => {
  const packet = buildScene(input), geometry = unpackMesh(packet.meshes[0]); geometry.computeBoundingBox();
  const box = geometry.boundingBox!; geometry.dispose();
  return { thickness: box.max.z - box.min.z, board: packet.meshes[0].board };
};
const close = (a: number, b: number) => assert.ok(Math.abs(a - b) < 1e-6, `${a} != ${b}`);

test('coverage counts only the part inside the canvas', () => {
  close(canvasCoverage([[0, 0], [1, 0], [1, 1], [0, 1]], [1, 0, 0, 1, 0, 0], [1, 1]), 1);
  close(canvasCoverage([[0, 0], [1, 0], [1, 1], [0, 1]], [1, 0, 0, 1, 0.5, 0], [1, 1]), 0.5);
  close(canvasCoverage([[0, 0], [1, 0], [1, 1], [0, 1]], [2, 0, 0, 2, -0.5, -0.5], [1, 1]), 1);
  close(canvasCoverage([[0, 0], [1, 0], [1, 1], [0, 1]], [1, 0, 0, 1, 2, 0], [1, 1]), 0);
});

// Failure (2026-11-20): a filled square as large as the canvas became a block
// as deep as the canvas, holding every other layer inside it.
test('a filled square over half the canvas is a board; a small one stays a cube', () => {
  assert.equal(boardShare(0.2), 0); assert.equal(boardShare(0.5), 1); close(boardShare(0.35), 0.5);
  const ground = depth(square([1, 0.6]));
  close(ground.thickness, BOARD); assert.equal(ground.board, 1);
  const cube = depth(square([0.24, 0.24]));
  close(cube.thickness, 0.24); assert.equal(cube.board, undefined);
  // Between a fifth and a half, the thickness moves smoothly between the two.
  const between = depth(square([1, 0.35]));
  close(between.thickness, 0.35 + (BOARD - 0.35) * 0.5);
  // Only filled squares: an outline or another shape keeps its own depth.
  assert.equal(depth(square([1, 0.6], false)).board, undefined);
  assert.equal(depth(square([1, 0.6], true, 'polygon')).board, undefined);
});

// Failure: the box an object's drawing was placed in, which 2D never draws, stands as a dark block.
test("an object's drawing is a flat sheet over its paint, not its box", () => {
  const appearance = { svg: '<svg/>', bounds: [0.4, 0.1, 0.2, 0.7] as [number, number, number, number], center: [0.5, 0.5] as [number, number],
    objectBox: [0.42, 0.2, 0.16, 0.6] as [number, number, number, number] };
  const mark = { sourceIndex: 0, performedIndex: 0, instanceIndex: 0, primitive: 'square',
    shape: { kind: 'contour' as const, points: [[0, 0], [1, 0], [1, 1], [0, 1]] as [number, number][] }, transform: [1, 0, 0, 1, 0, 0] as [number, number, number, number, number, number],
    color: '#000000', width: 0.002, filled: true, opacity: 1, dash: [], weight: 'pen', clips: [] as [number, number][][], appearance };
  const input = (marks: (typeof mark)[]) => ({ ok: true as const, inputDigest: '', schemaDigest: '', mappingVersion: '', engineVersion: 1,
    scene: { canvas: [1, 1] as [number, number], background: '#ffffff', ground: true, diagnostics: [], recoveries: [], marks } });
  const [mesh] = buildScene(input([mark])).meshes, p = mesh.positions, side = (k: number) => [...p].filter((_, i) => i % 3 === k);
  assert.ok(side(2).every(z => z === 0)); assert.equal(mesh.board, undefined); assert.equal(mesh.appearance, appearance);
  for (const [got, want] of [[Math.min(...side(0)), -0.1], [Math.max(...side(0)), 0.1], [Math.min(...side(1)), -0.3], [Math.max(...side(1)), 0.4]]) assert.ok(Math.abs(got - want) < 1e-6);
  const cut = buildScene(input([{ ...mark, clips: [[[2, 2], [3, 2], [3, 3], [2, 3]]] }]));
  assert.equal(cut.meshes.length, 0); assert.equal(cut.clippedObjects, 1);
});
