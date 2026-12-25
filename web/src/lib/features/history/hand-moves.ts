// What a work's lineage tells of the things moved by hand in its picture
// (2026-12-25). The edge to the parent keeps each move -- the Web's "Move a
// thing", or the phones' grab -- as `moves: [{titles, things, dx, dy}]`: the
// names and the composition record's numbers of the things that moved whole,
// and how far, as fractions of the paper (down is positive).

import type { LangPack } from '../../i18n/types.ts';
import type { LineageGraph, LineageNode } from './types.ts';

/** `named`: each title with what tells its thing from another of the same title. */
export type HandMove = { named: { title: string; key: string }[]; things: number[]; dx: number; dy: number };

type Edge = { derivation_kind?: string | null; metadata?: unknown };

/** What an edge records as moved by hand, by the Server's rule. A layout change's own `moves` (layer, from, to) are another thing. */
function recorded(edge: Edge): Record<string, unknown>[] {
	const moves = edge.derivation_kind === 'layout_change' ? (edge.metadata as { moves?: unknown } | null | undefined)?.moves : null;
	return Array.isArray(moves) ? moves.filter((move) => !!move && typeof move === 'object' && 'dx' in move && 'dy' in move) : [];
}

/** The moves by hand an edge records, those whose amount can be read. */
export function handMoves(edge: Edge): HandMove[] {
	return recorded(edge).flatMap(({ titles, things, dx, dy }) => {
		if (typeof dx !== 'number' || typeof dy !== 'number' || !Number.isFinite(dx) || !Number.isFinite(dy)) return [];
		const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);
		const [names, numbers] = [list(titles), list(things)];
		const seen = new Map<string, number>();
		return [{
			named: names.flatMap((title, index) => {
				if (typeof title !== 'string' || !title) return [];
				const again = seen.get(title) ?? 0;
				seen.set(title, again + 1);
				const thing = names.length === numbers.length ? numbers[index] : null;
				return [{ title, key: Number.isInteger(thing) ? String(thing) : `${title} ${again}` }];
			}),
			things: numbers.filter((thing): thing is number => Number.isInteger(thing)),
			dx, dy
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

/** A name cut to fit a line. */
const NAME = 16;
export const cut = (title: string): string => { const letters = [...title.trim()]; return letters.length > NAME ? `${letters.slice(0, NAME).join('')}…` : letters.join(''); };

/** "椿を右へ" or "椿 ほか 2 つ": what moved, each thing's moves put together. A work whose things have no names says only where to. */
export function handMovesText(moves: readonly HandMove[], isJapanese: boolean, whole = false): string | null {
	const ways = new Map<string, { title: string; dx: number; dy: number }>();
	for (const { named, dx, dy } of moves) {
		for (const { title, key } of named) {
			const way = ways.get(key) ?? { title, dx: 0, dy: 0 };
			ways.set(key, { title, dx: way.dx + dx, dy: way.dy + dy });
		}
	}
	const moved = [...ways.values()].flatMap(({ title, dx, dy }) => {
		const to = direction(dx, dy, isJapanese);
		return to ? [{ title: whole ? title : cut(title), to }] : [];
	});
	if (moved.length > 1) return isJapanese ? `${moved[0].title} ほか ${moved.length - 1} つ` : `${moved[0].title} and ${moved.length - 1} more`;
	if (moved.length) return isJapanese ? `${moved[0].title}を${moved[0].to}` : `${moved[0].title}: ${moved[0].to}`;
	const nameless = new Set(moves.filter(({ named }) => !named.length).map(({ dx, dy }) => direction(dx, dy, isJapanese)).filter((to) => to !== null));
	return nameless.size ? [...nameless].join(isJapanese ? '・' : ', ') : null;
}

type Work = {
	lineage_node_id?: string | null;
	lineage_parent_node_id?: string | null;
	derivation_kind?: string | null;
	derivation_metadata?: unknown;
	description_locked?: boolean;
	input?: string | null;
	source_text?: string | null;
	image_ddl?: unknown;
	image_provenance?: string | null;
};

/** The kinds that draw from the description again: what is above them does not hold the work (the core's `reads_description`). */
const READS_THE_DESCRIPTION = new Set(['reinterpretation', 'description_edit', 'sketch_grain_change', 'model_comparison',
	'language_comparison', 'canvas_aspect_change', 'composition_form_change']);

type Step = Edge & { parent: LineageNode | undefined };

/** The edges that keep the instructions, from a work up. The work's own is known without the lineage; the rest are read from it. */
function* edgesAbove(work: Work, graph: LineageGraph | null): Generator<Step> {
	const edges = new Map(graph?.edges.map((edge) => [edge.child_node_id, edge]));
	const nodes = new Map(graph?.nodes.map((node) => [node.id, node]));
	const seen = new Set<string>();
	const own = work.lineage_parent_node_id
		? { parent_node_id: work.lineage_parent_node_id, derivation_kind: work.derivation_kind, metadata: work.derivation_metadata }
		: undefined;
	let edge = edges.get(work.lineage_node_id ?? '') ?? own;
	while (edge && !seen.has(edge.parent_node_id) && !READS_THE_DESCRIPTION.has(edge.derivation_kind ?? '')) {
		seen.add(edge.parent_node_id);
		yield { derivation_kind: edge.derivation_kind, metadata: edge.metadata, parent: nodes.get(edge.parent_node_id) };
		edge = edges.get(edge.parent_node_id);
	}
}

/** Why a held work's description is held. `either`: what is known does not say whether its instructions were edited or its things moved. */
export type HeldBy = 'moved' | 'edited' | 'both' | 'either' | 'picture' | 'written';

export function heldBy(work: Work | null | undefined, graph: LineageGraph | null): HeldBy {
	if (!work) return 'either';
	const subject: Work = { ...graph?.nodes.find((node) => node.id === work.lineage_node_id)?.history, ...work };
	if (subject.image_ddl || subject.image_provenance != null) return 'picture';
	if (typeof subject.input === 'string' && !(subject.source_text || subject.input).trim()) return 'written';
	let moved = false, edited = false, gone = false, passed = false;
	for (const { derivation_kind: kind, metadata, parent } of edgesAbove(subject, graph)) {
		// Between a deleted work and its parent, the lineage does not tell a redraw from another reading.
		if (gone && kind === 'replay') break;
		const here = recorded({ derivation_kind: kind, metadata }).length ? 'moved' : kind === 'ddl_edit' ? 'edited' : null;
		moved ||= here === 'moved';
		edited ||= here === 'edited';
		if (parent?.history?.description_locked === false) {
			// Held although its parent is not: by its own instructions, or by those of a deleted work on the way.
			if (!here && !passed) edited = true;
			break;
		}
		if (!parent || (!parent.history && parent.redacted !== 'deleted')) break;
		gone = !parent.history;
		passed ||= gone;
		// What the work was held by when its parent was deleted for good, kept on its edge.
		if (gone && (metadata as { description_locked?: unknown } | null | undefined)?.description_locked === false) break;
	}
	return moved ? (edited ? 'both' : 'moved') : edited ? 'edited' : 'either';
}

/** The words that say a description is held, by the reason. `mark` stands beside "description", `badge` alone. */
export function heldWords(strings: LangPack, by: HeldBy): { mark: string; badge: string; reason: string; note: string; fork: string } {
	if (by === 'edited') return {
		mark: strings.descriptionLockedMark, badge: strings.descriptionLockedMark, reason: strings.descriptionLockedReason,
		note: strings.pipelineDescriptionLocked, fork: strings.tooltipForkDescription
	};
	const words = strings.descriptionHeldBy(by);
	return { ...words, badge: by === 'either' || by === 'both' ? strings.descriptionLockedShort : words.mark };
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

/** Whether the lineage tells more of why a work is held, or of what was moved in it before, than the work itself. */
export function asksItsLineage(work: Work | null | undefined): boolean {
	return !!work?.description_locked && !!work.lineage_parent_node_id && !['picture', 'written'].includes(heldBy(work, null));
}
