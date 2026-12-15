import { createElapsed, type Elapsed } from '../../elapsed.svelte.ts';
import type { PaintResult } from '../run/current-work.ts';
import type { RecomposeMode } from './recomposition.ts';

export type RefineKind = 'layout' | 'color';
/** Which dialog the refinement modal shows: parameters, models, color catalog, or layout. */
export type RefinementView = 'compare' | 'color' | 'layout' | 'color-arrangement' | 'ground' | 'tool' | 'composition-form';

export type VariationCandidate = {
	id: string;
	/** Which refinement made it; set where the kind changes what the card says. */
	kind?: RefineKind;
	label: string;
	result: PaintResult & { ddl: string; thinking: string | null };
	selected: boolean;
	saved?: boolean;
	executionId?: string;
	/** Lines under the label, such as which sentence took which tool. */
	details?: string[];
};

/** A touch change gives every sentence one tool, or draws a tool for each (the author, 2026-10-14). */
export type ToolMode = 'uniform' | 'per_sentence';

/** One fan-out job is queued, drawing, or finished. */
export type VariationSlotState = 'waiting' | 'running' | 'done';

export type RefinementSession = {
	readonly recomposeMode: RecomposeMode;
	setRecomposeMode(mode: RecomposeMode): void;
	readonly toolMode: ToolMode;
	setToolMode(mode: ToolMode): void;
	readonly busy: boolean;
	readonly candidates: readonly VariationCandidate[];
	readonly gridBusy: boolean;
	readonly gridCanAbort: boolean;
	readonly gridIncludesReading: boolean;
	readonly gridTaskLabel: string;
	readonly gridDone: number;
	readonly gridTotal: number;
	readonly gridSlots: VariationSlotState[];
	readonly gridSlotLabels: string[];
	readonly gridProgress?: import('../../paintStream.ts').PaintProgressEvent | null;
	readonly gridProgressLabel?: string;
	readonly status: string | null;
	readonly elapsedMs: number;
	readonly tokensIn: number | null;
	readonly tokensOut: number | null;
	/** The option shown large inside the dialog; null shows them all. */
	readonly previewId: string | null;
	/** Options not yet saved: the dialog does not close over them. */
	readonly hasUnsaved: boolean;
	/** A running operation or unsaved option keeps the dialog open. */
	readonly closeBlocked: boolean;
	readonly colorArrangementExhausted?: boolean;
	/** The name of the ground the work being changed is on, shown in its dialog. */
	readonly groundCurrent?: string | null;
	/** What "Change the layout" offers on the work (step 3); null until it is read. */
	readonly placeTarget?: import('./place').PlaceTarget | null;
	abort(): void;
	toggleCandidate(id: string): void;
	preview(id: string | null): void;
	discardCandidates(): void;
	setStatus(message: string | null): void;
};

/** Decide every ordinary close attempt using the session's current state. */
export function requestRefinementClose(session: RefinementSession, messages: { drawing: string; unsaved: string }): boolean {
	if (!session.closeBlocked) return true;
	session.setStatus(session.busy || session.gridBusy ? messages.drawing : messages.unsaved);
	return false;
}

type GridStart = {
	includesReading: boolean;
	taskLabel: string;
	count: number;
};

type ResetOptions = {
	preserveCandidates?: boolean;
};

const addTokenCount = (total: number | null, delta: number | null | undefined): number | null => {
	if (delta === null || delta === undefined) return total;
	return (total ?? 0) + delta;
};

/** Route-instance owner for refinement progress, cancellation, and selection. */
export class RefinementSessionState implements RefinementSession {
	recomposeMode = $state<RecomposeMode>('principled');

	setRecomposeMode(mode: RecomposeMode): void {
		this.recomposeMode = mode;
	}

	toolMode = $state<ToolMode>('uniform');

	setToolMode(mode: ToolMode): void {
		this.toolMode = mode;
	}

	placeTarget = $state<import('./place').PlaceTarget | null>(null);

