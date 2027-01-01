import {
  BufferGeometry, Float32BufferAttribute, Uint32BufferAttribute, SphereGeometry,
  PlaneGeometry, Shape, ExtrudeGeometry, Matrix4, Vector3, EdgesGeometry, MeshBasicMaterial,
} from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';
import { Brush, Evaluator, INTERSECTION } from 'three-bvh-csg';
import type { XY, GeometryMark, PreparedScene, MeshPacket, ScenePacket } from './types.ts';
import { assignLayers } from './layers.ts';
import { lineDepthLayout } from './lineDepth.ts';

const MAX_TRIANGLES = 500_000;
const MAX_BYTES = 128 * 1024 * 1024;
const EPS = 1e-8;
const finite = (v: number) => Number.isFinite(v) && Math.abs(v) < 1000;
const validPoint = (p: XY) => p.length === 2 && p.every(finite);
const distance = (a: XY, b: XY) => Math.hypot(a[0] - b[0], a[1] - b[1]);

function clean(points: XY[], closed = false): XY[] {
  if (points.length > 8192 || points.some(p => !validPoint(p))) throw new Error('invalid_or_excessive_contour');
  const result = points.filter((p, i) => i === 0 || distance(p, points[i - 1]) > EPS);
  if (closed && result.length > 2 && distance(result[0], result.at(-1)!) < EPS) result.pop();
  if (result.length < (closed ? 3 : 2)) throw new Error('degenerate_geometry');
  return result;
}

function attributes(geometry: BufferGeometry): BufferGeometry {
  for (const key of Object.keys(geometry.attributes)) if (key !== 'position' && key !== 'normal' && key !== 'axis') geometry.deleteAttribute(key);
  geometry.clearGroups();
  if (!geometry.getAttribute('normal')) geometry.computeVertexNormals();
  return geometry;
}

function combine(parts: BufferGeometry[]): BufferGeometry {
  if (!parts.length) throw new Error('empty_geometry');
  // A tube's ring axes survive only when every part has them.
  if (!parts.every(g => g.getAttribute('axis'))) parts.forEach(g => g.deleteAttribute('axis'));
  // Tubes share their ring vertices; keep that unless a part has no index.
  const indexed = parts.every(g => g.index);
  const source = parts.map(g => attributes(g.index && !indexed ? g.toNonIndexed() : g));
  const merged = mergeGeometries(source, false);
  for (const geometry of new Set([...parts, ...source])) geometry.dispose();
  if (!merged) throw new Error('geometry_merge_failed');
  return merged;
}

/** A closed tube around a polyline. Its circular section has no end holes.
 * Each vertex keeps its ring's axis (centre x, y and the unit tangent x, y),
 * so paint can later move a ring onto the brush stroke it belongs to. */
function tube(points: Vector3[], startRadius: number, closed = false, sides = 6, slope = 0): BufferGeometry {
  const positions: number[] = [], indices: number[] = [], axis: number[] = [];
  const n = points.length;
  if (n < 2 || n > 8192 || !(startRadius > 0 && finite(startRadius))) throw new Error('invalid_tube');
  // Parallel-transported frames also work for the sphere's latitude/longitude rings.
  let normal = new Vector3(0, 0, 1);
  let along = 0;
  for (let i = 0; i < n; i++) {
    if (i && slope) along += points[i].distanceTo(points[i - 1]);
    const radius = startRadius + slope * along;
    const previous = points[closed ? (i + n - 1) % n : Math.max(0, i - 1)];
    const next = points[closed ? (i + 1) % n : Math.min(n - 1, i + 1)];
    const tangent = next.clone().sub(previous).normalize();
    if (Math.abs(tangent.dot(normal)) > 0.98) normal = new Vector3(0, 1, 0);
    const binormal = tangent.clone().cross(normal).normalize();
    normal = binormal.clone().cross(tangent).normalize();
    const flat = Math.hypot(tangent.x, tangent.y) || 1;
    for (let j = 0; j < sides; j++) {
      const theta = 2 * Math.PI * j / sides;
      const p = points[i].clone().addScaledVector(normal, radius * Math.cos(theta)).addScaledVector(binormal, radius * Math.sin(theta));
      positions.push(p.x, p.y, p.z);
      axis.push(points[i].x, points[i].y, tangent.x / flat, tangent.y / flat);
    }
  }
  for (let i = 0; i < (closed ? n : n - 1); i++) {
    for (let j = 0; j < sides; j++) {
      const a = i * sides + j, b = i * sides + (j + 1) % sides;
      const c = ((i + 1) % n) * sides + j, d = ((i + 1) % n) * sides + (j + 1) % sides;
      indices.push(a, b, c, b, d, c);
    }
  }
  if (!closed) {
    positions.push(...points[0].toArray(), ...points[n - 1].toArray());
    axis.push(...axis.slice(0, 4), ...axis.slice((n - 1) * sides * 4, (n - 1) * sides * 4 + 4));
    for (let j = 0; j < sides; j++) {
      indices.push(n * sides, (j + 1) % sides, j);
      indices.push(n * sides + 1, (n - 1) * sides + j, (n - 1) * sides + (j + 1) % sides);
    }
  }
  const result = new BufferGeometry();
  result.setAttribute('position', new Float32BufferAttribute(positions, 3));
  result.setAttribute('axis', new Float32BufferAttribute(axis, 4));
  result.setIndex(indices);
  result.computeVertexNormals();
  return result;
}

