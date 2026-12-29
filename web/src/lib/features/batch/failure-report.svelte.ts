// The failure report of the last batch run, kept across reloads so the user can
// still read it after closing the tab.  It holds the whole description, so each
// account has its own and only that account reads it.  Key, caps, compaction, parser and state
// stay together -- see features/color-catalog/settings.svelte.ts for why.
import { registerPersistedSetting } from '$lib/features/persisted-settings';
import type { BatchRunConditions } from './resume.ts';

/** Up to v2.15.659 every account on the browser shared this one key. */
const UNOWNED_KEY = 'inku-batch-failure-report';
const keyOf = (owner: string) => `${UNOWNED_KEY}:${encodeURIComponent(owner)}`;
const BATCH_FAILURE_REPORT_MAX_ITEMS = 100;
const BATCH_FAILURE_REPORT_MAX_TEXT = 300;

export type BatchFailure = {
	line: number;
	input: string;
	message: string;
};

export type BatchFailureReport = {
	success: number;
	total: number;
	failures: BatchFailure[];
	/** The source is fetched by run ID. Old reports can still have it inline. */
	retry?: {
		prompt?: string;
		runId: string;
		conditions: BatchRunConditions;
		failedLines: number[];
		pendingLines: number[];
	};
};

function compact(report: BatchFailureReport): BatchFailureReport {
	return {
		success: report.success,
		total: report.total,
		failures: report.failures.slice(0, BATCH_FAILURE_REPORT_MAX_ITEMS).map((failure) => ({
			line: failure.line,
			input: failure.input.slice(0, BATCH_FAILURE_REPORT_MAX_TEXT),
			message: failure.message.slice(0, BATCH_FAILURE_REPORT_MAX_TEXT),
		})),
		...(report.retry ? { retry: report.retry } : {}),
	};
}

class BatchFailureReportStore {
	report = $state<BatchFailureReport | null>(null);
	private owner: string | null = null;

	/** Whose report this is. Signed out, there is none on the page and none is written. */
	setOwner = (owner: string | null) => {
		if (this.owner === owner) return;
		this.owner = owner;
		this.set(this.read());
	};

	set = (report: BatchFailureReport | null) => {
		const compactReport = report ? compact(report) : null;
		this.report = this.owner === null ? null : compactReport;
		if (this.owner === null) return;
		const key = keyOf(this.owner);
		try {
			if (compactReport) localStorage.setItem(key, JSON.stringify(compactReport));
			else localStorage.removeItem(key);
		} catch {
			try { localStorage.removeItem(key); } catch {
				/* nothing left to do: the stored report may be stale */
			}
		}
	};

	// The shared report says nothing of whose it is, so nobody is shown it. The
	// works and the run's record are in the database; this was only a copy.
	load = () => {
		try { localStorage.removeItem(UNOWNED_KEY); } catch {
			/* private mode: nothing was stored either */
		}
	};

	private read = (): BatchFailureReport | null => {
		if (this.owner === null) return null;
		try {
			const raw = localStorage.getItem(keyOf(this.owner));
			if (!raw) return null;
			const report = JSON.parse(raw) as Partial<BatchFailureReport>;
			if (
				typeof report.success !== 'number' ||
				typeof report.total !== 'number' ||
				!Array.isArray(report.failures)
			) return null;
			const failures = report.failures
				.filter((failure): failure is BatchFailure =>
					typeof failure?.line === 'number' &&
					typeof failure.input === 'string' &&
					typeof failure.message === 'string'
				);
			if (failures.length === 0) return null;
			// Older reports have only compact display text. Do not mistake that
			// truncated text for a complete description when retrying a work.
			const retry = report.retry;
			const validRetry = retry && (retry.prompt === undefined || typeof retry.prompt === 'string') && typeof retry.runId === 'string'
				&& retry.conditions && typeof retry.conditions === 'object'
				&& (['stage1Model', 'stage2Model', 'catalogId', 'catalogMode', 'sketchGrain', 'canvasAspectId'] as const)
					.every((key) => retry.conditions[key] === null || typeof retry.conditions[key] === 'string')
				&& (retry.conditions.placement == null || retry.conditions.placement === 'words' || retry.conditions.placement === 'numbers')
				&& (retry.conditions.wild === null || typeof retry.conditions.wild === 'boolean')
				&& Array.isArray(retry.failedLines) && retry.failedLines.every((line) => Number.isInteger(line) && line > 0)
				&& Array.isArray(retry.pendingLines) && retry.pendingLines.every((line) => Number.isInteger(line) && line > 0)
				&& retry.failedLines.every((line) => retry.pendingLines.includes(line));
			return compact({ success: report.success, total: report.total, failures,
				...(validRetry ? { retry } : {}) });
		} catch {
			return null;
		}
	};
}

export const batchFailureReportStore = new BatchFailureReportStore();

// Its report is read when the owner is known; start-up drops the shared one.
registerPersistedSetting({ id: 'batch-failure-report', load: batchFailureReportStore.load });
