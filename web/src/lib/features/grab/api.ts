import type { ApiFetch } from '../../transport/api-fetch.ts';
import type { HistoryItem } from '../../historyManagerState.svelte.ts';
import type { GrabMove, GrabPoint, GrabUnit } from './moves.ts';

/** What the band says when something does not go through. `failed` carries what the other screens say in words. */
export type GrabNotice =
	| { kind: 'nothingHere' | 'nothingToMove' | 'fitted' | 'tooOld' | 'unrecorded' | 'cannotPlace' | 'alreadyThere' | 'full' | 'busy' | 'keptInTrash' | 'gone' }
	| { kind: 'failed'; detail: unknown; status: number };

export class GrabRefused extends Error {
	readonly notice: GrabNotice;
	readonly code: string | null;
	constructor(notice: GrabNotice, code: string | null) {
		super(notice.kind);
		this.notice = notice;
		this.code = code;
	}
}

export type GrabAnswer = {
	moves: GrabMove[];
	units: GrabUnit[];
	picked: number | null;
	layers: { below: string | null; held: string | null; above: string | null } | null;
	svg: string | null;
};

/** A place is allowed for the last move alone; `about` names the thing's own lines, whose middle goes there. */
export type SentMove = GrabMove | { lines: number[]; at: string; about: number[] };
export type GrabQuestion = {
	moves?: readonly SentMove[];
	point?: GrabPoint;
	reach?: number;
	draw?: 'whole' | { layers: number[] };
};

const PLACED = new Set(['no_numeric_place', 'undrawable', 'unknown_place']);
/** What the drawing of a saved work is refused with by name, when it does not come as a refused move. */
const UNREADABLE = new Set(['unknown_color_catalog', 'unknown_canvas_format', 'linked_history_context_unavailable', 'binding_unavailable', 'no_ddl', 'no_seed', 'trashed']);

/** The reason in the page's own words. The Server's sentence is for its records. */
export function noticeOf(status: number, detail: unknown, keeping = false): GrabNotice {
	const { code, reason } = (detail && typeof detail === 'object' ? detail : {}) as { code?: unknown; reason?: unknown };
	if (keeping && status === 404) return { kind: 'gone' };
	if (code === 'grab_refused') {
		if (reason === 'saved_trashed') return { kind: 'keptInTrash' };
		if (reason === 'fitted') return { kind: 'fitted' };
		if (reason === 'old_score') return { kind: 'tooOld' };
		if (reason === 'unchanged') return { kind: 'alreadyThere' };
		return { kind: PLACED.has(String(reason)) ? 'cannotPlace' : 'unrecorded' };
	}
	if (code === 'old_score') return { kind: 'tooOld' };
	if (code === 'render_capacity_full') return { kind: 'busy' };
	if (UNREADABLE.has(String(code))) return { kind: 'unrecorded' };
	// Another's work, or one deleted elsewhere, and a question this page put wrongly.
	if (status === 404 || (status === 422 && typeof code !== 'string')) return { kind: 'unrecorded' };
	return { kind: 'failed', detail, status };
}

/** Nothing was heard, or only from a gateway in between: what was asked may still have been done. */
export function isUnheard(notice: GrabNotice): boolean {
	return notice.kind === 'failed' && (notice.status === 0
		|| (notice.status >= 502 && typeof (notice.detail as { code?: unknown } | null | undefined)?.code !== 'string'));
}

async function refusal(response: Response, keeping = false): Promise<GrabRefused> {
	const body = await response.json().catch(() => null) as { detail?: unknown } | null;
	const code = (body?.detail as { code?: unknown } | null | undefined)?.code;
	return new GrabRefused(noticeOf(response.status, body?.detail, keeping), typeof code === 'string' ? code : null);
}

const path = (workId: string): string => `/api/history/${encodeURIComponent(workId)}/grab`;

/** Asks about a work with moves laid over it. Nothing is saved. A Server out of
 *  drawing slots is asked again by `apiFetch`, a few times. */
export async function askGrab(apiFetch: ApiFetch, workId: string, question: GrabQuestion, signal?: AbortSignal): Promise<GrabAnswer> {
	const { point, ...rest } = question;
	const response = await apiFetch(path(workId), {
		method: 'POST', headers: { 'Content-Type': 'application/json' }, signal,
		body: JSON.stringify({ ...rest, ...(point ? { point: [point.x, point.y] } : {}) }),
	});
	if (!response.ok) throw await refusal(response);
	return await response.json() as GrabAnswer;
}

export async function saveGrab(apiFetch: ApiFetch, workId: string, moves: readonly GrabMove[], key: string, signal?: AbortSignal): Promise<HistoryItem> {
	const response = await apiFetch(`${path(workId)}/save`, {
		method: 'POST', headers: { 'Content-Type': 'application/json', 'Idempotency-Key': key }, signal,
		body: JSON.stringify({ moves }),
	});
	if (!response.ok) throw await refusal(response, true);
	return await response.json() as HistoryItem;
}
