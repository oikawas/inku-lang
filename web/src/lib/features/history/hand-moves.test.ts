// Run with: npm run test:unit  (node:test, no test dependency)
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { derivationText } from '../../derivation.ts';
import { shownThingPlaces } from '../composition-record/record.ts';
import { asksItsLineage, handMoves, handMovesText, heldBy, thingsMovedByHand } from './hand-moves.ts';
import type { LineageGraph, LineageNode } from './types.ts';

const move = (titles: string[], dx: number, dy: number, things: number[] = []) => ({ titles, things, dx, dy });
const text = (...moves: ReturnType<typeof move>[]) => ['ja', 'en'].map((lang) => handMovesText(handMoves({ derivation_kind: 'layout_change', metadata: { moves } }), lang === 'ja'));

test('a layout change names what was moved by hand and where to', () => {
	assert.deepEqual(text(move(['椿'], 0.2, 0.05)), ['椿を右へ', '椿: to the right']);
	assert.deepEqual(text(move(['椿'], -0.02, -0.3)), ['椿を上へ', '椿: up']);
	assert.deepEqual(text(move(['椿'], 0.2, -0.15)), ['椿を右上へ', '椿: to the upper right']);
	assert.deepEqual(text(move(['椿', '影'], 0.2, 0), move(['月'], 0, 0.1)), ['椿 ほか 2 つ', '椿 and 2 more']);
	// The same thing's moves are one; a thing back where it was did not move.
	assert.deepEqual(text(move(['椿'], 0.3, 0), move(['月'], 0, 0.1), move(['椿'], -0.3, 0)), ['月を下へ', '月: down']);
	assert.deepEqual(text(move(['椿'], 0.3, 0), move(['椿'], -0.3, 0)), [null, null]);
	// One title can be two things: their numbers tell them apart, or their being moved together.
	assert.deepEqual(text(move(['花'], 0.2, 0, [1]), move(['花'], -0.2, 0, [2])), ['花 ほか 1 つ', '花 and 1 more']);
	assert.deepEqual(text(move(['花', '花'], 0.2, 0)), ['花 ほか 1 つ', '花 and 1 more']);
	// Without names, only where to.
	assert.deepEqual(text(move([], -0.2, 0.2)), ['左下へ', 'to the lower left']);
	assert.deepEqual(text(move([], 0.2, 0), move([], 0.1, 0), move([], 0, 0.1)), ['右へ・下へ', 'to the right, down']);
});

test('only moves with an amount are moves by hand', () => {
	const metadata = { moves: [{ titles: ['椿'], things: [1], dx: 0.2, dy: 0 }] };
	assert.equal(derivationText('layout_change', metadata, true), '配置（椿を右へ）');
	assert.equal(derivationText('layout_change', metadata, false), 'Placement (椿: to the right)');
	// "Leave it to chance" records which layer went where; a deleted parent leaves an empty record.
	assert.equal(derivationText('layout_change', { moves: [{ layer: 0, from: '右下', to: '左上' }] }, true), '配置');
	for (const left of [{}, null, { moves: null }, { moves: [null, { dx: 'x', dy: 1 }] }]) assert.equal(derivationText('layout_change', left, true), '配置');
	assert.deepEqual(handMoves({ derivation_kind: 'color_arrangement_change', metadata }), []);
	const long = { moves: [move(['あ'.repeat(40)], 0.2, 0)] };
	assert.equal(derivationText('layout_change', long, true), `配置（${'あ'.repeat(16)}…を右へ）`);
	assert.equal(derivationText('layout_change', long, true, true), `配置（${'あ'.repeat(40)}を右へ）`);
});

