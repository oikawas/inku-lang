import {
	PipelineApi,
	PipelineApiError,
	type PipelineOptions,
	type PipelineView,
} from './api';
import { isConnectionFailure } from '../../transport/connection-failure';
import { serverAnswered, StopNotDelivered } from './stop-notice.ts';

type ViewObserver = (view: PipelineView | null) => void;
type Pause = (milliseconds: number) => Promise<void>;
type RunningView = {
	view: PipelineView | null;
	stopped: boolean;
	/** A stop pressed before the run's first view, waiting for it. */
	stopping?: { answer: Promise<void>; settle: (failure?: unknown) => void };
};

export function nextPollDelay(delay: number, previous: string | undefined, current: string | undefined): number {
	return current === previous ? Math.min(2000, delay * 2) : 250;
}

/** The process words go only with a new work without a parent. A request
 *  under a parent leaves them out, so the Server carries the parent's record
 *  to the child (P9, 2026-12-06). */
export function withoutKotei(options: PipelineOptions): PipelineOptions {
	const rest = { ...options };
	delete rest.kotei;
	return rest;
}

/** The options of a start: a start that names a lineage parent is a child too. */
export function newWorkOptions(options: PipelineOptions): PipelineOptions {
	return options.lineage_parent_node_id ? withoutKotei(options) : options;
}

// A persisted refusal must not become another automatic perform request.
function throwRefusal(view: PipelineView): void {
	if (view.current_render_refusal) {
		throw new PipelineApiError(
			view.current_render_refusal.code === 'svg_limit_binding_unavailable' ? 503 : 422,
			view.current_render_refusal,
		);
	}
}

/**
 * Own one browser tab's view of a server-owned pipeline execution.
 *
 * The server snapshot and its revision remain authoritative. The controller
 * only polls saved state, forwards author commands, and asks for performance
 * once a completed delivery is ready. It never retries provider effects.
 */
export class PipelineController {
	private view: PipelineView | null = null;
	private legacyHistoryId: string | null = null;
	private linkedHistoryId: string | null = null;
	private historySelection: Promise<boolean> | null = null;
	private requestOrdinal = 0;
	private running: RunningView | null = null;
	private lastRunFollowed = true;
	private readonly api: PipelineApi;
	private readonly options: () => PipelineOptions;
	private readonly observe: ViewObserver;
	private readonly pause: Pause;
	private readonly progress: ((view: PipelineView) => void) | undefined;

