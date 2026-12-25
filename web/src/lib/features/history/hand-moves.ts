// What a work's lineage tells of the things moved by hand in its picture
// (2026-12-25). The edge to the parent keeps each move -- the Web's "Move a
// thing", or the phones' grab -- as `moves: [{titles, things, dx, dy}]`: the
// names and the composition record's numbers of the things that moved whole,
// and how far, as fractions of the paper (down is positive).

import type { LangPack } from '../../i18n/types.ts';
import type { LineageGraph, LineageNode } from './types.ts';

export type HandMove = { titles: string[]; things: number[]; dx: number; dy: number };

type Edge = { derivation_kind?: string | null; metadata?: unknown };

/** The moves by hand an edge records. A layout change's own `moves` (layer, from, to) are another thing. */
export function handMoves(edge: Edge): HandMove[] {
	const moves = edge.derivation_kind === 'layout_change' ? (edge.metadata as { moves?: unknown } | null | undefined)?.moves : null;
	if (!Array.isArray(moves)) return [];
	return moves.flatMap((move) => {
		if (!move || typeof move !== 'object' || !Number.isFinite(move.dx) || !Number.isFinite(move.dy)) return [];
		const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);
		return [{
			titles: list(move.titles).filter((title): title is string => typeof title === 'string' && !!title),
			things: list(move.things).filter((thing): thing is number => Number.isInteger(thing)),
			dx: move.dx, dy: move.dy
		}];
	});
}

/** The core keeps four decimals; less than that is no move. */
const LEAST = 0.00005;
/** Two directions are named when the shorter one is at least this much of the longer. */
const BOTH = 0.5;

function direction(dx: number, dy: number, isJapanese: boolean): string | null {
	const [x, y] = [Math.abs(dx), Math.abs(dy)];
	if (x < LEAST && y < LEAST) return null;
	const across = x >= y * BOTH ? (dx < 0 ? 'left' : 'right') : null;
	const along = y >= x * BOTH ? (dy < 0 ? 'up' : 'down') : null;
	if (isJapanese) return `${across ? { left: '左', right: '右' }[across] : ''}${along ? { up: '上', down: '下' }[along] : ''}へ`;
	if (!across) return along;
	return `to the ${along ? { up: 'upper ', down: 'lower ' }[along] : ''}${across}`;
}

/** "椿を右へ" or "椿 ほか 2 つ": what moved, each thing's moves put together. A work whose things have no names says only where to. */
export function handMovesText(moves: readonly HandMove[], isJapanese: boolean): string | null {
	const named = new Map<string, { dx: number; dy: number }>();
	for (const { titles, dx, dy } of moves) {
		for (const title of titles) {
			const way = named.get(title) ?? { dx: 0, dy: 0 };
			named.set(title, { dx: way.dx + dx, dy: way.dy + dy });
		}
	}
	const moved = [...named].flatMap(([title, way]) => {
		const to = direction(way.dx, way.dy, isJapanese);
		return to ? [{ title, to }] : [];
	});
	if (moved.length > 1) return isJapanese ? `${moved[0].title} ほか ${moved.length - 1} つ` : `${moved[0].title} and ${moved.length - 1} more`;
	if (moved.length) return isJapanese ? `${moved[0].title}を${moved[0].to}` : `${moved[0].title}: ${moved[0].to}`;
	if (named.size) return null;
	const ways = new Set(moves.map(({ dx, dy }) => direction(dx, dy, isJapanese)).filter((to) => to !== null));
	return ways.size ? [...ways].join(isJapanese ? '・' : ', ') : null;
}

type Work = {
	lineage_node_id?: string | null;
	lineage_parent_node_id?: string | null;
	derivation_kind?: string | null;
	derivation_metadata?: unknown;
	description_locked?: boolean;
	composition_inherited?: unknown;
};

type Step = Edge & { parent: LineageNode | undefined };

/** The edges from a work up to its origin. The work's own is known without the lineage; the rest are read from it. */
function* edgesAbove(work: Work, graph: LineageGraph | null): Generator<Step> {
	const edges = new Map(graph?.edges.map((edge) => [edge.child_node_id, edge]));
	const nodes = new Map(graph?.nodes.map((node) => [node.id, node]));
	const seen = new Set<string>();
	const own = work.lineage_parent_node_id
		? { parent_node_id: work.lineage_parent_node_id, derivation_kind: work.derivation_kind, metadata: work.derivation_metadata }
		: undefined;
	let edge = edges.get(work.lineage_node_id ?? '') ?? own;
	while (edge && !seen.has(edge.parent_node_id)) {
		seen.add(edge.parent_node_id);
		yield { derivation_kind: edge.derivation_kind, metadata: edge.metadata, parent: nodes.get(edge.parent_node_id) };
		edge = edges.get(edge.parent_node_id);
	}
}

/** Why a held work's description is held: its things were moved by hand, its instructions were edited, or the lineage read so far does not say which. */
export type HeldBy = 'moved' | 'edited' | 'either';

export function heldBy(work: Work | null | undefined, graph: LineageGraph | null): HeldBy {
	for (const step of work ? edgesAbove(work, graph) : []) {
		if (handMoves(step).length) return 'moved';
		if (step.derivation_kind === 'ddl_edit') return 'edited';
		if (!step.parent || step.parent.redacted === 'not_permitted') return 'either';
		// Held although its parent is not: by its own instructions.
		if (step.parent.history && !step.parent.history.description_locked) return 'edited';
	}
	return 'edited';
}

/** The words that say a description is held, by the reason. */
export function heldWords(strings: LangPack, by: HeldBy): { mark: string; reason: string; note: string; fork: string } {
	return by === 'edited' ? {
		mark: strings.descriptionLockedMark, reason: strings.descriptionLockedReason,
		note: strings.pipelineDescriptionLocked, fork: strings.tooltipForkDescription
	} : strings.descriptionHeldBy(by);
}

/** The things moved by hand since the ancestor whose composition the work shows. */
export function thingsMovedByHand(work: Work | null | undefined, graph: LineageGraph | null, ancestorHistoryId: string): Set<number> {
	const things = new Set<number>();
	for (const step of work ? edgesAbove(work, graph) : []) {
		for (const move of handMoves(step)) for (const thing of move.things) things.add(thing);
		if (step.parent?.history?.id === ancestorHistoryId) break;
	}
	return things;
}

/** Whether only the lineage tells why a work is held, or which things were moved in it before. */
export function asksItsLineage(work: Work | null | undefined): boolean {
	if (!work?.description_locked) return false;
	const via = (work.composition_inherited as { via?: unknown } | null | undefined)?.via;
	return heldBy(work, null) === 'either' || (Array.isArray(via) && via.slice(1).includes('layout_change'));
}