/** a -> b -> ..., each work held except the first; an edge is [kind, moves]. */
function line(...edges: [string, unknown?][]): LineageGraph {
	const nodes = [...edges, null].map((_, index): LineageNode => ({
		id: `n${index}`, state: 'active', at: index,
		history: { id: `h${index}`, description_locked: index > 0 } as LineageNode['history']
	}));
	return { focus_node_id: `n${edges.length}`, nodes, edges: edges.map(([kind, moves], index) => ({
		id: `e${index}`, parent_node_id: `n${index}`, child_node_id: `n${index + 1}`, derivation_kind: kind, metadata: moves ? { moves } : {}
	})) };
}
const shown = (graph: LineageGraph) => {
	const own = graph.edges.at(-1)!;
	return { lineage_node_id: own.child_node_id, lineage_parent_node_id: own.parent_node_id, derivation_kind: own.derivation_kind,
		derivation_metadata: own.metadata, description_locked: true };
};

const moved: [string, unknown] = ['layout_change', [move(['椿'], 0.2, 0, [1])]];

test('why a description is held is said only as far as its lineage tells', () => {
	const held = (...edges: [string, unknown?][]) => { const graph = line(...edges); return [heldBy(shown(graph), null), heldBy(shown(graph), graph)]; };
	assert.deepEqual(held(moved), ['moved', 'moved']);
	assert.deepEqual(held(['ddl_edit']), ['edited', 'edited']);
	assert.deepEqual(held(moved, ['tool_change'], ['color_arrangement_change']), ['either', 'moved']);
	assert.deepEqual(held(['ddl_edit'], ['tool_change']), ['either', 'edited']);
	assert.deepEqual(held(['layout_change']), ['either', 'edited'], 'a held work under one that is not is held by its own instructions');
	assert.deepEqual(held(moved, ['ddl_edit'], ['tool_change']), ['either', 'both']);
	assert.deepEqual(held(['ddl_edit'], moved), ['moved', 'both']);
	assert.deepEqual(held(moved, ['model_comparison'], ['tool_change']), ['either', 'either'], 'another reading does not carry what is above it');
	assert.deepEqual(held(['layout_change', [{ dx: 'x', dy: 1 }]]), ['moved', 'moved'], 'the Server holds it, though the amount cannot be read');
	// The lineage answer stops at 200 edges; one of somebody else's may hide what is above it.
	const cut = line(moved, ['tool_change'], ['tool_change']);
	cut.edges.shift();
	assert.equal(heldBy(shown(cut), cut), 'either');
	const hidden = line(['ddl_edit'], ['tool_change'], ['tool_change']);
	Object.assign(hidden.nodes[1], { redacted: 'not_permitted', history: null });
	assert.equal(heldBy(shown(hidden), hidden), 'either');
});

test('a work with no parent is held by what the work itself says', () => {
	const root = { lineage_node_id: 'x', description_locked: true, input: '松', source_text: null };
	assert.equal(heldBy(root, null), 'either');
	assert.equal(heldBy({ ...root, input: '', image_ddl: {}, image_provenance: '' }, null), 'picture');
	assert.equal(heldBy({ ...root, input: '' }, null), 'written');
	// A lineage card knows its node alone; its work is read from the lineage.
	const graph = line(['tool_change']);
	Object.assign(graph.nodes[1].history!, { input: '', image_ddl: {} });
	assert.equal(heldBy({ lineage_node_id: 'n1' }, graph), 'picture');
});

test('a work deleted for good leaves only its kind, and moves under it', () => {
	/** As the Server leaves it: the works gone, the record of their edges emptied, the nearest work's edge marked when it was held through them. */
	const without = (gone: number[], ...edges: [string, unknown?][]) => {
		const graph = line(...edges);
		for (const index of gone) Object.assign(graph.nodes[index], { state: 'tombstone', redacted: 'deleted', history: undefined });
		for (const [index, edge] of graph.edges.entries()) {
			const moves = gone.includes(index + 1) ? undefined : edge.metadata?.moves;
			const through = !moves && edge.derivation_kind !== 'ddl_edit' && gone.includes(index) && !gone.includes(index + 1);
			if (gone.includes(index) || gone.includes(index + 1)) edge.metadata = moves ? { moves } : through ? { description_locked: true } : {};
		}
		return heldBy(shown(graph), graph);
	};
	assert.equal(without([1], moved, ['tool_change']), 'either');
	assert.equal(without([1, 2], moved, ['tool_change'], ['color_arrangement_change']), 'either');
	assert.equal(without([1], ['ddl_edit'], ['tool_change']), 'edited');
	assert.equal(without([0], moved), 'moved');
	assert.equal(without([2], ['ddl_edit'], ['replay'], moved), 'moved', 'the deleted replay may have read the description again');
});