	/** `progress` sees every view of the run in flight, shown or not. */
	constructor(
		api: PipelineApi,
		options: () => PipelineOptions,
		observe: ViewObserver,
		pause: Pause = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds)),
		progress?: (view: PipelineView) => void,
	) {
		this.api = api;
		this.options = options;
		this.observe = observe;
		this.pause = pause;
		this.progress = progress;
	}

	get current(): PipelineView | null {
		return this.view;
	}

	/** Whether the last run to end was still the one shown when it ended. */
	get lastRunWasShown(): boolean {
		return this.lastRunFollowed;
	}

	adopt(view: PipelineView): void {
		this.requestOrdinal += 1;
		this.historySelection = null;
		this.legacyHistoryId = null;
		this.linkedHistoryId = null;
		this.setView(view);
	}

	markLinkedHistory(historyId: string): void {
		this.requestOrdinal += 1;
		this.historySelection = null;
		this.legacyHistoryId = null;
		this.linkedHistoryId = historyId;
		this.setView(null);
	}

	selectHistory(historyId: string, linkedVariationId?: string | null, signal?: AbortSignal): Promise<boolean> {
		const ordinal = ++this.requestOrdinal;
		this.legacyHistoryId = null;
		this.linkedHistoryId = null;
		this.setView(null);
		const selection = this.resolveHistorySelection(ordinal, historyId, linkedVariationId, signal);
		this.historySelection = selection;
		// A normal history load intentionally does not block painting the saved
		// work on screen. Keep its failure observed until an authoring caller
		// awaits the same selection below.
		void selection.catch(() => undefined);
		return selection;
	}

	private async resolveHistorySelection(
		ordinal: number,
		historyId: string,
		linkedVariationId?: string | null,
		signal?: AbortSignal,
	): Promise<boolean> {
		if (linkedVariationId) {
			if (ordinal !== this.requestOrdinal) return false;
			this.linkedHistoryId = historyId;
			return true;
		}
		try {
			await this.api.historyLink(historyId, signal);
			if (ordinal !== this.requestOrdinal) return false;
			this.linkedHistoryId = historyId;
			return true;
		} catch (cause) {
			if (ordinal !== this.requestOrdinal) return false;
			if (cause instanceof PipelineApiError && cause.status === 404) {
				this.legacyHistoryId = historyId;
				return true;
			}
			throw cause;
		}
	}

	clear(): void {
		const previous = this.view;
		if (previous && !previous.busy && !previous.result?.history_id) {
			void this.api.discard(previous.execution_id, previous.authority?.revision).catch(() => undefined);
		}
		this.requestOrdinal += 1;
		this.historySelection = null;
		this.legacyHistoryId = null;
		this.linkedHistoryId = null;
		this.setView(null);
	}

	async fromDescription(description: string, override: PipelineOptions = {}, signal?: AbortSignal): Promise<PipelineView> {
		const authoringOrdinal = await this.awaitHistorySelection(signal);
		const active = this.view;
		const legacy = this.legacyHistoryId;
		const linked = this.linkedHistoryId;
		const options = { ...this.options(), ...override };
		this.assertAuthoringStillCurrent(authoringOrdinal, signal);
		return this.run(() => {
			// Hide the preceding status, retaining the parent until the new request succeeds.
			this.observe(null);
			if (linked) return this.api.forkHistory(linked, 'description', description, withoutKotei(options), signal);
			if (legacy) return this.api.forkLegacy(legacy, 'description', description, withoutKotei(options), signal);
			if (!active) return this.api.start('description', description, newWorkOptions(options), signal);
			return this.api.forkDescription(active, description, withoutKotei(options), signal);
		});
	}

	async fromDdl(source: string, override: PipelineOptions = {}, signal?: AbortSignal): Promise<PipelineView> {
		const authoringOrdinal = await this.awaitHistorySelection(signal);
		const active = this.view;
		const legacy = this.legacyHistoryId;
		const linked = this.linkedHistoryId;
		const options = { ...this.options(), ...override };
		this.assertAuthoringStillCurrent(authoringOrdinal, signal);
		return this.run(() => {
			this.observe(null);
			if (linked) return this.api.forkHistory(linked, 'direct_ddl', source, withoutKotei(options), signal);
			if (legacy) return this.api.forkLegacy(legacy, 'direct_ddl', source, withoutKotei(options), signal);
			if (!active) return this.api.start('direct_ddl', source, newWorkOptions(options), signal);
			return this.api.authorDdl(active, source, withoutKotei(options), signal);
		});
	}

	async reposition(historyId:string, source:string, index:number, model?:string, draft?:string, wild?:boolean) {
		return this.run(()=>this.api.reposition(historyId,source,index<0?[]:[index],model,draft,wild));
	}

	async fromImage(imageId: string, provenance: string, canvasFormatId: string, override: PipelineOptions = {}, signal?: AbortSignal): Promise<PipelineView> {
		signal?.throwIfAborted();
		return this.run(() => {
			this.observe(null);
			return this.api.startImage(imageId, provenance, canvasFormatId, { ...this.options(), ...override }, signal);
		});
	}

	async forkDescription(signal?: AbortSignal): Promise<PipelineView> {
		const active = this.requiredView();
		return this.run(() => this.api.forkDescription(active, active.description, withoutKotei(this.options()), signal));
	}

	async approvePatch(signal?: AbortSignal): Promise<PipelineView> {
		const active = this.requiredView();
		const proposalDigest = active.view?.proposal?.proposal_digest;
		if (!proposalDigest) throw new Error('patch_proposal_missing');
		return this.run(() => this.api.command(active, {
			tag: 'approve_patch',
			expected_revision: active.authority.revision,
			proposal_digest: proposalDigest,
		}, signal));
	}

	async declinePatch(signal?: AbortSignal): Promise<PipelineView> {
		const active = this.requiredView();
		const proposalDigest = active.view?.proposal?.proposal_digest;
		if (!proposalDigest) throw new Error('patch_proposal_missing');
		return this.run(() => this.api.command(active, {
			tag: 'decline_patch',
			proposal_digest: proposalDigest,
		}, signal), false);
	}

	async reload(signal?: AbortSignal): Promise<PipelineView> {
		const active = this.requiredView();
		return this.run(() => this.api.load(active.variation_id, signal));
	}

	async loadVariation(variationId: string, signal?: AbortSignal): Promise<PipelineView> {
		this.legacyHistoryId = null;
		return this.run(() => this.api.load(variationId, signal), false);
	}

	/** A stop that does not arrive says so, and can be sent again after the run is let go of here. */
	private async sendCancel(view: PipelineView): Promise<PipelineView> {
		try {
			return await this.api.command(view, { tag: 'cancel' });
		} catch (cause) {
			throw serverAnswered(cause) ? cause : new StopNotDelivered(cause, async () => { await this.sendCancel(view); });
		}
	}

	/** Stop the run in flight, shown or not; with none, the shown execution. */
	async cancel(): Promise<void> {
		const running = this.running;
		if (running && !running.view) {
			running.stopped = true;
			if (!running.stopping) {
				let settle!: (failure?: unknown) => void;
				const answer = new Promise<void>((resolve, reject) => { settle = (failure) => failure === undefined ? resolve() : reject(failure); });
				running.stopping = { answer, settle };
			}
			return running.stopping.answer;
		}
		const active = running?.view ?? this.view;
		if (!active) return;
		const shown = !running || this.view?.variation_id === active.variation_id;
		if (running) running.stopped = true;
		if (!shown) {
			await this.sendCancel(active);
			return;
		}
		const ordinal = ++this.requestOrdinal;
		const next = await this.sendCancel(active);
		// A work was opened, or opened again, before the answer: it stays shown.
		if (ordinal !== this.requestOrdinal) return;
		this.legacyHistoryId = null;
		this.setView(next);
	}

	private requiredView(): PipelineView {
		if (!this.view) throw new Error('pipeline_execution_missing');
		return this.view;
	}

	private async awaitHistorySelection(signal?: AbortSignal): Promise<number> {
		const ordinal = this.requestOrdinal;
		signal?.throwIfAborted();
		const selection = this.historySelection;
		if (!selection) return ordinal;
		const selected = await selection;
		signal?.throwIfAborted();
		if (!selected || selection !== this.historySelection || ordinal !== this.requestOrdinal) {
			throw new Error('pipeline_history_selection_superseded');
		}
		return ordinal;
	}

	private assertAuthoringStillCurrent(ordinal: number, signal?: AbortSignal): void {
		signal?.throwIfAborted();
		if (ordinal !== this.requestOrdinal) throw new Error('pipeline_history_selection_superseded');
	}

	private setView(view: PipelineView | null): void {
		this.view = view;
		this.observe(view);
	}

	private setRunView(view: PipelineView): void {
		this.setView(view);
		throwRefusal(view);
	}

	/**
	 * Follow one run to its end. Opening another work or starting afresh moves
	 * the request ordinal: the run then stops showing itself but is still drawn
	 * and saved (2026-10-26; it used to return half-way, never performed, and
	 * the drawing read as cancelled). Only `cancel` stops it.
	 */
	private async run(start: () => Promise<PipelineView>, autoPerform = true): Promise<PipelineView> {
		const ordinal = ++this.requestOrdinal;
		const running: RunningView = { view: null, stopped: false };
		this.running = running;
		const following = () => ordinal === this.requestOrdinal;
		const show = (view: PipelineView) => {
			running.view = view;
			this.progress?.(view);
			if (following()) {
				this.setRunView(view);
				return;
			}
			throwRefusal(view);
		};
		const load = async (current: PipelineView): Promise<PipelineView> => {
			for (let retries = 0; ; retries += 1) {
				if (running.stopped) return current;
				try {
					return await this.api.load(current.variation_id);
				} catch (cause) {
					const transient = isConnectionFailure(cause) || cause instanceof TypeError || (cause instanceof PipelineApiError && [502, 503, 504].includes(cause.status));
					if (!transient || retries >= 5) throw cause;
					await this.pause(500 * 2 ** retries);
				}
			}
		};
		try {
			let next = await start();
			if (running.stopped) {
				try { return await this.sendCancel(next); }
				catch (cause) { running.stopping?.settle(cause); throw cause; }
			}
			if (following()) {
				this.historySelection = null;
				this.legacyHistoryId = null;
				this.linkedHistoryId = null;
			}
			show(next);
			let pollDelay = 250;
			while (next.busy) {
				await this.pause(pollDelay);
				if (running.stopped) return next;
				const sequence = next.sequence;
				next = await load(next);
				pollDelay = nextPollDelay(pollDelay, sequence, next.sequence);
				if (running.stopped) return next;
				show(next);
			}
			if (
				autoPerform
				&& next.next?.kind === 'render'
				&& !next.result
			) {
				// The synchronous perform request does not answer until rendering and
				// saving finish, so expose its local work while awaiting that reply.
				const progress = next.progress ?? { run_progress: { current: null, finished: [] }, stage_tokens: {},
					total: { input_tokens: 0, output_tokens: 0, unreported_sends: 0 }, received_bytes: null };
				show({ ...next, progress: { ...progress, received_bytes: null,
					run_progress: { ...progress.run_progress, current: { kind: 'local', action: 'render' } } } });
				next = await this.api.command(next, { tag: 'perform' });
				if (running.stopped) return next;
				show(next);
				pollDelay = 250;
				while (next.busy) {
					await this.pause(pollDelay);
					if (running.stopped) return next;
					const sequence = next.sequence;
					next = await load(next);
					pollDelay = nextPollDelay(pollDelay, sequence, next.sequence);
					if (running.stopped) return next;
					show(next);
				}
			}
			return next;
		} finally {
			this.lastRunFollowed = following();
			if (this.running === running) this.running = null;
			running.stopping?.settle();
		}
	}
}