	setPlaceTarget(target: import('./place').PlaceTarget | null): void {
		this.placeTarget = target;
	}

	busy = $state(false);
	candidates = $state<VariationCandidate[]>([]);
	gridBusy = $state(false);
	gridCanAbort = $state(false);
	gridIncludesReading = $state(false);
	gridTaskLabel = $state('');
	// Fan-out jobs finish out of order, so progress counts completed jobs
	// instead of treating one slot as the current position.
	gridDone = $state(0);
	gridTotal = $state(0);
	// Parallel arrays preserve one visible lane and label per candidate.
	gridSlots = $state<VariationSlotState[]>([]);
	gridSlotLabels = $state<string[]>([]);
	private slotProgress = $state<(import('../../paintStream.ts').PaintProgressEvent | null)[]>([]);

	get gridProgressIndex(): number {
		return this.gridSlots.findIndex((state, index) => state === 'running' && this.slotProgress[index] != null);
	}
	get gridProgress() { return this.slotProgress[this.gridProgressIndex] ?? null; }
	get gridProgressLabel() { return this.gridSlotLabels[this.gridProgressIndex] ?? ''; }
	status = $state<string | null>(null);
	previewId = $state<string | null>(null);
	colorArrangementExhausted = $state(false);
	groundCurrent = $state<string | null>(null);
	tokensIn = $state<number | null>(null);
	tokensOut = $state<number | null>(null);

	private activeController: AbortController | null = null;
	private readonly elapsed: Elapsed;
	private readonly discard?: (id: string, revision?: string) => Promise<unknown>;

	constructor(elapsed: Elapsed = createElapsed(), discard?: (id: string, revision?: string) => Promise<unknown>) {
		this.elapsed = elapsed;
		this.discard = discard;
	}

	private discardUnwanted(candidates: readonly VariationCandidate[]): void {
		for (const candidate of candidates) {
			if (!candidate.saved && candidate.executionId && this.discard) {
				void this.discard(candidate.executionId).catch(() => undefined);
			}
		}
	}

	get elapsedMs(): number {
		return this.elapsed.ms;
	}

	beginSingle(): void {
		this.busy = true;
		this.tokensIn = null;
		this.tokensOut = null;
		this.elapsed.start();
	}

	finishSingle(): void {
		this.busy = false;
		this.elapsed.stop();
	}

	beginGrid(input: GridStart): AbortController {
		const controller = new AbortController();
		this.activeController = controller;
		this.gridBusy = true;
		this.gridCanAbort = false;
		this.tokensIn = null;
		this.tokensOut = null;
		this.elapsed.start();
		this.gridIncludesReading = input.includesReading;
		this.gridTaskLabel = input.taskLabel;
		this.status = null;
		this.gridDone = 0;
		this.gridTotal = input.count;
		// Seat every lane before seed or catalog allocation so progress exists
		// for the whole operation, not only after its first request starts.
		this.gridSlotLabels = Array.from({ length: input.count }, () => '');
		this.gridSlots = Array.from({ length: input.count }, () => 'waiting');
		this.slotProgress = Array.from({ length: input.count }, () => null);
		return controller;
	}

	isActive(controller: AbortController): boolean {
		return this.activeController === controller;
	}

	enableAbort(controller: AbortController): boolean {
		if (!this.isActive(controller) || !this.gridBusy) return false;
		this.gridCanAbort = true;
		return true;
	}

	setPlans(controller: AbortController, labels: string[]): boolean {
		if (!this.isActive(controller)) return false;
		if (labels.length !== this.gridTotal) {
			this.gridTotal = labels.length;
			this.slotProgress = labels.map(() => null);
		}
		this.gridSlotLabels = [...labels];
		this.gridSlots = labels.map(() => 'waiting');
		return true;
	}

	seatSlot(controller: AbortController, index: number, state: VariationSlotState): boolean {
		if (!this.isActive(controller)) return false;
		this.gridSlots = this.gridSlots.map((current, candidateIndex) => (
			candidateIndex === index ? state : current
		));
		return true;
	}