test('a thing moved by hand since is no longer shown where a law put it', () => {
	const graph = line(['layout_change', [move(['月'], 0, 0.1, [3])]], ['layout_change', [move(['椿'], 0.2, 0, [1])]], ['tool_change']);
	assert.deepEqual([...thingsMovedByHand(shown(graph), graph, 'h0')].sort(), [1, 3]);
	assert.deepEqual([...thingsMovedByHand(shown(graph), graph, 'h1')], [1], 'moves older than the composition shown are in it already');
	const answer = { laws: { B1: { targets: [{ thing: 1, at: 'point_lr' }, { thing: 2, at: 'point_lr' }] } } };
	const places = shownThingPlaces(answer as never, new Map([[3, 'center']]), true, '（移した）', { things: [1, 3], note: '手で動かした' });
	assert.equal(places.get(1), '手で動かした');
	assert.match(places.get(2)!, /黄金分割/);
	assert.match(places.get(3)!, /（移した）$/, 'the layout was changed after the move by hand');
});

test('the lineage is read where it tells more than the work', () => {
	const own = { lineage_node_id: 'b', lineage_parent_node_id: 'a', derivation_kind: 'ddl_edit', input: '松', description_locked: true };
	assert.equal(asksItsLineage(own), true, 'its things may have been moved before');
	for (const work of [{ ...own, description_locked: false }, { ...own, lineage_parent_node_id: null }, { ...own, input: '' }, null]) assert.equal(asksItsLineage(work), false);
});

type SharedStart = { node_id?: string; parent_node_id?: string; derivation_kind?: string; metadata?: unknown; picture?: boolean; written?: boolean };
type SharedNode = SharedStart & { node_id: string; history_id?: string; deleted?: boolean; description_locked?: boolean };

test('the core answers the same cases', () => {
	const { cases } = JSON.parse(readFileSync(new URL('../../../../../core/crates/inku-pipeline/tests/fixtures/held-by.json', import.meta.url), 'utf8')) as {
		cases: { id: string; request: { start: SharedStart; nodes?: SharedNode[]; ancestor_history_id?: string }; result: { held_by: string; things: number[] } }[];
	};
	assert.ok(cases.length > 0);
	const says = ({ picture, written }: SharedStart) => ({
		...(picture === undefined ? {} : { image_ddl: picture ? {} : null }), ...(written === undefined ? {} : { input: written ? '' : '松' })
	});
	for (const { id, request: { start, nodes = [], ancestor_history_id: ancestor }, result } of cases) {
		const graph = {
			focus_node_id: start.node_id ?? '',
			nodes: nodes.map((node, at) => ({
				id: node.node_id, state: node.deleted ? 'tombstone' : 'active', at,
				redacted: node.history_id ? null : node.deleted ? 'deleted' : 'not_permitted',
				history: node.history_id ? { id: node.history_id, description_locked: node.description_locked, ...says(node) } : null
			})),
			edges: nodes.filter((node) => node.parent_node_id).map((node, index) => ({
				id: `e${index}`, parent_node_id: node.parent_node_id, child_node_id: node.node_id, derivation_kind: node.derivation_kind, metadata: node.metadata
			}))
		} as unknown as LineageGraph;
		const work = { lineage_node_id: start.node_id, lineage_parent_node_id: start.parent_node_id, derivation_kind: start.derivation_kind,
			derivation_metadata: start.metadata, ...says(start) };
		assert.equal(heldBy(work, nodes.length ? graph : null), result.held_by, id);
		const things = ancestor ? [...thingsMovedByHand(work, nodes.length ? graph : null, ancestor)] : [];
		assert.deepEqual(things.sort((a, b) => a - b), result.things, id);
	}
});
