import type { CompletionRangeWork } from './completion-range-states';
import type { LangPack } from '../../i18n/types';
import type { ApiFetch } from '../../transport/api-fetch';

export type Span = { utf16_start: number; utf16_end: number };
export type Mark = {
	shape: 'cross' | 'frame' | 'line' | 'turn' | 'polyline';
	points?: [number, number][];
	x: number;
	y: number;
	x2: number;
	y2: number;
	cx: number;
	cy: number;
	width: number;
	height: number;
};
export type Placement = {
	index: number;
	span: Span;
	words_span: Span;
	quoted: boolean;
	fold_from: number | null;
	label: string;
	words: string;
	state: 'placed' | 'numbers_changed' | 'words_changed' | 'unplaced' | 'unrecorded';
	flags: ('law_fitted' | 'off_law' | 'reference_moved')[];
	overlay: Mark | null;
	previous: Mark | null;
};
export function placementLabels(p: Placement, t: LangPack) {
	const flags = { law_fitted: t.placementFitted, off_law: t.placementOff, reference_moved: t.placementReference };
	const state = {
		placed: '',
		unrecorded: '',
		unplaced: t.placementEmpty,
		numbers_changed: t.placementMoved,
		words_changed: t.ddlCompletionWordsTag
	};
	return [state[p.state], ...p.flags.map((f) => flags[f])].filter(Boolean);
}
export type PlacementAction = 'bind' | 'refit' | 'again';
// Until A3 retires, unquoted names and their hint belong to the range editor.
// A turn has an overlay but is never a placement word.
export function placementHintCount(answer: { pending: number; placements: Placement[] }) {
	if (!Number.isInteger(answer.pending) || answer.pending < 0 || answer.pending > answer.placements.length ||
		(answer.pending > 0 && !answer.placements.some(p => p.quoted)))
		throw new Error('invalid placement count');
	return answer.pending;
}
export function tagAction(label: string, t: LangPack): PlacementAction | undefined {
	if (label === t.placementMoved) return 'bind';
	if (label === t.placementOff) return 'refit';
	if (label === t.placementReference) return 'again';
}
// A new editor has source but no saved work. Core still supplies its word and fold spans.
export function placementStateBody(source: string, work: CompletionRangeWork | null, draft?: string | null) {
	if (!source) return null;
	return work ? { ...work, source, placement_draft: draft } : { source };
}

export async function placementRequest(fetch: ApiFetch, path: string, body: object, signal?: AbortSignal) {
	const response = await fetch('/api/pipeline/' + path, {
		method: 'POST',
		headers: { 'Content-Type': 'application/json' },
		body: JSON.stringify(body),
		signal
	});
	if (!response.ok) throw new Error('placement');
	const data = await response.json();
	if (data.error) throw new Error('placement');
	return data;
}

// Share the in-flight check and its successful result for this editor revision.
export function placementCheck(check: () => Promise<boolean>) {
	let request: Promise<boolean> | undefined;
	return () => request ??= check().then((ok) => {
		if (!ok) request = undefined;
		return ok;
	});
}