	finishSlot(controller: AbortController, index: number): boolean {
		if (!this.seatSlot(controller, index, 'done')) return false;
		this.gridDone += 1;
		return true;
	}

	setSlotProgress(controller: AbortController, index: number, progress: import('../../paintStream.ts').PaintProgressEvent | null): void {
		if (!this.isActive(controller) || this.gridSlots[index] !== 'running') return;
		this.slotProgress = this.slotProgress.map((value, i) => i === index ? progress : value);
	}

	commitCandidates(controller: AbortController, candidates: VariationCandidate[]): boolean {
		if (!this.isActive(controller)) return false;
		const kept = new Set(candidates.map((candidate) => candidate.executionId));
		this.discardUnwanted(this.candidates.filter((candidate) => !kept.has(candidate.executionId)));
		this.candidates = candidates;
		this.previewId = null;
		return true;
	}

	addTokens(controller: AbortController, tokensIn: number | null, tokensOut: number | null): boolean {
		if (!this.isActive(controller)) return false;
		this.tokensIn = addTokenCount(this.tokensIn, tokensIn);
		this.tokensOut = addTokenCount(this.tokensOut, tokensOut);
		return true;
	}

	failGrid(controller: AbortController, message: string): boolean {
		if (!this.isActive(controller)) return false;
		this.status = message;
		return true;
	}

	finishGrid(controller: AbortController): boolean {
		// A completion from an invalidated target must not unlock or overwrite
		// the session that replaced it.
		if (!this.isActive(controller)) return false;
		this.activeController = null;
		this.gridBusy = false;
		this.gridCanAbort = false;
		this.elapsed.stop();
		return true;
	}

	abort(): void {
		this.activeController?.abort();
	}

	setStatus(message: string | null): void {
		this.status = message;
	}

	reset(options: ResetOptions = {}): void {
		if (options.preserveCandidates) return;
		this.discardUnwanted(this.candidates);
		// Target changes invalidate the controller before clearing projections;
		// late callbacks then fail the identity checks above and cannot perform
		// their usual lock or elapsed cleanup, so reset owns both here.
		this.activeController?.abort();
		this.activeController = null;
		this.busy = false;
		this.gridBusy = false;
		this.gridCanAbort = false;
		this.elapsed.stop();
		this.candidates = [];
		this.previewId = null;
		this.gridIncludesReading = false;
		this.colorArrangementExhausted = false;
		this.groundCurrent = null;
		this.placeTarget = null;
		this.gridTaskLabel = '';
		this.gridDone = 0;
		this.gridTotal = 0;
		this.gridSlots = [];
		this.gridSlotLabels = [];
		this.slotProgress = [];
		this.status = null;
	}

	get hasUnsaved(): boolean {
		return this.candidates.some((candidate) => !candidate.saved);
	}

	get closeBlocked(): boolean {
		return this.busy || this.gridBusy || this.hasUnsaved;
	}

	preview(id: string | null): void {
		this.previewId = id;
	}

	/** Drop the options; the saved ones are already in the history. */
	discardCandidates(): void {
		this.discardUnwanted(this.candidates);
		this.candidates = [];
		this.previewId = null;
		this.status = null;
	}

	toggleCandidate(id: string): void {
		this.candidates = this.candidates.map((candidate) => candidate.id === id
			? { ...candidate, selected: !candidate.selected }
			: candidate);
	}

	beginSave(): void {
		// Candidate saving reuses the grid lock so no new fan-out starts while
		// the selected set is being projected into history one item at a time.
		this.gridBusy = true;
		this.status = null;
	}

	markSaved(id: string): void {
		this.candidates = this.candidates.map((candidate) => candidate.id === id
			? { ...candidate, saved: true, selected: false }
			: candidate);
	}

	finishSave(): void {
		this.gridBusy = false;
	}
}
