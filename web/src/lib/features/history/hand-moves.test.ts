// Run with: npm run test:unit  (node:test, no test dependency)
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { derivationText } from '../../derivation.ts';
import { shownThingPlaces } from '../composition-record/record.ts';
import { asksItsLineage, handMoves, handMovesText, heldBy, thingsMovedByHand } from './hand-moves.ts';
import type { LineageGraph, LineageNode } from './types.ts';

const move = (titles: string[], dx: number, dy: number, things: number[] = []) => ({ titles, things, dx, dy });
const text = (...moves: ReturnType<typeof move>[]) => ['ja', 'en'].map((lang) => handMovesText(moves, lang === 'ja'));

test('a layout change names what was moved by hand and where to', () => {
	assert.deepEqual(text(move(['椿'], 0.2, 0.05)), ['椿を右へ', '椿: to the right']);
	assert.deepEqual(text(move(['椿'], -0.02, -0.3)), ['椿を上へ', '椿: up']);
	assert.deepEqual(text(move(['椿'], 0.2, -0.15)), ['椿を右上へ', '椿: to the upper right']);
	assert.deepEqual(text(move(['椿', '影'], 0.2, 0), move(['月'], 0, 0.1)), ['椿 ほか 2 つ', '椿 and 2 more']);
	// The same thing's moves are one; a thing back where it was did not move.
	assert.deepEqual(text(move(['椿'], 0.3, 0), move(['月'], 0, 0.1), move(['椿'], -0.3, 0)), ['月を下へ', '月: down']);
	assert.deepEqual(text(move(['椿'], 0.3, 0), move(['椿'], -0.3, 0)), [null, null]);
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

test('why a description is held is the nearest reason up its lineage', () => {
	const moved: [string, unknown] = ['layout_change', [move(['椿'], 0.2, 0, [1])]];
	const held = (...edges: [string, unknown?][]) => { const graph = line(...edges); return [heldBy(shown(graph), null), heldBy(shown(graph), graph)]; };
	assert.deepEqual(held(moved), ['moved', 'moved'], 'the work\'s own edge is enough');
	assert.deepEqual(held(['ddl_edit']), ['edited', 'edited']);
	assert.deepEqual(held(moved, ['tool_change'], ['color_arrangement_change']), ['either', 'moved']);
	assert.deepEqual(held(['ddl_edit'], ['tool_change']), ['either', 'edited']);
	assert.deepEqual(held(moved, ['ddl_edit'], ['tool_change']), ['either', 'edited']);
	assert.deepEqual(held(['layout_change']), ['either', 'edited'], 'a held work under one that is not is held by its own instructions');
	assert.equal(heldBy({ description_locked: true }, null), 'edited', 'a work written from an image has no parent');
	// A work deleted for good stays in the lineage without its history; one of somebody else's may hide what is above it.
	const deleted = line(moved, ['tool_change']);
	for (const node of deleted.nodes.slice(0, 2)) Object.assign(node, { state: 'tombstone', redacted: 'deleted', history: null });
	assert.equal(heldBy(shown(deleted), deleted), 'moved');
	const hidden = line(['tool_change'], ['tool_change']);
	Object.assign(hidden.nodes[1], { redacted: 'not_permitted', history: null });
	assert.equal(heldBy(shown(hidden), hidden), 'either');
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

test('the lineage is read only when the work\'s own edge does not tell', () => {
	const own = (kind: string, moves?: unknown, via?: string[]) => ({ lineage_node_id: 'b', lineage_parent_node_id: 'a', derivation_kind: kind,
		derivation_metadata: { moves }, description_locked: true, composition_inherited: via && { via } });
	const moves = [move(['椿'], 0.2, 0, [1])];
	assert.equal(asksItsLineage(own('layout_change', moves, ['layout_change'])), false);
	assert.equal(asksItsLineage(own('layout_change', moves, ['layout_change', 'tool_change', 'layout_change'])), true);
	assert.equal(asksItsLineage(own('tool_change')), true);
	assert.equal(asksItsLineage(own('ddl_edit')), false);
	assert.equal(asksItsLineage({ ...own('tool_change'), description_locked: false }), false);
	assert.equal(asksItsLineage(null), false);
});