/** A painted path gets a ring at least every 0.02 of its length (at most 64
 * per piece), so its tube can bend with the brush. A `dash` has rings inside
 * it as well, since its two ends stand on the edge of the paint. */
function ringed(points: XY[], dash = false): XY[] {
  const length = points.slice(1).reduce((sum, p, i) => sum + distance(p, points[i]), 0);
  const spacing = Math.max(dash ? Math.min(0.02, length / 2.5) : 0.02, length / 64), out: XY[] = [points[0]];
  for (let i = 1; i < points.length; i++) {
    const from = points[i - 1], to = points[i], steps = Math.floor(distance(from, to) / spacing);
    for (let k = 1; k <= steps; k++) {
      const t = k / (steps + 1);
      out.push([from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t]);
    }
    out.push(to);
  }
  return out;
}

type Piece = { path: XY[]; offset: number };

/** Segment dash lengths in source units, carrying phase across every vertex. */
export function dashedPaths(points: XY[], pattern: number[]): XY[][] {
  return dashedPieces(points, pattern).map(piece => piece.path);
}

function dashedPieces(points: XY[], pattern: number[]): Piece[] {
  if (!pattern.length) return [{ path: points, offset: 0 }];
  if (pattern.length > 16 || pattern.some(n => !finite(n) || n <= 0)) throw new Error('invalid_dash');
  const parts: Piece[] = [];
  let walked = 0, offset = 0;
  let phase = 0, remaining = pattern[0], current: XY[] = [points[0]];
  for (let i = 1; i < points.length; i++) {
    let start = points[i - 1];
    const end = points[i];
    let length = distance(start, end);
    while (length > EPS) {
      if (parts.length > 8192) throw new Error('dash_budget_exceeded');
      const step = Math.min(length, remaining), t = step / length;
      const stop: XY = [start[0] + (end[0] - start[0]) * t, start[1] + (end[1] - start[1]) * t];
      if (phase % 2 === 0) current.push(stop);
      walked += step; remaining -= step;
      if (remaining < EPS) {
        if (phase % 2 === 0 && current.length > 1) parts.push({ path: current, offset });
        phase = (phase + 1) % pattern.length; remaining = pattern[phase]; current = [stop]; offset = walked;
      }
      start = stop; length -= step;
    }
  }
  if (phase % 2 === 0 && current.length > 1) parts.push({ path: current, offset });
  return parts;
}

/** A contour pushed through its thickness. The walls have a ring halfway, so
 * the paint can fold in from both edges and turn back at the middle. */
function prism(points: XY[], depth?: number, steps = 2): BufferGeometry {
  const contour = clean(points, true);
  const bounds = extent(contour);
  const thickness = depth ?? Math.min(bounds[0], bounds[1]);
  if (!(thickness > EPS && finite(thickness))) throw new Error('degenerate_geometry');
  const shape = new Shape();
  shape.moveTo(...contour[0]);
  for (const point of contour.slice(1)) shape.lineTo(...point);
  shape.closePath();
  return attributes(new ExtrudeGeometry(shape, { depth: thickness, bevelEnabled: false, steps }).translate(0, 0, -thickness / 2));
}

