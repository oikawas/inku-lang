import type { ApiFetch } from '../../transport/api-fetch.ts';
import type { BatchRunConditions } from './resume.ts';
import { t } from '../../i18n/index.svelte.ts';

export type BatchLeaseRecord = {
	run_id: string; kind: 'web' | 'cli' | 'image'; total: number; completed: number;
	state: 'running' | 'uncertain' | 'lease_expired' | 'interrupted' | 'stopped' | 'completed' | 'finished_with_failures';
	prompt?: string; conditions: BatchRunConditions; updated_at: number;
	source?: 'box' | 'file'; filename?: string | null; characters?: number;
};

export async function readBatchPlan(apiFetch: ApiFetch, runId: string): Promise<BatchLeaseRecord & { prompt: string }> {
	const response = await apiFetch(`/api/pipeline/batches/${encodeURIComponent(runId)}`, { cache: 'no-store' });
	if (!response.ok) throw new Error(t().batchOriginalUnavailable);
	const record = await response.json() as BatchLeaseRecord;
	if (record.run_id !== runId || typeof record.prompt !== 'string') throw new Error(t().batchOriginalUnavailable);
	return { ...record, prompt: record.prompt };
}

export class BatchLeaseError extends Error {
	readonly status: number;

	constructor(status: number) {
		super(`Batch heartbeat: HTTP ${status}`);
		this.status = status;
	}
}

/** A lease fences a resumed client against late heartbeats from an older one. */
export async function startBatchLease(apiFetch: ApiFetch, runId: string, prompt: string,
	conditions: BatchRunConditions | Record<string, unknown>, total: number, completed: () => number, lost: () => void,
	kind: 'web' | 'image' = 'web', file?: { source: 'file'; filename: string }): Promise<{
	lease: string;
	refresh: () => Promise<void>;
	finish: (state: 'completed' | 'stopped' | 'interrupted' | 'finished_with_failures') => Promise<void>;
} | null> {
	const response = await apiFetch('/api/pipeline/batches', { method: 'POST', headers: { 'Content-Type': 'application/json' },
		body: JSON.stringify({ run_id: runId, kind, prompt, conditions, total, ...file }) });
	if (response.status === 404) return null; // Older Server, whose history-based resume remains available.
	if (!response.ok) {
		const error = t();
		if (response.status === 413) throw new Error(error.batchBodyTooLarge);
		const data = await response.json().catch(() => null);
		const detail = data?.detail;
		if (detail?.code === 'batch_text_too_long') throw new Error(file
			? error.batchFileCharacters(detail.actual, detail.limit) : error.batchBoxTooLong(detail.actual, detail.limit));
		if (detail?.code === 'batch_too_many_works') throw new Error(error.batchFileWorks(detail.actual, detail.limit));
		if (detail?.code === 'batch_line_too_long') throw new Error(error.batchFileLine(detail.actual, detail.limit, detail.line));
		throw new Error(error.batchRegistrationFailed(response.status));
	}
	const data = await response.json() as { lease?: unknown };
	if (typeof data.lease !== 'string') throw new Error('Batch lease response is invalid');
	const lease = data.lease;
	let ended = false;
	let pending = false;
	const update = async (state: 'running' | 'completed' | 'stopped' | 'interrupted' | 'finished_with_failures') => {
		const result = await apiFetch(`/api/pipeline/batches/${encodeURIComponent(runId)}/heartbeat`, {
			method: 'POST', headers: { 'Content-Type': 'application/json' },
			body: JSON.stringify({ lease, state, completed: completed() })
		});
		if (result.status === 409 && !ended) lost();
		if (!result.ok) throw new BatchLeaseError(result.status);
	};
	const timer = setInterval(() => {
		if (ended || pending) return;
		pending = true;
		void update('running').catch(() => undefined).finally(() => { pending = false; });
	}, 15_000);
	return { lease, refresh: () => update('running'), finish: async (state) => {
		ended = true;
		clearInterval(timer);
		await update(state);
	} };
}