/** The share of the canvas a contour covers once placed, inside the canvas. */
export function canvasCoverage(points: XY[], transform: number[], canvas: XY): number {
  const [a, b, c, d, e, f] = transform;
  let polygon: XY[] = points.map(([x, y]) => [a * x + c * y + e, b * x + d * y + f]);
  // Clip to the canvas, one edge at a time.
  const edges: [(p: XY) => number, (p: XY, q: XY) => XY][] = [0, 1].flatMap(axis => [0, canvas[axis]].map(limit => {
    const inside = (p: XY) => limit === 0 ? p[axis] : limit - p[axis];
    return [inside, (p: XY, q: XY): XY => {
      const t = inside(p) / (inside(p) - inside(q));
      return [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
    }] as [(p: XY) => number, (p: XY, q: XY) => XY];
  }));
  for (const [inside, cross] of edges) {
    const next: XY[] = [];
    polygon.forEach((p, i) => {
      const q = polygon[(i + 1) % polygon.length];
      if (inside(p) >= 0) next.push(p);
      if ((inside(p) >= 0) !== (inside(q) >= 0)) next.push(cross(p, q));
    });
    polygon = next;
    if (polygon.length < 3) return 0;
  }
  const area = Math.abs(polygon.reduce((sum, p, i) => sum + p[0] * polygon[(i + 1) % polygon.length][1] - polygon[(i + 1) % polygon.length][0] * p[1], 0)) / 2;
  return area / (canvas[0] * canvas[1]);
}

/** How far a filled square becomes a board: 0 below a fifth of the canvas, 1
 * from half of it (the author's choice, 2026-11-20: the ground is a board
 * standing at the back, not a block that holds every other layer). */
export function boardShare(coverage: number): number {
  const t = Math.min(1, Math.max(0, (coverage - 0.2) / 0.3));
  return t * t * (3 - 2 * t);
}
/** A board's thickness, in short sides of the canvas. */
export const BOARD = 0.02;

function extent(points: XY[]): XY {
  return [Math.max(...points.map(p => p[0])) - Math.min(...points.map(p => p[0])),
    Math.max(...points.map(p => p[1])) - Math.min(...points.map(p => p[1]))];
}

/** The pieces of a path that lie under its painted dashes. */
export function spannedPaths(points: XY[], spans: [number, number][]): XY[][] {
  return spannedPieces(points, spans).map(piece => piece.path);
}

function spannedPieces(points: XY[], spans: [number, number][]): Piece[] {
  if (spans.length > 8192 || spans.some(([from, to], i) => !(from >= 0 && to <= 1 && to > from) || (i > 0 && from < spans[i - 1][1]))) throw new Error('invalid_dash');
  const lengths = [0];
  for (let i = 1; i < points.length; i++) lengths.push(lengths[i - 1] + distance(points[i - 1], points[i]));
  const total = lengths[lengths.length - 1];
  if (!(total > EPS)) return [{ path: points, offset: 0 }];
  let index = 1;
  const at = (length: number): XY => {
    while (index < points.length - 1 && lengths[index] < length) index++;
    const t = Math.min(1, Math.max(0, (length - lengths[index - 1]) / Math.max(EPS, lengths[index] - lengths[index - 1])));
    const [from, to] = [points[index - 1], points[index]];
    return [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t];
  };
  return spans.map(([from, to]) => {
    const start = at(from * total), first = index, end = at(to * total);
    const between = points.slice(first, index).filter((_, i) => lengths[first + i] > from * total + EPS && lengths[first + i] < to * total - EPS);
    return { path: [start, ...between, end], offset: from * total };
  }).filter(({ path }) => distance(path[0], path[path.length - 1]) > EPS || path.length > 2);
}

function pyramid(points: XY[]): BufferGeometry {
  const p = clean(points, true);
  const depth = Math.min(...extent(p));
  const center: XY = [p.reduce((n, v) => n + v[0], 0) / 3, p.reduce((n, v) => n + v[1], 0) / 3];
  const vertices = p.map(v => new Vector3(...v, depth / 2));
  vertices.push(new Vector3(...center, -depth / 2));
  const faces = [[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0]];
  const centroid = new Vector3(...center, depth / 4);
  const flat: number[] = [];
  for (let [a, b, c] of faces) {
    const normal = vertices[b].clone().sub(vertices[a]).cross(vertices[c].clone().sub(vertices[a]));
    if (normal.dot(vertices[a].clone().sub(centroid)) < 0) [b, c] = [c, b];
    flat.push(...vertices[a].toArray(), ...vertices[b].toArray(), ...vertices[c].toArray());
  }
  const geometry = new BufferGeometry();
  geometry.setAttribute('position', new Float32BufferAttribute(flat, 3));
  geometry.computeVertexNormals();
  return geometry;
}

function cloud(points: XY[]): BufferGeometry {
  // The core's radial contour stays intact at Z=0. Rings shrink toward both poles.
  const p = clean(points, true), depth = Math.min(...extent(p));
  const cx = p.reduce((s, v) => s + v[0], 0) / p.length, cy = p.reduce((s, v) => s + v[1], 0) / p.length;
  const positions: number[] = [], indices: number[] = [];
  // Orient outward before creating consistently wound rings.
  const area = p.reduce((s, v, i) => s + v[0] * p[(i + 1) % p.length][1] - p[(i + 1) % p.length][0] * v[1], 0);
  if (area < 0) p.reverse();
  for (let r = 1; r < 8; r++) {
    const angle = -Math.PI / 2 + r * Math.PI / 8;
    for (const v of p) positions.push(cx + (v[0] - cx) * Math.cos(angle), cy + (v[1] - cy) * Math.cos(angle), depth / 2 * Math.sin(angle));
  }
  for (let r = 0; r < 6; r++) for (let i = 0; i < p.length; i++) {
    const a = r * p.length + i, b = r * p.length + (i + 1) % p.length, c = a + p.length, d = b + p.length;
    indices.push(a, b, c, b, d, c);
  }
  positions.push(cx, cy, -depth / 2, cx, cy, depth / 2);
  for (let i = 0; i < p.length; i++) {
    indices.push(7 * p.length, (i + 1) % p.length, i);
    indices.push(7 * p.length + 1, 6 * p.length + i, 6 * p.length + (i + 1) % p.length);
  }
  const geometry = new BufferGeometry();
  geometry.setAttribute('position', new Float32BufferAttribute(positions, 3)); geometry.setIndex(indices); geometry.computeVertexNormals();
  return attributes(geometry);
}

function stroke3d(points: Vector3[], width: number, pattern: number[], closed = false): BufferGeometry {
  if (!pattern.length) return tube(points, width / 2, closed);
  if (pattern.some(v => !finite(v) || v <= 0) || pattern.length > 16) throw new Error('invalid_dash');
  if (closed) points = [...points, points[0]];
  const parts: BufferGeometry[] = [];
  let phase = 0, remaining = pattern[0], current = [points[0]];
  for (let i = 1; i < points.length; i++) {
    let start = points[i - 1], length = start.distanceTo(points[i]);
    while (length > EPS) {
      if (parts.length > 8192) throw new Error('dash_budget_exceeded');
      const step = Math.min(length, remaining), end = start.clone().lerp(points[i], step / length);
      if (phase % 2 === 0) current.push(end);
      remaining -= step;
      if (remaining < EPS) {
        if (phase % 2 === 0 && current.length > 1) parts.push(tube(current, width / 2));
        phase = (phase + 1) % pattern.length; remaining = pattern[phase]; current = [end];
      }
      start = end; length -= step;
    }
  }
  if (phase % 2 === 0 && current.length > 1) parts.push(tube(current, width / 2));
  return combine(parts);
}

function roundOutline(center: XY, radii: XY, width: number, dash: number[]): BufferGeometry {
  const parts: BufferGeometry[] = [], rz = Math.min(...radii);
  const ring = (fn: (angle: number) => Vector3) => parts.push(stroke3d(Array.from({ length: 32 }, (_, i) => fn(i * Math.PI / 16)), width, dash, true));
  for (const latitude of [-Math.PI / 4, 0, Math.PI / 4]) {
    ring(a => new Vector3(center[0] + radii[0] * Math.cos(latitude) * Math.cos(a), center[1] + radii[1] * Math.cos(latitude) * Math.sin(a), rz * Math.sin(latitude)));
  }
  for (let longitude = 0; longitude < Math.PI - EPS; longitude += Math.PI / 3) {
    ring(a => new Vector3(center[0] + radii[0] * Math.cos(a) * Math.cos(longitude), center[1] + radii[1] * Math.cos(a) * Math.sin(longitude), rz * Math.sin(a)));
  }
  return combine(parts);
}

function roundSegments(mark: GeometryMark, count: number): number {
  // Match detail to the painted footprint, reserving half the scene budget for
  // paths, non-round solids and clipping. Keep large, sparse rounds at 96.
  const diameter = mark.appearance ? Math.max(...mark.appearance.bounds.slice(2)) : 0;
  const visual = Math.ceil(2 * Math.PI * Math.sqrt(diameter * 1024 / 2));
  const share = Math.floor(Math.sqrt(MAX_TRIANGLES / 2 / Math.max(1, count)));
  return Math.max(16, Math.floor(Math.min(96, visual, share) / 4) * 4);
}

/** The z scale `world` gives a placed solid: its transform's smaller stretch. */
function zScaleOf(transform: number[]): number {
  const [a, b, c, d] = transform, sum = a*a + b*b + c*c + d*d, det = a*d - b*c;
  return Math.sqrt(Math.max(0, (sum - Math.sqrt(Math.max(0, sum*sum - 4*det*det))) / 2));
}

/** A filled square's board share (see boardShare); other marks are 0. */
export function markBoard(mark: GeometryMark, canvas: XY): number {
  if (mark.primitive !== 'square' || !mark.filled || mark.shape.kind !== 'contour' || mark.transform.length !== 6 || !mark.transform.every(finite)) return 0;
  return boardShare(canvasCoverage(mark.shape.points, mark.transform, canvas));
}

/** An object's drawing is a flat sheet over its paint; its box is not drawn. */
function sheet([x, y, width, height]: [number, number, number, number], canvas: XY): BufferGeometry {
  return attributes(new PlaneGeometry(width, height).translate(x + (width - canvas[0]) / 2, (canvas[1] - height) / 2 - y, 0));
}

function localGeometry(mark: GeometryMark, roundCount: number, canvas: XY, detail: boolean): BufferGeometry {
  const { shape, width } = mark;
  if (!(width > 0 && finite(width))) throw new Error('invalid_width');
  if (shape.kind === 'round') {
    if (!validPoint(shape.center) || !validPoint(shape.radii) || shape.radii.some(v => v <= 0)) throw new Error('invalid_round');
    if (!mark.filled && !mark.appearance) return roundOutline(shape.center, shape.radii, width, mark.dash);
    const segments = mark.appearance ? roundSegments(mark, roundCount) : 24;
    return attributes(new SphereGeometry(1, segments, mark.appearance ? segments / 2 : 16).scale(...shape.radii, Math.min(...shape.radii)).translate(...shape.center, 0));
  }
  const points = clean(shape.points, shape.kind === 'contour');
  if (shape.kind === 'path') {
    // Include gaps in the distance along the original stroke.
    const widths = mark.strokeWidth;
    if (widths && (!validPoint(widths) || widths.some(w => w <= 0))) throw new Error('invalid_width');
    const [start, end] = widths ?? [width, width];
    const length = widths ? points.slice(1).reduce((sum, p, i) => sum + distance(p, points[i]), 0) : 1;
    const slope = (end - start) / (2 * length);
    const widest = Math.max(start, end);
    const sides = !detail || widest < 0.01 ? 6 : widest < 0.03 ? 8 : widest < 0.08 ? 12 : 16;
    const spans = mark.dashSpans;
    const pieces = spans?.length ? spannedPieces(points, spans) : dashedPieces(points, mark.dash);
    return combine(pieces.map(({ path, offset }) => {
      const rings = spans?.length || mark.appearance ? ringed(path, !!spans?.length) : path;
      return tube(rings.map(p => new Vector3(...p, 0)), start / 2 + slope * offset, false, sides, slope);
    }));
  }
  // A smooth cloud's solid has no edge sharp enough to outline; trace the contour itself.
  if (mark.primitive === 'cloudform' && !mark.filled) return stroke3d(points.map(p => new Vector3(...p, 0)), width, mark.dash, true);
  // A filled square that covers much of the canvas thins toward a board.
  const board = markBoard(mark, canvas);
  const thickness = board > 0 ? (() => {
    const own = Math.min(...extent(points)), boardDepth = BOARD * Math.min(...canvas) / Math.max(EPS, zScaleOf(mark.transform));
    return own + (Math.min(own, boardDepth) - own) * board;
  })() : undefined;
  const solid = mark.primitive === 'triangle' ? pyramid(points) : mark.primitive === 'cloudform' ? cloud(points) : prism(points, thickness);
  if (mark.filled) return solid;
  const edges = new EdgesGeometry(solid, 28), positions = edges.getAttribute('position');
  const parts: BufferGeometry[] = [];
  for (let i = 0; i < positions.count; i += 2) {
    const a = new Vector3().fromBufferAttribute(positions, i), b = new Vector3().fromBufferAttribute(positions, i + 1);
    if (a.distanceTo(b) > EPS) parts.push(stroke3d([a, b], width, mark.dash));
  }
  edges.dispose(); solid.dispose();
  return combine(parts);
}

/** Canvas Y points down; reverse triangle winding when this affine reflects it. */
function world(geometry: BufferGeometry, transform: number[], canvas: XY): BufferGeometry {
  if (transform.length !== 6 || !transform.every(finite)) throw new Error('invalid_transform');
  const [a, b, c, d, e, f] = transform;
  const sum = a*a + b*b + c*c + d*d, det = a*d - b*c;
  const zScale = Math.sqrt(Math.max(0, (sum - Math.sqrt(Math.max(0, sum*sum - 4*det*det))) / 2));
  const matrix = new Matrix4().set(a, c, 0, e - canvas[0] / 2, -b, -d, 0, canvas[1] / 2 - f, 0, 0, zScale, 0, 0, 0, 0, 1);
  if (Math.abs(matrix.determinant()) < EPS) throw new Error('singular_transform');
  geometry.applyMatrix4(matrix);
  // Ring axes move with the solid: centres as points, tangents as directions.
  const axis = geometry.getAttribute('axis');
  if (axis) for (let i = 0; i < axis.count; i++) {
    const p = new Vector3(axis.getX(i), axis.getY(i), 0).applyMatrix4(matrix);
    const t = new Vector3(axis.getZ(i), axis.getW(i), 0).transformDirection(matrix);
    axis.setXYZW(i, p.x, p.y, t.x, t.y);
  }
  if (matrix.determinant() < 0) {
    const count = geometry.getAttribute('position').count;
    const index = geometry.index ? Array.from(geometry.index.array) : Array.from({ length: count }, (_, i) => i);
    for (let i = 0; i < index.length; i += 3) [index[i + 1], index[i + 2]] = [index[i + 2], index[i + 1]];
    geometry.setIndex(index);
  }
  return geometry;
}

function clip(geometry: BufferGeometry, contours: XY[][], canvas: XY): BufferGeometry {
  if (contours.length > 32) throw new Error('clip_depth_exceeded');
  const evaluator = new Evaluator();
  evaluator.attributes = ['position', 'normal']; evaluator.useGroups = false;
  const material = new MeshBasicMaterial();
  try {
    for (const contour of contours) {
      geometry.computeBoundingBox();
      const depth = Math.max(32, 2 * Math.max(Math.abs(geometry.boundingBox!.min.z), Math.abs(geometry.boundingBox!.max.z)) + 2);
      const boundary = world(prism(contour, depth, 1), [1, 0, 0, 1, 0, 0], canvas);
      const left = new Brush(geometry, material), right = new Brush(boundary, material);
      left.updateMatrixWorld(); right.updateMatrixWorld();
      const result = evaluator.evaluate(left, right, INTERSECTION);
      left.disposeCacheData(); right.disposeCacheData();
      geometry.dispose(); boundary.dispose(); geometry = attributes(result.geometry);
      if (!geometry.getAttribute('position').count) break;
      if ((geometry.index?.count ?? geometry.getAttribute('position').count) / 3 > MAX_TRIANGLES) throw new Error('triangle_budget_exceeded');
    }
    return geometry;
  } finally { material.dispose(); }
}

/** An unfilled round's outline in world x, y (64 points), so the glass's
 * footprint is its ring and not the sphere that stands for it. */
function roundOutlinePoints(mark: GeometryMark, canvas: XY): Float32Array | null {
  if (mark.shape.kind !== 'round' || mark.filled || mark.transform.length !== 6) return null;
  const { center, radii } = mark.shape, [a, b, c, d, e, f] = mark.transform, out = new Float32Array(128);
  for (let k = 0; k < 64; k++) {
    const t = k / 64 * 2 * Math.PI, x = center[0] + radii[0] * Math.cos(t), y = center[1] + radii[1] * Math.sin(t);
    out[2 * k] = a * x + c * y + e - canvas[0] / 2; out[2 * k + 1] = -b * x - d * y + canvas[1] / 2 - f;
  }
  return out.every(Number.isFinite) ? out : null;
}

export function buildScene(input: PreparedScene): ScenePacket {
  try {
    return buildWithDetail(input, true);
  } catch (error) {
    // Clipping can add triangles. Retry at the original six sides only for
    // mesh limits, keeping the same taper and the same scene budgets.
    if (!(error instanceof Error && ['mesh_budget_exceeded', 'triangle_budget_exceeded'].includes(error.message))) throw error;
    return buildWithDetail(input, false);
  }
}

function buildWithDetail(input: PreparedScene, detail: boolean): ScenePacket {
  const { scene } = input;
  if (scene.marks.length > 4096 || !validPoint(scene.canvas) || scene.canvas.some(v => v <= 0)) throw new Error('object_budget_exceeded');
  const output: ScenePacket = { ...input, meshes: [], canvas: scene.canvas, background: scene.background, ground: scene.ground, diagnostics: [...scene.diagnostics], recoveries: [...scene.recoveries],
    objectCount: scene.marks.length, triangles: 0, bytes: 0, clippedObjects: 0, layerCount: 0, emptyPaths: [] };
  // Do not retain the expanded DTO in the worker reply.
  delete (output as ScenePacket & { scene?: unknown }).scene;
  if (scene.presenceSvg !== undefined) {
    if (typeof scene.presenceSvg !== 'string' || scene.presenceSvg.length > 256 * 1024) throw new Error('presence_budget_exceeded');
    output.presenceSvg = scene.presenceSvg;
    output.bytes += scene.presenceSvg.length * 2;
  }
  const roundCount = scene.marks.filter(m => m.appearance && m.shape.kind === 'round').length;
  const marks = scene.marks.filter(mark => {
    if (!/^#[0-9a-f]{6}$/i.test(mark.color) || !Number.isFinite(mark.opacity) || mark.opacity < 0 || mark.opacity > 1) throw new Error('invalid_material');
    const shape = mark.shape;
    // A valid zero-length stroke has no tube. Keep its identity rather than
    // inventing a length or stopping all the other geometry in the work.
    if (mark.primitive === 'line' && mark.width > 0 && finite(mark.width)
      && mark.transform.length === 6 && mark.transform.every(finite)
      && Math.abs(mark.transform[0] * mark.transform[3] - mark.transform[1] * mark.transform[2]) > EPS
      && shape.kind === 'path' && shape.points.length >= 2 && shape.points.length <= 8192
      && shape.points.every(point => validPoint(point) && point[0] === shape.points[0][0] && point[1] === shape.points[0][1])) {
      output.emptyPaths.push({ sourceIndex: mark.sourceIndex, performedIndex: mark.performedIndex, instanceIndex: mark.instanceIndex });
      return false;
    }
    return true;
  });
  const lineDepth = lineDepthLayout(marks, scene.canvas);
  if (scene.marks.some(m => m.appearance && m.shape.kind === 'round' && roundSegments(m, roundCount) < 96)) output.diagnostics.push('round_detail_adapted');
  // The core holds objects' drawings to their own total, so they never fail the rest here.
  let drawings = 0;
  const append = (geometry: BufferGeometry, mark: GeometryMark, role: MeshPacket['role']) => {
    try {
      if (mark.clips.length) geometry = clip(geometry, mark.clips, scene.canvas);
      const appearance = role === 'object' ? mark.appearance : mark.pairFill?.appearance;
      // The paint carries the clips itself; a box they leave nothing of is still not shown.
      if (appearance?.objectBox && geometry.getAttribute('position').count) { geometry.dispose(); geometry = sheet(appearance.bounds, scene.canvas); }
      const positions = new Float32Array(geometry.getAttribute('position').array);
      const axisAttribute = geometry.getAttribute('axis');
      // A tapered band already follows its painted centerline. Sampling paint
      // across a wide bend can pick up another reach and inflate the tube.
      const axis = role === 'object' && mark.shape.kind === 'path' && !mark.strokeWidth && mark.appearance && axisAttribute ? new Float32Array(axisAttribute.array) : null;
      if (!positions.length) { if (role === 'object') output.clippedObjects++; return; }
      if (positions.some(v => !finite(v))) throw new Error('invalid_vertices');
      const normals = new Float32Array(geometry.getAttribute('normal').array);
      if (normals.some(v => !Number.isFinite(v))) throw new Error('invalid_normals');
      const indices = geometry.index ? new Uint32Array(geometry.index.array) : null;
      output.triangles += (indices?.length ?? positions.length / 3) / 3;
      output.bytes += positions.byteLength + normals.byteLength + (indices?.byteLength ?? 0);
      if (appearance) {
        if (appearance.svg.length > (appearance.objectBox ? 16 : 2) * 1024 * 1024 || appearance.bounds.length !== 4
          || !appearance.bounds.every(finite) || appearance.bounds[2] <= 0 || appearance.bounds[3] <= 0
          || !validPoint(appearance.center)) throw new Error('invalid_mark_appearance');
        output.bytes += appearance.svg.length * 2;
        if (appearance.objectBox) drawings += appearance.svg.length * 2;
      }
      if (output.triangles > MAX_TRIANGLES || output.bytes - drawings > MAX_BYTES) throw new Error('mesh_budget_exceeded');
      if (axis) output.bytes += axis.byteLength;
      const outline = role === 'object' ? roundOutlinePoints(mark, scene.canvas) : null;
      if (outline) output.bytes += outline.byteLength;
      output.meshes.push({ ...(axis ? { axis } : {}), ...(outline ? { outline } : {}), positions, normals, indices, color: mark.color, opacity: mark.opacity,
        sourceIndex: mark.sourceIndex, performedIndex: mark.performedIndex, instanceIndex: mark.instanceIndex, primitive: mark.primitive,
        role, filled: role === 'pair-fill' || mark.filled, layerIndex: 0, layerZ: 0, ...(appearance ? { appearance } : {}),
        ...(role === 'object' && !appearance?.objectBox && markBoard(mark, scene.canvas) > 0 ? { board: markBoard(mark, scene.canvas) } : {}),
        ...(role === 'pair-fill' ? { relatedSourceIndex: mark.pairFill?.sourceIndex,
          relatedPerformedIndex: mark.pairFill?.performedIndex, relatedInstanceIndex: mark.pairFill?.instanceIndex } : {}) });
    } finally { geometry.dispose(); }
  };
  for (const mark of marks) {
    append(world(localGeometry(lineDepth.mark(mark), roundCount, scene.canvas, detail), mark.transform, scene.canvas), mark, 'object');
    if (mark.pairFill) append(world(prism(mark.pairFill.points), [1, 0, 0, 1, 0, 0], scene.canvas),
      { ...mark, color: mark.pairFill.color, opacity: mark.pairFill.opacity }, 'pair-fill');
  }
  if (!output.meshes.length && !scene.ground && !output.presenceSvg) throw new Error('no_visible_geometry');
  output.layerCount = assignLayers(output.meshes, scene.canvas);
  lineDepth.assign(output.meshes);
  return output;
}

export function unpackMesh(packet: MeshPacket): BufferGeometry {
  const geometry = new BufferGeometry();
  geometry.setAttribute('position', new Float32BufferAttribute(packet.positions, 3));
  geometry.setAttribute('normal', new Float32BufferAttribute(packet.normals, 3));
  if (packet.axis) geometry.setAttribute('axis', new Float32BufferAttribute(packet.axis, 4));
  if (packet.indices) geometry.setIndex(new Uint32BufferAttribute(packet.indices, 1));
  return geometry;
}
