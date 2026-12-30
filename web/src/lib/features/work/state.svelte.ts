import { pipelineDescription } from '$lib/description-labels';
import { trimBatchWhitespace } from '$lib/features/batch/batch-lines';
import { hasDdlBody } from '$lib/ddl-source';
import { randomId } from '$lib/randomId';
import type { Confirmation } from '$lib/confirmation';
import { leaveQuestion, leaveWritingMessage, lossByGoingOn, unfinishedWriting, writingLostByNew, writingLostByRun, type StartedRun, type WritingBox, type WritingField } from '$lib/features/work/unfinished-writing';
import { limitNotesToShow } from '$lib/limitNotes';
import { t, getLang } from '$lib/i18n/index.svelte';
import { describeDrawingApiErrorDetail } from '$lib/apiError';
import { normalizeSketchState, type SketchState } from '$lib/sketch';
import {
	compositionOption, sketchModeForRoute,
	type CompositionMode, type DrawRoute
} from '$lib/draw-route';
import { composeFallbackReason, composeFallbackState, composeFallbackValue, interpretFallbackReason as interpretReason } from '$lib/composeFallback';
import { needsFallbackRefineConfirm, rememberFallbackRefineConfirm, type FallbackRefineParent } from '$lib/fallbackRefineGate';
import { submitDerivationKind as submitDerivationKindOf, type DerivationKind } from '$lib/derivation';
import { modelDisplayName, qualifiedModelRef, type Provider, type ProviderGroup } from '$lib/models';
import { AUTO_CATALOG_ID, colorCatalogOverride, resolveCatalogId } from '$lib/features/color-catalog/render';
import { renderSettingsPayload } from '$lib/features/render-payload';
import { runCurrentWork, type InstructionLang, type PaintOptions, type PaintResult, type Seed } from '$lib/features/run/current-work';
import { autoTitleSettings } from '$lib/features/work-title/auto-title-settings.svelte';
import { batchSettings } from '$lib/features/batch/settings.svelte';
import { loadedSettingsDefaults } from '$lib/settings-defaults';
import { wildOverride } from '$lib/features/wild/render';
import type { NumberedLine } from '$lib/features/batch/resume';
import { needsFileBatchConfirmation, type BatchTextFile } from '$lib/features/batch/text-file';
import { getCanvasAspectOption, type CanvasAspectId } from '$lib/plugins/system/canvas-aspect';
import { canvasRatioLabel, canvasRatioOfAspect, sameCanvasRatio, type CanvasRatio } from '$lib/canvas-ratio';
import { readDeclaredCanvasRatio } from '$lib/canvas-ratio-api';
import { instructionLangOf, resolveInstructionLang } from '$lib/instructionLang';
import type { HistoryItem } from '$lib/historyManagerState.svelte';
import { projectHistoryCurrentWork } from '$lib/features/history/current-work';
import type { ReplayComparison } from '$lib/features/history/replay';
import type { SessionState } from '$lib/features/session/state.svelte';
import { BatchState } from '$lib/features/batch/state.svelte';
import { ImageFolderBatch } from '$lib/features/batch/image-folder.svelte';
import { startBatchLease, type BatchLeaseRecord } from '$lib/features/batch/lease';
import { ConnectionFailure, isConnectionFailure } from '$lib/transport/connection-failure';
import { DemoState } from '$lib/features/demo/state.svelte';
import { RefinementSessionState } from '$lib/features/canvas/refinement-session.svelte';
import { HistoryBrowsingState } from '$lib/features/history/browsing-state.svelte';
import { CanvasViewportState } from '$lib/features/canvas/viewport-state.svelte';
import type { SaveHistoryOptions } from '$lib/features/history/save';
import { PipelineApi, PipelineApiError, pipelineDiagnostics, pipelinePatch, pipelineViewFromErrorDetail, type PipelineOptions, type PipelineView, type UploadedPipelineImage } from '$lib/features/pipeline/api';
import { PipelineController } from '$lib/features/pipeline/controller';
import { StopNotDelivered } from '../pipeline/stop-notice.ts';
import { readExifFacts } from '$lib/features/image-provenance/exif';
import { imageProvenanceText } from '$lib/features/image-provenance/provenance';
import { imageProvenanceSettings } from '$lib/features/image-provenance/settings.svelte';
import { runningStageLabel, type ProviderAttemptCount } from '$lib/paintStream';
import { copyDrawDefaults, copyDrawOptions, type DrawDefaults, type DrawOptions, type DrawTab } from '$lib/features/draw-options';

type Iteration = HistoryItem;
type BatchPaintResult = PaintResult & { ddl: string; thinking: string | null; };

export type WorkStateDeps = {
	apiFetch: (path: string, init?: RequestInit) => Promise<Response>;
	describeApiError: (detail: unknown, status: number) => string;
	session: SessionState;
	batch: BatchState<BatchPaintResult, Iteration>;
	demo: DemoState<BatchPaintResult>;
	refinementSession: RefinementSessionState;
	history: () => HistoryBrowsingState;
	canvasViewport: CanvasViewportState;
	models: {
		stage1Provider: () => Provider;
		stage1Model: () => string;
		stage2Provider: () => Provider;
		stage2Model: () => string;
		visionProvider: () => Provider;
		visionModel: () => string;
		available: () => ProviderGroup[];
	};
	canvasAspectId: () => CanvasAspectId;
	resetTargetScopedState: () => void;
	ensureVisibleLineageParentId: () => Promise<string | null>;
	showCanvas: () => void;
	requestConfirmation: (confirmation: Confirmation) => void;
	displayLatestBatchRender: () => void;
	loadBatchSavedWork: (id: string) => Promise<Iteration>;
	/** The saved work the canvas shows, also while a drawing runs over its picture. */
	workOnCanvas: () => Iteration | null;
	/** The work title being typed, which outlives a change of the picture. */
	titleWriting?: () => WritingBox;
	/** What was moved in the picture and is not kept. */
	movedWriting?: () => WritingBox;
	pushHistory: (item: Iteration, options?: SaveHistoryOptions) => Promise<Iteration | null>;
	/** Follows a stop the author pressed, to say when it did not reach the Server. */
	watchStop?: (stop: Promise<unknown>) => void;
	/** The warning that a picture goes to the provider, due before the first picture after a sign-in. */
	imageUploadNotice?: { due: () => boolean; acknowledge: () => void };
};

/** Unfinished writing held over a sign-in by its author; see `writingToKeep`. */
export type KeptWriting = {
	fields: WritingField[];
	workId: string | null;
	/** The next drawing was to be a new work, by the author's choice or because the instructions are a picture's. */
	newRoot: 'author' | 'picture' | null;
	inputMode: 'single' | 'image' | 'batch';
	description: { text: string; settled: string };
	instructions: { text: string | null; settled: string | null; unsaved: string | null } | null;
	sourceNote: { text: string; settled: string; typed: boolean } | null;
	picture: { file: File; drawn: boolean } | null;
	folder: File[] | null;
	batch: string | null;
	batchFile?: BatchState<BatchPaintResult, Iteration>['textFile'];
	batchFileStarted?: boolean;
	/** The choices for the next drawing, per tab, as the author changed them and as the page had set them. */
	choices: { chosen: DrawDefaults; settled: DrawDefaults } | null;
	/** The paper chosen for a drawing from the opened work. */
	paper: { parentNodeId: string; fromAspectId: CanvasAspectId; toAspectId: CanvasAspectId } | null;
};

export function createWorkState(deps: WorkStateDeps) {
	const { apiFetch, batch, demo, refinementSession, canvasViewport } = deps;
	const { describeApiError, session } = deps;
	const effectiveCanvasAspectId = deps.canvasAspectId;
	const resetTargetScopedState = deps.resetTargetScopedState;
	const ensureVisibleLineageParentId = deps.ensureVisibleLineageParentId;
	const displayLatestBatchRender = deps.displayLatestBatchRender;
	const pushHistory = deps.pushHistory;
	const watchStop = deps.watchStop ?? ((stop: Promise<unknown>) => { stop.catch((cause) => console.warn('failed to stop a run', cause)); });

	// ── Input ───────────────────────────────────────────────
	const DEFAULT_INPUT = '山の向こうに月が昇る';

	let inputMode = $state<'single' | 'image' | 'batch'>('single');
	let imageProvenance = $state('');
	let uploadedImage = $state<UploadedPipelineImage | null>(null);
	let imageFileName = $state('');
	let imageUploading = $state(false);
	const initialOptions = (image: boolean): DrawOptions => ({ route: 'read_and_draw', sketch: 'on', composition: 'off', placement: 'words', kotei: 'off', wild: 'off',
		catalog: { id: 'default', mode: 'fixed' }, canvas_aspect: image ? 'image' : 'square', models: {} });
	let drawDefaults = $state<DrawDefaults>({ describe: initialOptions(false), image: initialOptions(true), batch_text: initialOptions(false), batch_image: initialOptions(true) });
	let drawChoices = $state<DrawDefaults>({ describe: initialOptions(false), image: initialOptions(true), batch_text: initialOptions(false), batch_image: initialOptions(true) });
	// The choices as the page last set them; what differs is the author's.
	let settledChoices: DrawDefaults = copyDrawDefaults(drawChoices);
	let defaultsOwner: string | null = null;
	function activeDrawTab(): DrawTab {
		return inputMode === 'single' ? 'describe' : inputMode === 'image' ? 'image'
			: imageFolder.source === 'image' ? 'batch_image' : 'batch_text';
	}
	function currentOptions(): DrawOptions { return drawChoices[activeDrawTab()]; }
	/** The drawing model of the tab on screen; the legacy setting only before the
	 *  user's defaults have loaded. Derived drawings use this, not the legacy one. */
	function tabModelRef(stage: 'stage1' | 'stage2'): string {
		return currentOptions().models[stage] ?? (stage === 'stage1'
			? qualifiedModelRef(deps.models.stage1Provider(), deps.models.stage1Model())
			: qualifiedModelRef(deps.models.stage2Provider(), deps.models.stage2Model()));
	}
	function drawingConditionModelName(): string {
		const first = modelDisplayName(tabModelRef('stage1'));
		const second = modelDisplayName(tabModelRef('stage2'));
		const labels = t();
		return first === second ? first
			: `${labels.drawOptionsStage1Short} ${first}${labels.code === 'ja' ? ' ／ ' : ' / '}${labels.drawOptionsStage2Short} ${second}`;
	}
	/** The catalog choice of the tab on screen, as a catalog override reads it. */
	function tabCatalogSelection(options: DrawOptions = currentOptions()): string {
		const catalog = options.catalog;
		return catalog.mode === 'auto' ? AUTO_CATALOG_ID : catalog.id;
	}
	function setDrawDefaults(owner: string, defaults: DrawDefaults): void {
		drawDefaults = copyDrawDefaults(defaults);
		if (defaultsOwner !== owner) {
			drawChoices = copyDrawDefaults(defaults);
			settledChoices = copyDrawDefaults(defaults);
			defaultsOwner = owner;
		} else {
			for (const tab of Object.keys(drawDefaults) as DrawTab[]) {
				drawChoices[tab].placement = settledChoices[tab].placement = drawDefaults[tab].placement;
			}
		}
	}
	// Opening a work takes its recorded choices through the shared core's rule
	// (the Server answers). Only the latest opening's answer is applied.
	let adoptSequence = 0;
	let adoptTab: DrawTab | null = null;
	function beginWorkOptions(tab: DrawTab): number { adoptTab = tab; return ++adoptSequence; }
	function invalidateWorkOptions(): void { if (activeDrawTab() === adoptTab) adoptSequence += 1; }
	function adoptWorkOptions(sequence: number, tab: DrawTab, options: DrawOptions): void {
		if (sequence === adoptSequence) {
			drawChoices[tab] = copyDrawOptions(options);
			// A settings save may have completed while the work was opening.
			drawChoices[tab].placement = drawDefaults[tab].placement;
			settledChoices[tab] = copyDrawOptions(drawChoices[tab]);
		}
	}
	let imageUploadOrdinal = 0;
	let imageFile: File | null = null;
	let imageUploadConsumed = false;
	// Set when a work was saved from the chosen picture.
	let imageDrawn = false;
	let imageRunActive = $state(false);
	// Set when the author types in the source note. A chosen image then leaves
	// the note alone; otherwise it fills it with the file name and Exif.
	let imageProvenanceTyped = false;
	function clearImage(): void {
		if (imageRunActive) {
			submitStopRequested = true;
			submitAbortController?.abort();
			// Clearing shows nothing; only the cancel stops the run behind it.
			pipelineController.clear();
			cancelPipelineRun();
		}
		imageUploadOrdinal += 1;
		imageFile = null;
		uploadedImage = null;
		imageFileName = '';
		imageProvenance = settledProvenance = '';
		imageProvenanceTyped = false;
		imageUploading = false;
		imageUploadConsumed = false;
		imageDrawn = false;
	}

	/** The source note the picture tab writes for a chosen file, from its name and Exif. */
	async function provenanceOfFile(file: File): Promise<string> {
		const options = imageProvenanceSettings.options;
		let facts = null;
		if (options.includeExif) {
			try {
				facts = readExifFacts(await file.arrayBuffer());
			} catch {
				facts = null;
			}
		}
		const strings = t();
		return imageProvenanceText(file.name, facts, options, {
			fileName: strings.imageProvenanceFileName,
			takenAt: strings.imageProvenanceTakenAt,
			camera: strings.imageProvenanceCamera,
			lens: strings.imageProvenanceLens,
			exposure: strings.imageProvenanceExposure,
		});
	}

	async function fillImageProvenance(file: File, ordinal: number): Promise<void> {
		const text = await provenanceOfFile(file);
		// A note the author typed and then emptied is filled again.
		if (ordinal !== imageUploadOrdinal || (imageProvenanceTyped && imageProvenance.trim())) return;
		imageProvenance = settledProvenance = text;
	}

	let input = $state(DEFAULT_INPUT);

	// What the page last put in each box, or saved from it: anything else there is
	// the author's own unsaved writing (unfinished-writing.ts). `unsavedDdl` is an
	// edit that was sent and drew no work, whose text the run made the baseline.
	let settledInput = $state(DEFAULT_INPUT);
	let settledProvenance = $state('');
	let unsavedDdl = $state<string | null>(null);

	/** The description and the instructions on screen are a saved work's. */
	function settleWriting(): void {
		settledInput = input;
		unsavedDdl = null;
		letBoxesGo();
	}

	/** A run's view repeats the text the author sent. Until it is saved, that
	 *  text stays the author's unsaved writing; any other text is the page's. */
	function settledBy(view: PipelineView, shown: string, box: string, settled: string): string {
		return view.result?.history_id || shown.trim() !== box.trim() ? shown : settled;
	}

	// The boxes as the last run started from them, or as its last view left them,
	// and the ones it was not drawn from. The author can go on typing while a
	// drawing runs, and the view of a stopped run arrives after its end.
	let runBoxes: { input: string; provenance: string; kept: readonly WritingField[] } | null = null;
	// What the run in flight is drawn from. It stays when the boxes are let go of
	// (New, an example, another work), so that what is written there next counts.
	let sentBoxes: { input: string; provenance: string } | null = null;
	function letBoxesGo(): void {
		runBoxes = null;
		if (!loading) sentBoxes = null;
	}
	// The boxes that a view shown now leaves alone.
	let keptWriting: readonly WritingField[] = [];

	/** A run whose words come from a window, not from the boxes: what the author
	 *  has unfinished in the boxes stays there. `carried` names the boxes whose
	 *  text the window took over. */
	async function keepWriting<T>(run: () => Promise<T>, carried: readonly WritingField[] = []): Promise<T> {
		const previous = keptWriting;
		keptWriting = currentUnfinishedWriting().filter((field) => !carried.includes(field));
		try { return await run(); }
		finally { keptWriting = previous; }
	}

	/** Runs `run` once the author let go of the unsaved writing it would replace. */
	function afterLeavingWriting(lost: readonly WritingField[], run: () => void, also: readonly string[] = []): void {
		if (lost.length === 0) { run(); return; }
		const question = leaveQuestion(lost, 'new', t());
		deps.requestConfirmation({ ...question, message: [question.message, ...also].join('\n'), destructive: true, run });
	}

	/** The same for a run the author starts. */
	function startRun(kind: StartedRun, run: () => void): void {
		afterLeavingWriting(writingLostByRun(currentUnfinishedWriting(), kind), run);
	}

	/** `sent` also counts what a run is being drawn from: the run ends with the session. */
	function currentUnfinishedWriting(sent = false): WritingField[] {
		const boxes: Partial<Record<WritingField, WritingBox>> = {
			description: { text: input, settled: settledInput, drawing: loading && activeRunMode === 'single' && !imageRunActive && (sentBoxes === null || input === sentBoxes.input) },
			instructions: { text: ddl === imageBeforeReviewDdl() ? null : ddl, settled: ddlGeneratedBaseline, drawing: reloading, unsaved: unsavedDdl !== null && ddl === unsavedDdl },
			sourceNote: { text: imageProvenance, settled: settledProvenance, drawing: imageRunActive && (sentBoxes === null || imageProvenance === sentBoxes.provenance) },
			batch: {
				text: (sent ? batch.inputToKeep : batch.unsavedInput) ?? null,
				settled: null, drawing: batch.running && !batch.textFile,
			},
			batchFile: { text: batch.undrawnTextFile?.filename ?? null, settled: null },
			picture: { text: imageFile && !imageDrawn ? imageFile.name : null, settled: null, drawing: imageRunActive },
			folder: { text: imageFolder.pending.length > 0 ? imageFolder.folderName || '/' : null, settled: null, drawing: imageFolder.running },
			title: deps.titleWriting?.(),
			moved: deps.movedWriting?.(),
		};
		if (sent) for (const box of Object.values(boxes)) if (box) box.drawing = false;
		return unfinishedWriting(boxes);
	}

	const instructionLang: InstructionLang = 'auto';

	let stage1UserPrompt = $state('');

	// ── Loading ─────────────────────────────────────────────
	let loading = $state(false);

	let activeRunMode = $state<'single' | 'batch' | 'image-batch' | 'demo' | null>(null);

	let submitAbortController: AbortController | null = null;

	let submitStopRequested = false;

	let replayAbortController: AbortController | null = null;

	let replayStopRequested = false;

	let stageLabel = $state('');

	let error = $state<string | null>(null);

	// ── Replay ──────────────────────────────────────────────
	let reloading = $state(false);

	let reloadError = $state<string | null>(null);

	let replayComparison = $state<ReplayComparison | null>(null);

	// ── Result ──────────────────────────────────────────────
	let ddl = $state<string | null>(null);

	let ddlGeneratedBaseline = $state<string | null>(null);

	let thinking = $state<string | null>(null);

	let result = $state.raw<PaintResult | null>(null);

	/** The author's choice of route. Read and draw starts with the sketch on
	 *  (the author's answer, 2026-10-25); the current stages leave it alone. */
	function selectDrawRoute(route: DrawRoute): void {
		if (route !== currentOptions().route) invalidateWorkOptions();
		if (route !== currentOptions().route) currentOptions().sketch = sketchModeForRoute(route, currentOptions().sketch);
		currentOptions().route = route;
	}

	function selectCompositionMode(mode: CompositionMode): void {
		if (mode !== currentOptions().composition) invalidateWorkOptions();
		currentOptions().composition = mode;
	}

	// The reading belonging to the work on screen, shown without an editor.
	let sketchText = $state<string | null>(null);

	// Which description the prose was written for. Prose written for one text is
	// not prose for another, and the description can be edited after a run.
	let sketchSource = $state<string | null>(null);

	// What the record says the layer did for the work on screen. `null` is a work
	// whose record is absent -- drawn before the column existed -- and the note
	// tells that apart from 'off', which is a choice the author made.
	let sketchState = $state<SketchState | null>(null);

	/** The prose to send for this description, or null to let the layer write it.
	 *  Used by the paths that re-run one stage over a description already on
	 *  screen (model comparison): holding the prose fixed is what
	 *  makes those a comparison of models rather than of two different texts. */
	function sketchTextFor(text: string): string | null {
		return sketchText && sketchSource !== null && trimBatchWhitespace(sketchSource) === trimBatchWhitespace(text)
			? sketchText
			: null;
	}

	/** Show the saved reading without changing the next drawing's choices. */
	function adoptSketch(
		text: string | null,
		grain: unknown,
		source: string | null = null,
		state: unknown = null
	): void {
		sketchText = text;
		sketchSource = source;
		void grain;
		sketchState = normalizeSketchState(state);
	}

	let pendingCanvasAspectDerivation = $state<{ parentNodeId: string; fromAspectId: CanvasAspectId; toAspectId: CanvasAspectId; } | null>(null);

	let lineageDetached = $state(false);

	// ── Timer ───────────────────────────────────────────────
	// Null when the time of the stage is not known: a resent paint or a work
	// from the history that kept none (2026-12-10).
	let elapsedStage1Ms = $state<number | null>(null);

	let elapsedStage2Ms = $state<number | null>(null);

	let elapsedTotalMs = $state(0);

	let liveMs = $state(0);

	let _timerStart = 0;

	let _timerHandle: ReturnType<typeof setInterval> | null = null;

	// ── Tokens ──────────────────────────────────────────────
	let tokensInStage1 = $state<number | null>(null);

	let tokensOutStage1 = $state<number | null>(null);

	let tokensInStage2 = $state<number | null>(null);

	let tokensOutStage2 = $state<number | null>(null);

	// ── History ─────────────────────────────────────────────
	let displayedHistoryItem = $state<Iteration | null>(null);

	// The persisted pipeline is the authority for every newly authored single
	// work. A selected history row remains the immutable performance on screen;
	// its id records the exact parent that a subsequent author action must fork.
	// Raw: its result is compared with the canvas's picture, which is raw too.
	let pipelineView = $state.raw<PipelineView | null>(null);
	// A run that ended without a picture, after its work was opened again: only
	// its reason is still shown, until the pipeline shows anything else.
	let endedRun = $state.raw<PipelineView | null>(null);
	let pipelineBusy = $state(false);

	function pipelineOptions(options: PaintOptions = {}, description = false): PipelineOptions {
		const selected = currentOptions();
		const render = renderSettingsPayload('paint', { ...colorCatalogOverride(tabCatalogSelection()),
			...wildOverride(selected.wild === 'on'), ...options.renderOverrides });
		const route = options.route ?? currentOptions().route;
		return {
			route,
			...compositionOption(route, options.compositionMode ?? currentOptions().composition),
			// The tab's default; the controller leaves it out of a request with a
			// parent, whose record the Server carries to the child (P9, 2026-12-06).
			kotei: selected.kotei,
			...(description && route === 'read_and_draw' ? { placement: options.placement ?? selected.placement } : {}),
			sketch: options.sketchMode ?? currentOptions().sketch,
			...(options.sketchText ? { sketch_text: options.sketchText } : {}),
			stage1_model: options.stage1Model ?? tabModelRef('stage1'),
			stage2_model: options.stage2Model ?? tabModelRef('stage2'),
			instruction_lang: instructionLang,
			ui_lang: getLang(),
			catalog_id: typeof render.catalog_id === 'string' ? render.catalog_id : resolveCatalogId(tabCatalogSelection()),
			catalog_mode: typeof render.catalog_mode === 'string' ? render.catalog_mode : undefined,
			canvas_aspect: options.canvasAspectId ?? selected.canvas_aspect,
			...(options.canvasFit ? { canvas_fit: options.canvasFit } : {}),
			render_seed: options.renderSeed,
			composition_seed: options.compositionSeed,
			wild: typeof render.wild === 'boolean' ? render.wild : undefined,
			history_display_label: options.displayLabel,
			batch_line_number: options.batchLineNumber,
			batch_run_id: options.batchRunId,
			lineage_parent_node_id: options.lineageParentNodeId ?? undefined,
			derivation_kind: options.derivationKind ?? undefined,
			derivation_metadata: options.derivationMetadata,
			...(options.importedPlugins?.length ? { imported_plugins: options.importedPlugins } : {}),
			// The author's automatic title (2026-11-28). The Server names only a
			// new work from a description; a child takes its parent's title.
			...(autoTitleSettings.enabled && !options.lineageParentNodeId ? { auto_title: true } : {}),
			count_generation: options.countGeneration ?? true,
		};
	}

	// The run's progress, also while the author looks at another work.
	function followRunProgress(view: PipelineView): void {
		activeRunAttempt = view.provider_attempt ?? null;
		activeRunProgress = view.progress ? { event: 'progress', ...view.progress } : null;
		// A read-and-draw run whose DDL is committed is drawn and saved next.
		if (loading && view.route === 'read_and_draw' && view.delivery?.score && !view.result) stageLabel = t().readDrawSaving;
	}

	/** Whether a view of the run leaves this box as it is: kept by the run, or
	 *  rewritten by the author since the run began. */
	function boxKept(field: WritingField, text: string, atRun: string | undefined): boolean {
		return keptWriting.includes(field) || !!runBoxes?.kept.includes(field) || (atRun !== undefined && text !== atRun && text.trim() !== '');
	}

	/** Shows a view that nothing in the boxes asked for: unfinished writing stays. */
	function adoptKeepingWriting(show: () => void): void {
		const previous = keptWriting;
		keptWriting = currentUnfinishedWriting();
		try { show(); }
		finally { keptWriting = previous; }
	}

	function adoptPipelineView(view: PipelineView | null): void {
		pipelineView = view;
		endedRun = null;
		pipelineActionError = null;
		activeRunAttempt = view?.provider_attempt ?? null;
		activeRunProgress = view?.progress ? { event: 'progress', ...view.progress } : null;
		if (!view) return;
		followRunProgress(view);
		if (view.image_ddl || view.image_provenance != null) {
			const provenance = view.image_provenance ?? '';
			if (!boxKept('sourceNote', imageProvenance, runBoxes?.provenance) && !boxKept('picture', '', undefined)) {
				settledProvenance = settledBy(view, provenance, imageProvenance, settledProvenance);
				imageProvenance = provenance;
			}
			if (!boxKept('description', input, runBoxes?.input)) input = settledInput = '';
			stage1UserPrompt = '';
		} else {
			if (!boxKept('description', input, runBoxes?.input)) {
				settledInput = settledBy(view, view.description, input, settledInput);
				input = view.description;
			}
			stage1UserPrompt = view.description;
		}
		if (runBoxes) runBoxes = { kept: runBoxes.kept, input: boxKept('description', input, runBoxes.input) ? runBoxes.input : input,
			provenance: boxKept('sourceNote', imageProvenance, runBoxes.provenance) ? runBoxes.provenance : imageProvenance };
		if (runBoxes) sentBoxes = runBoxes;
		if (view.document && !boxKept('instructions', '', undefined)) {
			ddl = view.document.source;
			ddlGeneratedBaseline = view.document.source;
			if (view.result?.history_id) unsavedDdl = null;
			else if (unsavedDdl !== null) unsavedDdl = view.document.source;
		}
		if (!view.result) return;
		const painted = view.result;
		result = painted;
		adoptSketch(painted.sketch_text ?? null, painted.sketch_grain, view.description, painted.sketch_state);
		thinking = painted.thinking ?? null;
		elapsedStage1Ms = painted.elapsed_stage1_ms ?? null;
		elapsedStage2Ms = painted.elapsed_stage2_ms ?? null;
		elapsedTotalMs = painted.elapsed_total_ms;
		tokensInStage1 = painted.tokens_in_stage1;
		tokensOutStage1 = painted.tokens_out_stage1;
		tokensInStage2 = painted.tokens_in_stage2;
		tokensOutStage2 = painted.tokens_out_stage2;
		deps.showCanvas();
		canvasViewport.fit();
	}

	const pipelineController = new PipelineController(
		new PipelineApi(apiFetch),
		() => pipelineOptions(),
		adoptPipelineView,
		undefined,
		followRunProgress,
	);

	async function selectImage(file: File): Promise<void> {
		const ordinal = ++imageUploadOrdinal;
		imageFile = file;
		imageUploadConsumed = false;
		imageDrawn = false;
		uploadedImage = null;
		imageFileName = file.name;
		imageUploading = true;
		error = null;
		void fillImageProvenance(file, ordinal);
		try {
			const image = await new PipelineApi(apiFetch).uploadImage(file);
			if (ordinal === imageUploadOrdinal) uploadedImage = image;
		} catch (cause) {
			if (ordinal === imageUploadOrdinal) error = cause instanceof PipelineApiError
				? describeApiError(cause.detail, cause.status) : cause instanceof Error ? cause.message : String(cause);
		} finally {
			if (ordinal === imageUploadOrdinal) imageUploading = false;
		}
	}

	async function submitImage(): Promise<void> {
		if (!uploadedImage || imageUploading || loading || reloading || pipelineBusy || refinementSession.gridBusy || demo.running || batch.resuming) return;
		let image = uploadedImage;
		const drawnFile = imageFile;
		const provenance = imageProvenance;
		const choices = copyDrawOptions(drawChoices.image);
		const model = choices.models.vision ?? qualifiedModelRef(deps.models.visionProvider(), deps.models.visionModel());
		const selectedCatalog = tabCatalogSelection(choices);
		const catalog = renderSettingsPayload('paint', colorCatalogOverride(selectedCatalog));
		const abortController = new AbortController();
		submitAbortController = abortController;
		submitStopRequested = false;
		sentBoxes = null;
		loading = true;
		imageRunActive = true;
		activeRunMode = 'single';
		error = null;
		pipelineController.clear();
		dropUnsavedPicture();
		const settlePicture = keepPicturedWork();
		ddl = null; ddlGeneratedBaseline = null; unsavedDdl = null; thinking = null;
		displayedHistoryItem = null;
		deps.history().clearSelection();
		resetTargetScopedState();
		pendingCanvasAspectDerivation = null;
		if (!result) adoptSketch(null, null, null, 'off');
		stageLabel = t().imageWritingDdl;
		startTimer();
		try {
			if (imageUploadConsumed && imageFile) {
				image = await new PipelineApi(apiFetch).uploadImage(imageFile, abortController.signal);
				abortController.signal.throwIfAborted();
				uploadedImage = image;
			}
			imageUploadConsumed = true;
			const imageCanvasAspectId = choices.canvas_aspect;
			const view = await keepWriting(() => finishPipeline(() => pipelineController.fromImage(image.image_id, provenance, imageCanvasAspectId, {
				...pipelineOptions(), stage1_model: model, stage2_model: model,
				catalog_id: typeof catalog.catalog_id === 'string' ? catalog.catalog_id : 'default', catalog_mode: choices.catalog.mode,
				// A picture has no sketch and keeps the stroke limit, as before the
				// per-tab choices: the image tab shows neither switch.
				sketch: 'off', sketch_text: undefined, wild: false,
				canvas_aspect: imageCanvasAspectId === 'image' ? image.nearest_format_id : imageCanvasAspectId,
				canvas_fit: 'contain',
			}, abortController.signal)), ['instructions', 'sourceNote', 'picture']);
			// A picture chosen meanwhile is another one.
			if (view.result?.history_id && imageFile === drawnFile) imageDrawn = true;
			if (view.image_failure) error = describeApiError(view.image_failure, 422);
			else if (view.phase.tag === 'failed') error = describeApiError({ code: view.phase.reason ?? 'image_ddl_failed', provider_failure: view.view?.provider_failure }, 422);
		} catch (cause) {
			if (!submitStopRequested && !abortController.signal.aborted) {
				error = cause instanceof PipelineApiError ? describeApiError(cause.detail, cause.status)
					: cause instanceof Error ? cause.message : String(cause);
			}
		} finally {
			if (submitAbortController === abortController) submitAbortController = null;
			const stopped = submitStopRequested || abortController.signal.aborted;
			submitStopRequested = false;
			stopTimer(); loading = false; imageRunActive = false; activeRunMode = null; stageLabel = '';
			const wrote = !stopped && !!pipelineView?.document && !pipelineView.result;
			settlePicture(stopped ? 'stopped' : wrote ? 'left' : 'failed');
			if (wrote && result && !displayedHistoryItem && !lineageDetached) lineageDetached = detachedByPicture = true;
		}
	}

	/** Paints from a picture once the author has gone on past the upload warning, if it is due. */
	function afterImageUploadNotice(run: () => void, lost: readonly WritingField[] = []): void {
		const notice = deps.imageUploadNotice;
		if (!notice?.due()) {
			afterLeavingWriting(lost, run);
			return;
		}
		deps.requestConfirmation({
			heading: t().imageUploadNoticeHeading,
			// One question for one press: the writing that would go is named here too.
			message: [t().imageUploadNoticeMessage, ...lossByGoingOn(lost, t())].join('\n'),
			runLabel: t().imageUploadNoticeContinue,
			run: () => { notice.acknowledge(); run(); },
		});
	}

	function requestSubmitImage(): void {
		if (!instructionsWouldGo() || loading || reloading) {
			afterImageUploadNotice(() => { void submitImage(); }, movesLostByDrawing());
			return;
		}
		// One question for one press: the upload warning, if it is due, is part of it.
		const notice = deps.imageUploadNotice?.due() ? deps.imageUploadNotice : null;
		confirmDdlOverwrite(() => { notice?.acknowledge(); void submitImage(); }, () => { void replay(); },
			{ ...(notice ? { heading: t().imageUploadNoticeHeading, before: [t().imageUploadNoticeMessage] } : {}), after: movesLostWords() });
	}

	/** Asks before a run replaces the edited instructions, with the way to draw from them instead. */
	function confirmDdlOverwrite(run: () => void, drawThem: () => void, around: { heading?: string; before?: string[]; after?: string[] } = {}): void {
		deps.requestConfirmation({
			heading: around.heading ?? t().confirmDdlOverwriteHeading,
			message: [...(around.before ?? []), t().confirmDdlOverwriteMessage, ...(around.after ?? [])].join('\n'),
			runLabel: t().confirmDdlOverwriteRun,
			destructive: true,
			run,
			secondaryLabel: t().ddlPaintButton,
			secondaryRun: drawThem,
		});
	}

	/** What drawing one work puts out of the picture, and its words for a question that is asked anyway. */
	const movesLostByDrawing = (): WritingField[] => writingLostByRun(currentUnfinishedWriting(), 'draw');
	function movesLostWords(): string[] {
		const lost = movesLostByDrawing();
		return lost.length ? [leaveWritingMessage(lost, t())] : [];
	}

	/** Edited, or sent and not saved: drawing from the description or the picture replaces them. */
	function instructionsWouldGo(): boolean {
		return (ddl !== null && ddlGeneratedBaseline !== null && ddl !== ddlGeneratedBaseline) || currentUnfinishedWriting().includes('instructions');
	}

	// ── Picture batch ───────────────────────────────────────
	// Each picture of a picked folder goes the picture tab's way: upload, write
	// the instructions from it with the vision model, paint, save. The source note
	// is the one the picture tab would write for that file.
	const imageFolder = new ImageFolderBatch();

	// The batch's pictures run on a controller of their own. On the shared one,
	// opening a saved work while a picture ran moved its request ordinal, and the
	// run returned half-way without an error: the picture was counted painted
	// and never performed or saved (2026-10-25, 3 of 5 saved).
	const followsImageBatch = () => inputMode === 'batch' && imageFolder.source === 'image';
	const imageBatchController = new PipelineController(
		new PipelineApi(apiFetch),
		() => pipelineOptions(),
		// The canvas follows the batch only while the author is on its tab.
		(view) => { if (followsImageBatch()) adoptKeepingWriting(() => adoptPipelineView(view)); },
		undefined,
		(view) => { if (followsImageBatch()) followRunProgress(view); },
	);

	async function paintPictureFile(file: File, signal: AbortSignal, choices: DrawOptions, runId?: string, lease?: string): Promise<void> {
		const imageCanvasAspectId = choices.canvas_aspect;
		const selectedCatalog = tabCatalogSelection(choices);
		const catalog = renderSettingsPayload('paint', colorCatalogOverride(selectedCatalog));
		const api = new PipelineApi(apiFetch);
		const provenance = await provenanceOfFile(file);
		const image = await api.uploadImage(file, signal);
		signal.throwIfAborted();
		const model = choices.models.vision ?? qualifiedModelRef(deps.models.visionProvider(), deps.models.visionModel());
		stageLabel = t().imageWritingDdl;
		let view: PipelineView;
		try {
			view = await imageBatchController.fromImage(image.image_id, provenance, imageCanvasAspectId, {
				...pipelineOptions(), stage1_model: model, stage2_model: model,
				catalog_id: typeof catalog.catalog_id === 'string' ? catalog.catalog_id : 'default', catalog_mode: choices.catalog.mode,
				sketch: 'off', sketch_text: undefined, wild: false,
				batch_run_id: runId, batch_line_number: runId ? imageFolder.current : undefined, batch_lease: lease,
				canvas_aspect: imageCanvasAspectId === 'image' ? image.nearest_format_id : imageCanvasAspectId,
				canvas_fit: 'contain',
			}, signal);
		} finally {
			activeRunAttempt = null;
			activeRunProgress = null;
		}
		if (view.image_failure) throw new Error(describeApiError(view.image_failure, 422));
		if (view.phase.tag === 'failed') throw new Error(describeApiError({ code: view.phase.reason ?? 'image_ddl_failed', provider_failure: view.view?.provider_failure }, 422));
		// Only a saved work counts as painted; anything short of that is a failure
		// the next Continue paints again, never a silent success.
		const historyId = view.result?.history_id;
		if (!historyId) throw new Error(t().imageFolderNotSaved(view.phase.tag));
		if (followsImageBatch()) {
			await deps.history().fetchOffset(0, { anchorId: historyId });
			displayedHistoryItem = deps.history().items.find((item) => item.id === historyId) ?? null;
			forkFromShownWork();
		} else {
			await deps.history().refreshAfterServerSave();
		}
	}

	/** A cut or a Server that is away stops the run; it resumes from the same picture. */
	function pictureRunLost(cause: unknown): boolean {
		return isConnectionFailure(cause) || cause instanceof TypeError
			|| (cause instanceof PipelineApiError && [502, 503, 504].includes(cause.status));
	}

	function runImageFolder(fromStart: boolean): void {
		afterImageUploadNotice(() => { void paintImageFolder(fromStart); }, writingLostByRun(currentUnfinishedWriting(), 'folder'));
	}

	async function refreshImageBatchResume(reconcile = false, forStart = false, shared?: Promise<Response>): Promise<boolean> {
		const record = forStart ? imageFolder.rawRecord : imageFolder.record;
		if (!record?.batchRunId) { imageFolder.resumeBlocked = false; return true; }
		imageFolder.resumeBlocked = true;
		try {
			const response = shared ? (await shared).clone() : await apiFetch('/api/pipeline/batches', { cache: 'no-store' });
			if (!response.ok) return false;
			const data = await response.json() as { batches?: BatchLeaseRecord[] };
			const found = data.batches?.find((item) => item.run_id === record.batchRunId);
			if (imageFolder.rawRecord?.batchRunId !== record.batchRunId) return false;
			if (!found || found.state === 'running' || found.state === 'uncertain') return false;
			if (!record.batchKeys || record.batchKeys.length !== found.total) return false;
			if (reconcile && imageFolder.record) {
				const saved = (found.conditions as unknown as { draw_options?: DrawOptions } | undefined)?.draw_options;
				if (saved) {
					drawChoices.batch_image = copyDrawOptions(saved);
					settledChoices.batch_image = copyDrawOptions(saved);
				}
				const lines: number[] = [];
				for (let offset = 0; ; offset += 100) {
					const params = new URLSearchParams({ offset: String(offset), limit: '100', include_svg: 'false', batch_run_id: record.batchRunId });
					const page = await apiFetch(`/api/history?${params}`, { cache: 'no-store' });
					if (!page.ok) return false;
					const values = await page.json() as { items?: Array<{ batch_run_id?: string; batch_line_number?: number }> };
					if (!Array.isArray(values.items)) return false;
					for (const item of values.items) if (item.batch_run_id === record.batchRunId && typeof item.batch_line_number === 'number') lines.push(item.batch_line_number);
					if (values.items.length < 100) break;
				}
				if (imageFolder.record?.batchRunId !== record.batchRunId) return false;
				imageFolder.markServerCompleted(lines);
			}
			imageFolder.resumeBlocked = false;
			return true;
		} catch { return false; }
	}

	async function paintImageFolder(fromStart: boolean): Promise<void> {
		if (imageFolder.running || loading || reloading || pipelineBusy || refinementSession.gridBusy || demo.running || batch.running || batch.resuming) return;
		loading = true;
		activeRunMode = 'image-batch';
		error = null;
		pipelineController.clear();
		dropUnsavedPicture();
		// The pictures leave unsaved instructions in the box (adoptKeepingWriting).
		const settlePicture = keepPicturedWork(currentUnfinishedWriting().includes('instructions'));
		displayedHistoryItem = null;
		deps.history().clearSelection();
		resetTargetScopedState();
		pendingCanvasAspectDerivation = null;
		if (!result) adoptSketch(null, null, null, 'off');
		startTimer();
		let lease: Awaited<ReturnType<typeof startBatchLease>> = null;
		const runId = randomId();
		try {
			if (!(await refreshImageBatchResume(!fromStart, true))) throw new Error(t().imageFolderPreviousRunning);
			const choices = copyDrawOptions(drawChoices.batch_image);
			const total = fromStart ? imageFolder.pictures.length : imageFolder.pending.length;
			if (total === 0) return;
			lease = await startBatchLease(apiFetch, runId, '', { draw_options: choices }, total, () => imageFolder.success,
				() => { imageFolder.stop(); imageBatchController.cancel().catch((cause) => console.warn('failed to stop a picture', cause)); }, 'image');
			await imageFolder.run({
				fromStart,
				batchRunId: lease ? runId : undefined,
				paintPicture: async (file, signal) => {
					if (lease) {
						try { await lease.refresh(); }
						catch (cause) { throw new ConnectionFailure('unreachable', cause instanceof Error ? cause.message : String(cause), { cause }); }
					}
					await paintPictureFile(file, signal, choices, lease ? runId : undefined, lease?.lease);
				},
				stopsTheRun: pictureRunLost,
				describe: (cause) => cause instanceof PipelineApiError ? describeApiError(cause.detail, cause.status)
					: cause instanceof Error ? cause.message : String(cause),
			});
		} catch (cause) {
			error = cause instanceof Error ? cause.message : String(cause);
		} finally {
			if (lease) await lease.finish(imageFolder.interrupted ? (imageFolder.stopReason ? 'interrupted' : 'stopped') : imageFolder.success === imageFolder.total ? 'completed' : 'interrupted').catch(() => undefined);
			stopTimer(); loading = false; activeRunMode = null; stageLabel = ''; activeRunProgress = null;
			// The pictures are works of their own, so the canvas goes back however it ended.
			settlePicture('stopped');
		}
	}

	async function pipelineCompatibilityError(response: Response): Promise<Error> {
		const payload = await response.json().catch(() => ({})) as { detail?: unknown };
		const current = pipelineViewFromErrorDetail(payload.detail);
		// The failure of a candidate, not of what is in the boxes.
		if (current) adoptKeepingWriting(() => pipelineController.adopt(current));
		return new Error(describeApiError(payload.detail, response.status));
	}

	async function finishPipeline(run: () => Promise<PipelineView>): Promise<PipelineView> {
		pipelineBusy = true;
		error = null;
		reloadError = null;
		runBoxes = { input, provenance: imageProvenance, kept: keptWriting };
		sentBoxes = runBoxes;
		try {
			const view = await run();
			if (view.result?.history_id && !pipelineController.lastRunWasShown) {
				// The author opened another work meanwhile: the new work joins the
				// history, and the work they look at stays, as for a picture batch.
				await deps.history().refreshAfterServerSave();
			} else if (view.result?.history_id) {
				await deps.history().fetchOffset(0, { anchorId: view.result.history_id });
				displayedHistoryItem = deps.history().items.find((item) => item.id === view.result?.history_id) ?? null;
				lineageDetached = false;
			}
			return view;
		} catch (cause) {
			if (cause instanceof PipelineApiError && cause.detail.current_view) {
				// The author opened another work meanwhile: it stays, with its boxes.
				if (pipelineController.lastRunWasShown) pipelineController.adopt(cause.detail.current_view);
				throw new Error(describeApiError(cause.detail, cause.status));
			}
			throw cause;
		} finally {
			pipelineBusy = false;
			activeRunAttempt = null;
			activeRunProgress = null;
		}
	}

	/** The result log's numbers of a saved work being opened: its own, and null
	 * for a number it did not keep, never those of the drawing before (2026-12-10). */
	function showSavedWorkNumbers(saved: PaintResult): void {
		elapsedStage1Ms = saved.elapsed_stage1_ms ?? null;
		elapsedStage2Ms = saved.elapsed_stage2_ms ?? null;
		elapsedTotalMs = saved.elapsed_total_ms;
		tokensInStage1 = saved.tokens_in_stage1 ?? null;
		tokensOutStage1 = saved.tokens_out_stage1 ?? null;
		tokensInStage2 = saved.tokens_in_stage2 ?? null;
		tokensOutStage2 = saved.tokens_out_stage2 ?? null;
	}

	function selectHistoryAuthority(historyId: string, variationId?: string | null, signal?: AbortSignal): Promise<boolean> {
		return pipelineController.selectHistory(historyId, variationId, signal);
	}

	function beginNewAuthoring(): void {
		pipelineController.clear();
	}

	/** A saved work came on the canvas by itself: the next drawing forks it, and
	 *  not the one the author opened before. */
	function forkFromShownWork(): void {
		// A run in flight belongs to its own work; selecting would let go of it.
		if (pipelineBusy) return;
		const id = displayedHistoryItem?.id ?? result?.history_id;
		if (!id) return;
		lineageDetached = false;
		void selectHistoryAuthority(id, displayedHistoryItem?.pipeline_variation_id).catch((cause) => console.warn('failed to select the shown work', cause));
	}

	/** The next drawing is a new work, though the picture stays. The Server makes
	 *  a fork a child of what it forks, so the work is let go of there too. */
	function detachLineage(): void {
		resetTargetScopedState();
		pendingCanvasAspectDerivation = null;
		lineageDetached = true;
		detachedByPicture = false;
		displayedHistoryItem = null;
		deps.history().clearSelection();
		pipelineController.clear();
	}

	async function authorDescription(text: string, options: PaintOptions = {}, signal?: AbortSignal): Promise<PipelineView> {
		// An edited sketch for this very description is drawn as it stands.
		const mode = options.sketchMode ?? currentOptions().sketch;
		const edited = options.sketchText ?? (mode === 'off' ? null : sketchTextFor(text));
		return finishPipeline(() => pipelineController.fromDescription(trimBatchWhitespace(text), pipelineOptions({ ...options, ...(edited ? { sketchText: edited } : {}) }, true), signal));
	}

	async function authorDdl(source: string, options: PaintOptions = {}, signal?: AbortSignal, placementDraft?:string): Promise<PipelineView> {
		return finishPipeline(() => pipelineController.fromDdl(source, {...pipelineOptions(options),...(placementDraft?{placement_draft:placementDraft}:{})}, signal));
	}

	// A new variation from the description of a work its DDL holds. The work
	// itself is not touched; its description, as it stands, starts again.
	async function forkPipelineDescription(): Promise<void> {
		if (pipelineBusy || !descriptionLocked) return;
		const lost = writingLostByRun(currentUnfinishedWriting(), 'fork');
		const fallback = lost.length ? fallbackQuestion() : null;
		afterLeavingWriting(lost, () => { fallback?.accept(); void submit({ fork: true }); }, fallback?.text);
	}

	// Why the last answer to the shown run (a proposal, an interrupted send) did
	// not go through. It goes with the run it was given to.
	let pipelineActionError = $state<string | null>(null);

	async function answerPipeline(send: () => Promise<unknown>): Promise<void> {
		pipelineActionError = null;
		try { await send(); }
		catch (failure) {
			const cause = failure instanceof StopNotDelivered ? failure.cause : failure;
			// finishPipeline has put the server's own reason into words already.
			const reason = cause instanceof PipelineApiError ? describeApiError(cause.detail, cause.status)
				: cause instanceof Error ? cause.message : String(cause);
			pipelineActionError = [...new Set([t().pipelineRequestFailed, reason])].join('\n');
		}
	}

	async function approvePipelinePatch(): Promise<void> {
		if (pipelineBusy) return;
		await answerPipeline(() => finishPipeline(() => pipelineController.approvePatch()));
	}

	async function declinePipelinePatch(): Promise<void> {
		if (pipelineBusy) return;
		await answerPipeline(() => finishPipeline(() => pipelineController.declinePatch()));
	}

	function cancelInterruptedSend(): Promise<void> {
		return answerPipeline(() => pipelineController.cancel());
	}

	// Which works this screen has already asked about. Kept here and not on the
	// server: the question is about this sitting, not about the work (contract
	// §5-7). See $lib/fallbackRefineGate.
	const fallbackRefineAsked = new Set<string>();
	// The work on screen is held by its DDL: the saved work the server marked
	// (an edit, or derived from one without reading the description again), or,
	// before it is saved, the authoring variation. A DDL drawn again unedited is
	// a DDL-authoritative variation, yet held only if its parent was, so once
	// the variation's work is saved, the server's mark decides.
	const descriptionLocked = $derived.by(() => {
		const saved = displayedHistoryItem?.description_locked;
		if (!pipelineView) return saved === true;
		if (saved !== undefined && displayedHistoryItem?.id === pipelineView.result?.history_id) return saved;
		return pipelineView.authority.authority === 'ddl_authoritative';
	});
	const canSubmit = $derived(
		inputMode === 'single' ? !!trimBatchWhitespace(pipelineDescription(input)) : inputMode === 'batch' ? batch.nonEmpty > 0 : false
	);
	// The badges belong to the picture, which stays while a drawing runs over it.
	const picturedWork = $derived(displayedHistoryItem ?? deps.workOnCanvas());
	const interpretFallbackReason = $derived(interpretReason(picturedWork, result));
	const composeFallbackRaw = $derived(
		picturedWork
			? (picturedWork.compose_fallback ?? null)
			: (result ? composeFallbackValue(result) : null)
	);

	/** The work a refinement started from the canvas would descend from.
	 *  Built from the same two derivations the badges read, so the dialog and
	 *  the mark can never disagree about whether the words were lost. */
	function currentRefineParent(): FallbackRefineParent {
		return {
			id: picturedWork?.id ?? result?.history_id ?? null,
			interpret_fallback: interpretFallbackReason,
			compose_fallback: composeFallbackRaw
		};
	}

	function nextDrawParentNodeId(): string | null {
		return pendingCanvasAspectDerivation?.parentNodeId
			?? (lineageDetached ? null : (displayedHistoryItem?.lineage_node_id ?? result?.lineage_node_id ?? null));
	}

	// The picture a run began over, until the run ends.
	let runPicture: PaintResult | null = null;
	// The box holds instructions written from a picture that drew nothing. They
	// belong to no work, though another one is on the canvas: `lineageDetached`
	// is set for them, and not by the author.
	let detachedByPicture = false;

	/** A run lets go of the opened work while its picture stays. Called before
	 *  that; the answer is called when the run ends, with how it ended. If no
	 *  other picture came, the work is opened again, or leaves the canvas if it
	 *  went to the trash meanwhile. `sent` keeps in the box the instructions the
	 *  run was drawn from, as an edit of the work's; otherwise the box takes the
	 *  work's saved ones, whatever the run wrote there.
	 *  - stopped: nothing of the run stays.
	 *  - failed: only the reason stays shown.
	 *  - left: the run wrote instructions and drew nothing. They wait for the
	 *    author's answer, or are to be mended or drawn again, so the work is not
	 *    opened over them.
	 *  After the first two the next drawing forks the work, or is the new root
	 *  the author asked for before the run. Instructions written from a picture
	 *  are no edit of the work, so drawing them never opens it. */
	function keepPicturedWork(sent = false): (end: 'stopped' | 'failed' | 'left') => void {
		const before = deps.workOnCanvas(), picture = runPicture = result;
		const written = ddl, words = { input, settled: settledInput }, paper = pendingCanvasAspectDerivation;
		return (end) => {
			runPicture = null;
			if (displayedHistoryItem || !before || !result) return;
			const now = deps.workOnCanvas();
			if (now ? now.id !== before.id : result !== picture) return;
			if (!now || now.trashed) { dropDisplayedWork(); return; }
			if (end === 'left' || (sent && lineageDetached && detachedByPicture)) return;
			const ended = end === 'failed' ? pipelineView : null;
			// First the pipeline: it clears the run's view.
			if (lineageDetached && !detachedByPicture) pipelineController.clear();
			else {
				displayedHistoryItem = now;
				forkFromShownWork();
			}
			endedRun = ended;
			const saved = projectHistoryCurrentWork(now);
			ddl = sent ? written : saved.ddl;
			ddlGeneratedBaseline = saved.ddl;
			unsavedDdl = null;
			thinking = saved.thinking;
			stage1UserPrompt = saved.sourceText;
			showSavedWorkNumbers(saved.result);
			pendingCanvasAspectDerivation ??= paper;
			// A picture's run empties the description box, unless it holds unsaved writing.
			if (!input && !settledInput) { input = words.input; settledInput = words.settled; }
		};
	}

	/** A picture that belongs to no saved work leaves the canvas: after an error,
	 *  and before a run that is no drawing of what is in the boxes. */
	function dropUnsavedPicture(): void {
		if (!displayedHistoryItem && !deps.workOnCanvas()) result = null;
	}

	/** Whether the next drawing from the input panel would hang under a parent.
	 *  Detached, or with nothing on the canvas, it is a new work rather than a
	 *  refinement, and nothing is being carried forward to ask about. Mirrors
	 *  the parent expression submit() and replay() compute for themselves. */
	function submitWouldRefine(): boolean {
		return nextDrawParentNodeId() !== null;
	}

	/** Ask before refining from a work drawn by a fallback, and wait for the
	 *  answer. Resolves true when the refinement may go ahead -- which is
	 *  immediately, and without a dialog, for every unmarked work. */
	function confirmFallbackRefine(parent: FallbackRefineParent): Promise<boolean> {
		if (!needsFallbackRefineConfirm(parent, fallbackRefineAsked)) return Promise.resolve(true);
		return new Promise((resolve) => {
			deps.requestConfirmation({
				heading: t().confirmRefineFromFallbackHeading,
				message: t().confirmRefineFromFallbackMessage,
				runLabel: t().confirmRefineFromFallbackContinue,
				run: () => { rememberFallbackRefineConfirm(parent, fallbackRefineAsked); resolve(true); },
				cancelRun: () => resolve(false)
			});
		});
	}

	/** The same question as a part of one asked first, so that one press asks
	 *  once. Null when it is not due, or cannot be remembered as answered. */
	function fallbackQuestion(): { text: string[]; accept: () => void } | null {
		const parent = currentRefineParent();
		if (!parent?.id || !submitWouldRefine() || !needsFallbackRefineConfirm(parent, fallbackRefineAsked)) return null;
		return { text: [t().confirmRefineFromFallbackMessage], accept: () => rememberFallbackRefineConfirm(parent, fallbackRefineAsked) };
	}

	// ── Running-indicator state ─────────────────────────────
	// Tokens confirmed by the stage1 event of the paint currently in flight.
	// Cleared when that paint finishes; completed runs are folded into the
	// per-flow totals below.
	let activeRunTokensIn = $state<number | null>(null);

	let activeRunTokensOut = $state<number | null>(null);

	// The model call that paint waits on, as its pipeline view or its stream
	// reports it; null between calls and once the paint finishes.
	let activeRunAttempt = $state<ProviderAttemptCount | null>(null);
	let activeRunProgress = $state<import('../../paintStream.ts').PaintProgressEvent | null>(null);

	// Flows that issue several paints per run keep their own running totals.
	function addTokens(total: number | null, delta: number | null | undefined): number | null {
		if (delta === null || delta === undefined) return total;
		return (total ?? 0) + delta;
	}

	function paintTokensIn(r: PaintResult): number | null {
		return addTokens(r.tokens_in_stage1 ?? null, r.tokens_in_stage2);
	}

	function paintTokensOut(r: PaintResult): number | null {
		return addTokens(r.tokens_out_stage1 ?? null, r.tokens_out_stage2);
	}

	// ── Timer ───────────────────────────────────────────────
	function startTimer() {
		// A second start must not leave the first interval running (11-28 review B7).
		stopTimer();
		_timerStart = Date.now();
		liveMs = 0;
		_timerHandle = setInterval(() => {
			const now = Date.now();
			liveMs = now - _timerStart;
			demo.updateLiveTime(now);
		}, 100);
	}

	function stopTimer() {
		if (_timerHandle !== null) { clearInterval(_timerHandle); _timerHandle = null; }
	}

	async function paintOne(text: string, options: PaintOptions = {}): Promise<{ ddl: string; thinking: string | null; } & PaintResult> {
		// This compatibility request starts its own execution. Its result must not
		// be accompanied by a stopped view belonging to an earlier drawing.
		if (!options.batchRunId && !options.detached) pipelineController.clear();
		return runCurrentWork(
			text,
			options,
			{
				uiLang: getLang(),
				strings: t(),
				// Resolve injected route settings before entering the stateless run
				// operation. A caller's one-run override still wins there.
				stage1Model: tabModelRef('stage1'),
				stage2Model: tabModelRef('stage2'),
				instructionLang,
				canvasAspectId: currentOptions().canvas_aspect,
				sketchMode: currentOptions().sketch,
				route: currentOptions().route,
				compositionMode: currentOptions().composition,
				kotei: currentOptions().kotei,
				placement: activeRunMode === 'demo' ? undefined : currentOptions().placement,
				autoTitle: autoTitleSettings.enabled,
				renderPayload: renderSettingsPayload('paint', { ...colorCatalogOverride(tabCatalogSelection()),
					...wildOverride(currentOptions().wild === 'on'), ...options.renderOverrides })
			},
			{
				apiFetch,
				describeApiError,
				setStage1UserPrompt: (prompt) => { stage1UserPrompt = prompt; },
				setStageLabel: (label) => { stageLabel = label; },
				setActiveRunTokens: (tokensIn, tokensOut) => {
					activeRunTokensIn = tokensIn;
					activeRunTokensOut = tokensOut;
				},
				attachSavedLineage: () => { lineageDetached = false; },
				updateGenerationCount: (count) => session.updateGenerationCount(count),
				adoptPipelineView: options.batchRunId || options.detached ? undefined : (view) => pipelineController.adopt(view),
				setProviderAttempt: (attempt) => { activeRunAttempt = attempt; },
				setProgress: options.onProgress ?? ((progress) => { activeRunProgress = progress; })
			}
		);
	}

	// Ends the demo's hold on the picture it began over, once.
	let settleDemo: (() => void) | null = null;

	async function startDemo() {
		if (loading || reloading || batch.resuming || refinementSession.gridBusy) return;
		dropUnsavedPicture();
		const settlePicture = keepPicturedWork();
		settleDemo = () => {
			settleDemo = null;
			settlePicture('stopped');
			// The demo shows its reason in the settings, which are closed by now.
			if (!demo.latestResult) error = demo.error;
		};
		resetWorkOutput(true);
		demo.clearInput();
		activeRunMode = 'demo';
		loading = true;
		startTimer();
		await demo.start({
			canvasAspectId: effectiveCanvasAspectId,
			// Demo follows the catalog modal, including "from the description";
			// it has no separate catalog or wild-mode setting of its own.
			renderOverrides: () => ({
				...colorCatalogOverride(tabCatalogSelection()),
				...wildOverride(false),
			}),
			paintInstruction: (prompt, paintOptions) => {
				const model = qualifiedModelRef(deps.models.stage1Provider(), deps.models.stage1Model());
				return paintOne(prompt, { ...paintOptions, detached: true, stage1Model: model, stage2Model: model });
			},
			onLatestResult: (painted) => {
				ddl = painted.ddl;
				ddlGeneratedBaseline = painted.ddl;
				thinking = painted.thinking;
				result = painted;
				deps.showCanvas();
				canvasViewport.fit();
				elapsedStage1Ms = painted.elapsed_stage1_ms ?? null;
				elapsedStage2Ms = painted.elapsed_stage2_ms ?? null;
				elapsedTotalMs = painted.elapsed_total_ms;
				tokensInStage1 = painted.tokens_in_stage1;
				tokensOutStage1 = painted.tokens_out_stage1;
				tokensInStage2 = painted.tokens_in_stage2;
				tokensOutStage2 = painted.tokens_out_stage2;
			},
			onRunFinished: () => {
				stopTimer();
				loading = false;
				activeRunMode = null;
				stageLabel = '';
				settleDemo?.();
			},
			refreshAfterServerSave: () => deps.history().refreshAfterServerSave(),
			refreshAfterRun: () => deps.history().refreshAfterRun(),
		});
	}

	function stopDemo() {
		demo.stop();
		loading = false;
		activeRunMode = null;
		stageLabel = '';
		stopTimer();
		settleDemo?.();
	}

	// ── Submit ──────────────────────────────────────────────
	function requestSubmit() {
		if (inputMode === 'batch') {
			if (!canSubmit || (!batch.textFile && batch.boxTooLong)) return;
			const file = batch.textFile;
			const start = () => {
				if (file !== batch.textFile || inputMode !== 'batch') return;
				startRun('batch', () => {
					if (file === batch.textFile && inputMode === 'batch' && (file || !batch.boxTooLong)) {
						void submit({ expectedBatchFile: file });
					}
				});
			};
			const limit = loadedSettingsDefaults()?.limits.web_batch?.confirm_works;
			if (file && needsFileBatchConfirmation(file, limit)) {
				deps.requestConfirmation({
					heading: t().batchFileConfirmHeading,
					message: t().batchFileConfirm(file.lines.length, drawingConditionModelName()),
					runLabel: t().batchFileDraw, cancelLabel: t().batchFileCancel, run: start,
				});
			} else start();
			return;
		}
		if (inputMode === 'single' && instructionsWouldGo() && !loading && !reloading) {
			const fallback = fallbackQuestion();
			confirmDdlOverwrite(() => { fallback?.accept(); void submit(); }, () => { fallback?.accept(); void replay(); }, { after: [...movesLostWords(), ...(fallback?.text ?? [])] });
			return;
		}
		startRun('draw', () => { void submit(); });
	}

	/**
	 * `resumeLines` finishes a batch that stopped part-way: the lines it names are
	 * painted in place of the whole box, each keeping the number the prompt gave
	 * it. Everything else about the run is unchanged.
	 */
	async function submit(options: { resumeLines?: NumberedLine[]; retryFailedLines?: NumberedLine[]; fork?: boolean; expectedBatchFile?: BatchTextFile | null; } = {}) {
		if (options.retryFailedLines && inputMode !== 'batch') return;
		const continuing = inputMode === 'batch' && (options.resumeLines || options.retryFailedLines);
		if ((!continuing && !canSubmit) || loading || refinementSession.gridBusy || (batch.resuming && !continuing)) return;
		// Drawing a held work from its description happens only as the explicit fork.
		if (inputMode === 'single' && descriptionLocked && !options.fork) return;
		// Ask before resetTargetScopedState and before any intermediate save.
		// The lines of a batch are new works: they descend from nothing on the canvas.
		if (inputMode !== 'batch' && submitWouldRefine() && !(await confirmFallbackRefine(currentRefineParent()))) return;
		resetTargetScopedState();
		try {
			await ensureVisibleLineageParentId();
		} catch (cause) {
			error = cause instanceof PipelineApiError ? describeDrawingApiErrorDetail(cause.detail, cause.status, t(), describeApiError) : cause instanceof Error ? cause.message : String(cause);
			return;
		}

		// The lineage lookup may yield to a different drawing action.
		if (options.expectedBatchFile !== undefined && (inputMode !== 'batch' || batch.textFile !== options.expectedBatchFile ||
			(!options.expectedBatchFile && batch.boxTooLong))) return;
		if (options.retryFailedLines && inputMode !== 'batch') return;
		if (loading || reloading || refinementSession.gridBusy || (batch.resuming && !options.resumeLines && !options.retryFailedLines)) return;
		if (inputMode === 'batch') {
			await submitBatch(options);
			return;
		}
		if (inputMode !== 'single') return;

		const abortController = new AbortController();
		submitAbortController = abortController;
		submitStopRequested = false;
		const canvasAspectDerivation = pendingCanvasAspectDerivation;
		const submitParentNodeId = nextDrawParentNodeId();
		const parentWork = displayedHistoryItem ?? deps.workOnCanvas();
		const submitSource = parentWork?.source_text ?? parentWork?.input ?? input;
		const submitTextChanged = trimBatchWhitespace(input) !== trimBatchWhitespace(submitSource);
		// Sketching (Stage 0.5). The grain edge fires only when the grain differs from
		// the parent's, exactly as description_edit fires only when the text does;
		// one edge, one cause, so a changed description stays a description edit.
		const submitDerivationKind: DerivationKind | null = options.fork && submitParentNodeId !== null ? 'description_edit' : submitDerivationKindOf({
			hasParent: submitParentNodeId !== null,
			canvasAspectChanged: canvasAspectDerivation !== null,
			textChanged: submitTextChanged,
			grainChanged: false,
		});
		const submitDerivationMetadata = canvasAspectDerivation
			? { from_canvas_aspect: canvasAspectDerivation.fromAspectId, to_canvas_aspect: canvasAspectDerivation.toAspectId }
			: {};

		const settlePicture = keepPicturedWork();
		let failed = false;
		sentBoxes = null;
		loading = true; error = null;
		activeRunMode = 'single';
		ddl = null; ddlGeneratedBaseline = null; unsavedDdl = null; thinking = null;
		displayedHistoryItem = null;
		deps.history().clearSelection();
		elapsedStage1Ms = null; elapsedStage2Ms = null; elapsedTotalMs = 0;
		tokensInStage1 = null; tokensOutStage1 = null; tokensInStage2 = null; tokensOutStage2 = null;
		startTimer();

		try {
			stageLabel = currentOptions().route === 'read_and_draw'
				? (currentOptions().sketch === 'off' ? t().readDrawWriting : t().readDrawReading)
				: t().stageDdlGenerating;
			const view = await authorDescription(input, {
				sourceText: input,
				canvasAspectId: effectiveCanvasAspectId(),
				lineageParentNodeId: submitParentNodeId,
				derivationKind: submitDerivationKind,
				derivationMetadata: submitDerivationMetadata,
			}, abortController.signal);
			if (submitStopRequested) return;
			if (view.result?.history_id && submitAbortController === abortController && !submitStopRequested
				&& pipelineController.lastRunWasShown) {
				if (canvasAspectDerivation) pendingCanvasAspectDerivation = null;
				lineageDetached = false;
			}
		} catch (cause) {
			if (!(submitStopRequested || abortController.signal.aborted)) {
				error = cause instanceof PipelineApiError ? describeDrawingApiErrorDetail(cause.detail, cause.status, t(), describeApiError) : cause instanceof Error ? cause.message : String(cause);
				failed = true;
			}
		} finally {
			if (submitAbortController === abortController) submitAbortController = null;
			const stopped = submitStopRequested || abortController.signal.aborted;
			submitStopRequested = false;
			stopTimer(); loading = false; reloading = false; activeRunMode = null; stageLabel = '';
			settlePicture(stopped ? 'stopped' : pipelineView?.document ? 'left' : 'failed');
			if (failed && pipelineController.lastRunWasShown) dropUnsavedPicture();
		}
	}

	async function submitBatch(options: { resumeLines?: NumberedLine[]; retryFailedLines?: NumberedLine[]; }): Promise<void> {
		let savedWork: Iteration | null = null;
		const batchCanvasAspectId = drawChoices.batch_text.canvas_aspect;
		const batchCatalogId = tabCatalogSelection(drawChoices.batch_text);
		const batchStage1Model = drawChoices.batch_text.models.stage1 ?? qualifiedModelRef(deps.models.stage1Provider(), deps.models.stage1Model());
		const batchStage2Model = drawChoices.batch_text.models.stage2 ?? qualifiedModelRef(deps.models.stage2Provider(), deps.models.stage2Model());
		const batchSketchMode = drawChoices.batch_text.sketch;
		const batchRoute = drawChoices.batch_text.route;
		const batchComposition = drawChoices.batch_text.composition;
		// Not among the resumed conditions: a resumed batch draws with the
		// process words of the tab's default when it resumes (P9, 2026-12-06).
		const batchPlacement = options.resumeLines || options.retryFailedLines
			? drawChoices.batch_text.placement : drawDefaults.batch_text.placement;
		const batchKotei = drawChoices.batch_text.kotei;
		const batchWild = drawChoices.batch_text.wild === 'on';
		// The batch owns its line failures; the previous single-work run is no longer current.
		pipelineController.clear();
		const settlePicture = keepPicturedWork();
		let failed = false;
		loading = true; error = null;
		activeRunMode = 'batch';
		ddl = null; ddlGeneratedBaseline = null; unsavedDdl = null; thinking = null;
		displayedHistoryItem = null;
		deps.history().clearSelection();
		elapsedStage1Ms = null; elapsedStage2Ms = null; elapsedTotalMs = 0;
		tokensInStage1 = null; tokensOutStage1 = null; tokensInStage2 = null; tokensOutStage2 = null;
		deps.showCanvas();
		startTimer();

		try {
			await batch.run({
				resumeLines: options.resumeLines,
				retryFailedLines: options.retryFailedLines,
				runConditions: {
					stage1Model: batchStage1Model,
					stage2Model: batchStage2Model,
					catalogId: batchCatalogId,
					catalogMode: batchCatalogId === AUTO_CATALOG_ID ? 'auto' : 'fixed',
					sketchGrain: batchSketchMode === 'off' ? null : batchSketchMode,
					wild: batchWild,
					placement: batchRoute === 'read_and_draw' ? batchPlacement : null,
					canvasAspectId: batchCanvasAspectId,
					route: batchRoute,
					composition: batchRoute === 'read_and_draw' ? batchComposition : null,
				},
				canvasAspectId: batchCanvasAspectId,
				renderOverrides: { ...colorCatalogOverride(batchCatalogId), ...wildOverride(batchWild) },
				maxRetries: batchSettings.maxRetries,
				paintLine: (text, paintOptions) => paintOne(text, {
					...paintOptions, stage1Model: batchStage1Model, stage2Model: batchStage2Model,
					sketchMode: batchSketchMode, route: batchRoute, compositionMode: batchComposition, kotei: batchKotei, placement: batchPlacement,
				}),
				onLatestResult: (painted) => {
					if (inputMode === 'batch' && batch.autoFollowLatest && !currentUnfinishedWriting().includes('instructions')) {
						thinking = painted.thinking;
						displayedHistoryItem = savedWork;
						displayLatestBatchRender();
						forkFromShownWork();
					}
				},
				onPaintComplete: () => { elapsedTotalMs = Date.now() - _timerStart; },
				refreshAfterServerSave: async () => {
					await deps.history().refreshAfterServerSave();
					const id = batch.latestResult?.history_id;
					savedWork = id && inputMode === 'batch' && batch.autoFollowLatest
						? await deps.loadBatchSavedWork(id) : null;
				},
				refreshAfterRun: () => deps.history().refreshAfterRun(),
			});
		} catch (cause) {
			if (!batch.interrupted) {
				error = cause instanceof PipelineApiError ? describeDrawingApiErrorDetail(cause.detail, cause.status, t(), describeApiError) : cause instanceof Error ? cause.message : String(cause);
				failed = true;
			}
		} finally {
			stopTimer(); loading = false; reloading = false; activeRunMode = null; stageLabel = '';
			// The lines are works of their own, so the canvas goes back however it ended.
			settlePicture('stopped');
			if (failed) dropUnsavedPicture();
		}
	}

	function stopBatch() {
		if (activeRunMode === 'image-batch') {
			imageFolder.stop();
			watchStop(imageBatchController.cancel());
			return;
		}
		if (activeRunMode === 'batch') {
			batch.stop();
			return;
		}
		if (activeRunMode !== 'single') return;
		submitStopRequested = true;
		submitAbortController?.abort();
		watchStop(pipelineController.cancel());
	}

	function stopReplay() {
		if (!reloading) return;
		replayStopRequested = true;
		replayAbortController?.abort();
		watchStop(pipelineController.cancel());
	}

	function stopDdlRender() {
		if (replayAbortController) {
			stopReplay();
			return;
		}
		stopBatch();
	}

	/**
	 * End the pipeline run in flight: the server execution and this tab's
	 * polling of it. An aborted signal alone reaches only the request that
	 * started the run, so a caller that owns its own stop button (the DDL
	 * dialog) needs this as well, as stopBatch and stopReplay already do.
	 */
	function cancelPipelineRun(): void {
		watchStop(pipelineController.cancel());
	}

	// ── Replay (Stage 2 only) ───────────────────────────────
	let replayStarting = false;
	function imageBeforeReviewDdl(): string | null {
		if (inputMode !== 'image' || result === null) return null;
		// Instructions written from another picture than the one on the canvas.
		if (!displayedHistoryItem && pipelineView && pipelineView.result !== result) return null;
		const record = displayedHistoryItem ? displayedHistoryItem.image_ddl
			: result.image_ddl ?? (pipelineView?.result === result ? pipelineView.image_ddl : null);
		const source = record?.before_review;
		return typeof source === 'string' && source.trim() ? source : null;
	}

	async function replayImageBeforeReview(): Promise<void> {
		const source = imageBeforeReviewDdl(), targetResult = result, targetHistory = displayedHistoryItem, targetDdl = ddl;
		if (source === null) return;
		const draw = async () => {
			if (result !== targetResult || displayedHistoryItem !== targetHistory || ddl !== targetDdl || imageBeforeReviewDdl() !== source
				|| loading || reloading || replayStarting || pipelineBusy || refinementSession.gridBusy || demo.running || batch.resuming) return;
			ddl = source;
			await replay({ ddlEdit: true });
		};
		if (ddl !== null && ddlGeneratedBaseline !== null && ddl !== ddlGeneratedBaseline) {
			deps.requestConfirmation({ heading: t().confirmDdlOverwriteHeading, message: t().confirmDdlOverwriteMessage, runLabel: lineageDetached ? t().imageBeforeReviewPaintNew : t().imageBeforeReviewPaint,
				run: () => { void draw(); } });
			return;
		}
		await draw();
	}

	async function replay(options: { ddlEdit?: boolean;placementDraft?:string } = {}) {
		// Reserve the action before the parent/fallback awaits can yield.
		if (replayStarting) return;
		replayStarting = true;
		try { await replayOnce(options); }
		finally { replayStarting = false; }
	}
	async function replayOnce(options: { ddlEdit?: boolean;placementDraft?:string }) {
		if (!ddl || !hasDdlBody(ddl) || reloading) return;
		if (submitWouldRefine() && !(await confirmFallbackRefine(currentRefineParent()))) return;
		resetTargetScopedState();
		try {
			await ensureVisibleLineageParentId();
		} catch (cause) {
			reloadError = cause instanceof Error ? cause.message : String(cause);
			return;
		}
		const canvasAspectDerivation = pendingCanvasAspectDerivation;
		// A new root asked for by the author has no parent, however it is drawn.
		const shownNodeId = lineageDetached ? null : displayedHistoryItem?.lineage_node_id ?? result?.lineage_node_id ?? null;
		const replayParentNodeId = options.ddlEdit ? shownNodeId : canvasAspectDerivation?.parentNodeId ?? shownNodeId;
		// A DDL written for another ratio than this paper: its own declaration,
		// or, for an unedited saved work without one, the paper it was drawn on.
		// A work that records neither is drawn to the paper as before (DDL 26).
		const paperId = effectiveCanvasAspectId();
		const unedited = !options.ddlEdit && replayParentNodeId !== null && ddlGeneratedBaseline !== null && ddl === ddlGeneratedBaseline;
		const parentWorkId = displayedHistoryItem?.id ?? result?.history_id ?? null;
		const recordedWild = displayedHistoryItem?.render_wild ?? result?.render_wild ?? false;
		const parentAspectId = canvasAspectDerivation?.fromAspectId
			?? displayedHistoryItem?.render_canvas_aspect_id ?? result?.render_canvas_aspect_id ?? null;
		const imageOrigin = !!(displayedHistoryItem?.image_ddl ?? result?.image_ddl ?? pipelineView?.image_ddl);
		const savedLanguage = displayedHistoryItem?.instruction_lang_resolved ?? result?.instruction_lang_resolved;
		const ddlLanguage = unedited && parentWorkId
			? savedLanguage === 'ja' || savedLanguage === 'en' ? savedLanguage : 'auto'
			: resolveInstructionLang(ddl, instructionLangOf(getLang()));
		let declared: CanvasRatio | null;
		try {
			declared = imageOrigin ? null : await readDeclaredCanvasRatio(
				apiFetch, ddl, ddlLanguage, describeApiError);
		} catch (cause) {
			reloadError = cause instanceof Error ? cause.message : String(cause);
			return;
		}
		const fitBasis = declared ?? (unedited && parentAspectId ? canvasRatioOfAspect(parentAspectId) : null);
		const fitChoice = imageOrigin ? 'fit' : await chooseCanvasFit(fitBasis, paperId);
		if (fitChoice === null) return;
		if (fitChoice === 'fit' && unedited && replayParentNodeId && parentWorkId) {
			const abortController = new AbortController();
			replayAbortController = abortController;
			reloading = true; reloadError = null;
			try {
				await drawFittedSavedWork(replayParentNodeId, parentWorkId, paperId, abortController.signal);
				if (canvasAspectDerivation) pendingCanvasAspectDerivation = null;
				lineageDetached = false;
			} catch (e) {
				if (!abortController.signal.aborted) reloadError = e instanceof Error ? e.message : String(e);
			} finally {
				if (replayAbortController === abortController) replayAbortController = null;
				reloading = false;
			}
			return;
		}
		const replayKind: DerivationKind | null = options.ddlEdit && replayParentNodeId ? 'ddl_edit' : canvasAspectDerivation
			? 'canvas_aspect_change'
			: replayParentNodeId ? (ddlGeneratedBaseline !== null && ddl !== ddlGeneratedBaseline ? 'ddl_edit' : 'replay') : null;
		const replayDerivationMetadata = canvasAspectDerivation
			? { from_canvas_aspect: canvasAspectDerivation.fromAspectId, to_canvas_aspect: canvasAspectDerivation.toAspectId }
			: {};
		const abortController = new AbortController();
		replayAbortController = abortController;
		replayStopRequested = false;
		reloading = true; reloadError = null;
		const settlePicture = keepPicturedWork(true);
		let failed = false;
		displayedHistoryItem = null;
		deps.history().clearSelection();
		const replayInput = input;
		if (ddl !== ddlGeneratedBaseline && ddl !== imageBeforeReviewDdl()) unsavedDdl = ddl;
		elapsedStage1Ms = null; elapsedStage2Ms = null; elapsedTotalMs = 0;
		tokensInStage1 = null; tokensOutStage1 = null; tokensInStage2 = null; tokensOutStage2 = null;
		stageLabel = t().stageStructuring('');
		startTimer();
		try {
			const view = await authorDdl(ddl, {
				sourceText: replayInput,
				canvasAspectId: paperId,
				...(fitChoice === 'fit' ? { canvasFit: 'contain' as const }
					: fitChoice === 'stretch' ? { canvasFit: 'none' as const } : {}),
				lineageParentNodeId: replayParentNodeId,
				derivationKind: replayKind,
				derivationMetadata: replayDerivationMetadata,
				renderOverrides: wildOverride(replayParentNodeId ? recordedWild : currentOptions().wild === 'on'),
			}, abortController.signal,options.placementDraft);
			if (view.result) {
				if (canvasAspectDerivation) pendingCanvasAspectDerivation = null;
				lineageDetached = false;
			}
		} catch (e) {
			if (!replayStopRequested && !abortController.signal.aborted) {
				failed = true;
				reloadError = e instanceof Error ? e.message : String(e);
			}
		} finally {
			if (replayAbortController === abortController) replayAbortController = null;
			const stopped = replayStopRequested || abortController.signal.aborted;
			replayStopRequested = false;
			stopTimer();
			stageLabel = '';
			reloading = false;
			settlePicture(stopped ? 'stopped' : failed || !pipelineView?.document ? 'failed' : 'left');
		}
	}

	/** How a DDL written for another ratio is drawn on this paper (DDL 26):
	 *  fitted into it, drawn to it as before, or not drawn (null). A DDL with
	 *  no ratio to go by, or with the paper's, is drawn without asking. */
	function chooseCanvasFit(basis: CanvasRatio | null, paperId: CanvasAspectId, lost: readonly WritingField[] = []): Promise<'fit' | 'stretch' | 'inherit' | null> {
		const paper = canvasRatioOfAspect(paperId);
		if (!basis || !paper || sameCanvasRatio(basis, paper)) return Promise.resolve('inherit');
		const option = getCanvasAspectOption(paperId);
		return new Promise((resolve) => {
			deps.requestConfirmation({
				heading: t().canvasFitHeading,
				message: [t().canvasFitMessage(canvasRatioLabel(basis), `${option.label} ${option.ratio}`),
					...lossByGoingOn(lost, t())].join('\n'),
				runLabel: t().canvasFitRun,
				run: () => resolve('fit'),
				secondaryLabel: t().canvasFitStretch,
				secondaryRun: () => resolve('stretch'),
				cancelRun: () => resolve(null),
			});
		});
	}

	/** The saved work fitted into this paper from its saved Score (はめ込み,
	 *  2026-10-23): the Server draws it, and it is saved as the work's child.
	 *  The DDL stays as it is. */
	async function drawFittedSavedWork(parentNodeId: string, workId: string, paperId: CanvasAspectId, signal: AbortSignal): Promise<void> {
		const response = await apiFetch('/api/render-canvas-fit', {
			method: 'POST', signal, headers: { 'Content-Type': 'application/json' },
			body: JSON.stringify({ work_id: workId, canvas_aspect: paperId }),
		});
		if (!response.ok) {
			const data = await response.json().catch(() => ({})) as { detail?: unknown };
			throw new Error(describeApiError(data.detail, response.status));
		}
		const data = await response.json() as Partial<PaintResult> & Pick<PaintResult, 'svg' | 'score'> & { derivation_metadata?: Record<string, unknown> };
		const derivationMetadata = data.derivation_metadata ?? { to_canvas_aspect: paperId };
		const fitted = {
			...(result ?? {}), ...data,
			history_id: null, history_at: null, lineage_node_id: null,
			lineage_parent_node_id: parentNodeId,
			derivation_kind: 'canvas_fit', derivation_metadata: derivationMetadata,
		} as PaintResult;
		result = fitted;
		const source = trimBatchWhitespace(input);
		const saved = await deps.pushHistory({
			...fitted,
			input: source, ddl: ddl ?? '', score: fitted.score, svg: fitted.svg, at: Date.now(),
			elapsed_ms: 0, tokens_in: null, tokens_out: null,
		} as Iteration, {
			sourceText: source, countGeneration: true, selectSaved: true,
			lineageParentNodeId: parentNodeId, derivationKind: 'canvas_fit', derivationMetadata,
		});
		if (saved?.lineage_node_id && result === fitted) {
			result = { ...fitted, history_id: saved.id, history_at: saved.at, lineage_node_id: saved.lineage_node_id, description_hash: saved.description_hash };
			// The canvas shows the child now: it is the work named, and the next parent.
			displayedHistoryItem = deps.history().items.find((item) => item.id === saved.id) ?? saved;
			forkFromShownWork();
		}
	}

	/** New work. Clearing a text batch also drops its resume panel for good in
	 *  this browser, so that one asks first (author, 2026-11-05). Otherwise it
	 *  asks only when the author's unsaved writing would go. */
	function clearInput() {
		if (inputMode === 'batch' && imageFolder.source !== 'image' && batch.textFile) {
			afterLeavingWriting(batch.writingLostByRemovingTextFile(), clearInputNow);
			return;
		}
		if (inputMode === 'batch' && imageFolder.source !== 'image' && (batch.resume || batch.interrupted)) {
			deps.requestConfirmation({ heading: t().clearInputBtn, message: t().batchClearResumeConfirm, runLabel: t().clearInputBtn,
				destructive: true, run: clearInputNow });
			return;
		}
		const tab = inputMode === 'batch' && imageFolder.source === 'image' ? 'folder' : inputMode;
		afterLeavingWriting(writingLostByNew(currentUnfinishedWriting(), tab), clearInputNow);
	}

	/** A new work whose description is an example the author chose. Nothing is drawn.
	 *  The text is the program's, so leaving it as it is loses no writing. */
	function startFromExample(text: string, started: () => void): void {
		afterLeavingWriting(writingLostByNew(currentUnfinishedWriting(), 'single'), () => {
			clearInputNow();
			input = settledInput = text;
			started();
		});
	}

	/** The displayed work is gone (in the trash or deleted) and no other takes its
	 *  place. What the author has unfinished stays in its box, belonging to no
	 *  work: the next drawing from it is a new work, not a child of the lost one. */
	function dropDisplayedWork(): void {
		const kept = currentUnfinishedWriting();
		letBoxesGo();
		resetTargetScopedState();
		pipelineController.clear();
		pendingCanvasAspectDerivation = null;
		if (!kept.includes('instructions')) { ddl = null; ddlGeneratedBaseline = null; unsavedDdl = null; }
		adoptSketch(null, null);
		thinking = null;
		result = null;
		displayedHistoryItem = null;
		deps.history().clearSelection();
	}

	/** What the author has unfinished when the session ends by itself, with the
	 *  work it belongs to. Read it before the sign-out clears the page. */
	function writingToKeep(): KeptWriting {
		const kept = currentUnfinishedWriting(true), has = (field: WritingField) => kept.includes(field);
		return {
			fields: kept,
			workId: deps.workOnCanvas()?.id ?? result?.history_id ?? null,
			newRoot: !lineageDetached ? null : detachedByPicture ? 'picture' : 'author',
			inputMode,
			description: { text: input, settled: settledInput },
			instructions: has('instructions') ? { text: ddl, settled: ddlGeneratedBaseline, unsaved: unsavedDdl } : null,
			sourceNote: has('sourceNote') || has('picture') ? { text: imageProvenance, settled: settledProvenance, typed: imageProvenanceTyped } : null,
			picture: imageFile && (has('sourceNote') || has('picture')) ? { file: imageFile, drawn: imageDrawn } : null,
			folder: has('folder') ? [...imageFolder.pictures] : null,
			batch: has('batch') || batch.textFile ? batch.input : null,
			batchFile: batch.textFile,
			batchFileStarted: batch.textFileStarted,
			choices: JSON.stringify(drawChoices) === JSON.stringify(settledChoices) ? null
				: { chosen: copyDrawDefaults(drawChoices), settled: settledChoices },
			paper: pendingCanvasAspectDerivation && { ...pendingCanvasAspectDerivation },
		};
	}

	/** Puts that writing back once its author signed in again. `opened`: its work
	 *  is on the canvas again; otherwise the writing belongs to no work. */
	function putWritingBack(kept: KeptWriting, opened: boolean): void {
		if (!opened) dropDisplayedWork();
		else if (kept.newRoot === 'author' || (kept.newRoot && kept.instructions)) {
			detachLineage();
			detachedByPicture = kept.newRoot === 'picture';
		}
		inputMode = kept.inputMode;
		input = kept.description.text;
		settledInput = kept.description.settled;
		if (kept.instructions) {
			ddl = kept.instructions.text;
			// As an edit of the opened work, they are compared with the work's own.
			if (!opened) {
				ddlGeneratedBaseline = kept.instructions.settled;
				unsavedDdl = kept.instructions.unsaved;
			}
		}
		if (kept.sourceNote) {
			imageProvenance = kept.sourceNote.text;
			settledProvenance = kept.sourceNote.settled;
			imageProvenanceTyped = kept.sourceNote.typed;
		}
		if (kept.picture) {
			// The upload ended with the session, so the file is sent to the Server again.
			void selectImage(kept.picture.file);
			imageDrawn = kept.picture.drawn;
		}
		if (kept.folder) {
			imageFolder.pick(kept.folder);
			void refreshImageBatchResume();
		}
		if (kept.batch !== null) deps.batch.input = kept.batch;
		if (kept.batchFile) {
			batch.textFile = kept.batchFile;
			batch.textFileStarted = kept.batchFileStarted ?? false;
		}
		if (kept.choices) {
			// The opened work's own choices may still be on their way.
			adoptSequence += 1;
			drawChoices = copyDrawDefaults(kept.choices.chosen);
			settledChoices = copyDrawDefaults(kept.choices.settled);
			for (const tab of Object.keys(drawDefaults) as DrawTab[]) {
				drawChoices[tab].placement = settledChoices[tab].placement = drawDefaults[tab].placement;
			}
		}
		if (opened && kept.paper) pendingCanvasAspectDerivation = kept.paper;
	}

	/** Nobody is signed in: nothing written or shown here is left for the next account. */
	function clearForSignedOut(): void {
		if (demo.running) stopDemo();
		// The ends of the runs find nothing to put back and say nothing.
		submitStopRequested = loading;
		submitAbortController?.abort();
		replayStopRequested = reloading;
		replayAbortController?.abort();
		clearImage();
		imageFolder.forget();
		deps.batch.forget();
		runBoxes = null;
		input = settledInput = DEFAULT_INPUT;
		adoptSketch(null, null);
		resetWorkOutput();
	}

	function clearInputNow() {
		letBoxesGo();
		drawChoices[activeDrawTab()] = copyDrawOptions(drawDefaults[activeDrawTab()]);
		settledChoices[activeDrawTab()] = copyDrawOptions(drawDefaults[activeDrawTab()]);
		if (inputMode === 'single') input = settledInput = '';
		if (inputMode === 'batch') {
			if (imageFolder.source === 'image') imageFolder.clearInput();
			else if (batch.textFile) batch.removeTextFile();
			else batch.clearInput();
		}
		if (inputMode === 'image') clearImage();
		sketchText = null;
		sketchSource = null;
		sketchState = null;
		resetWorkOutput();
	}

	function resetWorkOutput(keepPicture = false) {
		resetTargetScopedState();
		pipelineController.clear();
		pendingCanvasAspectDerivation = null;
		ddl = null;
		ddlGeneratedBaseline = null;
		unsavedDdl = null;
		thinking = null;
		if (!keepPicture) result = null;
		stage1UserPrompt = '';
		error = null;
		reloadError = null;
		deps.showCanvas();
		elapsedStage1Ms = null;
		elapsedStage2Ms = null;
		elapsedTotalMs = 0;
		tokensInStage1 = null;
		tokensOutStage1 = null;
		tokensInStage2 = null;
		tokensOutStage2 = null;
		displayedHistoryItem = null;
		deps.history().clearSelection();
		canvasViewport.fit();
	}
	const showingDemo = $derived(activeRunMode === 'demo' || (result !== null && result === demo.latestResult && displayedHistoryItem === null));
	return {
		get showingDemo() { return showingDemo; },
		get instructionLang() { return instructionLang; },
		get limitNotesShown() { return limitNotesToShow(result); },
		get singleRunning() { return (activeRunMode === 'single' && loading) || reloading; },
		get pipelineView() { return pipelineView; },
		/** The run whose end is explained to the author, also after its work was opened again. */
		get endedRunView() { return endedRun ?? pipelineView; },
		get pipelineBusy() { return pipelineBusy; },
		get pipelineActionError() { return pipelineActionError; },
		get descriptionLocked() { return descriptionLocked; },
		get pipelinePatch() { return pipelinePatch(pipelineView); },
		get pipelineDiagnostics() { return pipelineDiagnostics(pipelineView, displayedHistoryItem?.pipeline_diagnostics); },
		get pipelineDiagnosticsUnavailable() {
			return pipelineView === null
				&& displayedHistoryItem?.data_warnings?.includes('pipeline_diagnostics_invalid') === true;
		},
		get canSubmit() { return canSubmit; },
		/** Whether the picture on the canvas is only waiting for a run to replace it. */
		get runHoldsPicture() { return runPicture !== null && result === runPicture; },
		get nextDrawParentNodeId() { return nextDrawParentNodeId(); },
		get currentInstructionText() {
			// The caption belongs to the picture, also while a run draws over it.
			if (result?.image_ddl || (picturedWork ?? pipelineView)?.image_ddl) return '';
			if (displayedHistoryItem?.input) return displayedHistoryItem.input;
			if (showingDemo && (!result || result === demo.latestResult)) return demo.generatedPrompt;
			if (picturedWork?.input) return picturedWork.input;
			if (inputMode === 'batch' || activeRunMode === 'batch') return batch.latestPrompt;
			return input;
		},
		get interpretFallbackReason() { return interpretFallbackReason; },
		get composeFallbackRaw() { return composeFallbackRaw; },
		get composeFallbackDrawnReason() { return composeFallbackReason(composeFallbackRaw); },
		get composeFallbackRecord() { return composeFallbackState(composeFallbackRaw); },
		get statusDdlOrigin() { return (picturedWork?.display_label ?? null) === 'DDL'; },
		get stage1ModelLabel() {
			return modelDisplayName(tabModelRef('stage1'), deps.models.available(), deps.models.stage1Provider());
		},
		get stage2ModelLabel() {
			return modelDisplayName(tabModelRef('stage2'), deps.models.available(), deps.models.stage2Provider());
		},
		get inputMode() { return inputMode; },
		set inputMode(value) { inputMode = value; },
		get imageProvenance() { return imageProvenance; },
		set imageProvenance(value) { imageProvenance = value; },
		/** The source note of an opened work, which is not the author's writing here. */
		showImageProvenance: (text: string) => { imageProvenance = settledProvenance = text; },
		get uploadedImage() { return uploadedImage; },
		get imageFileName() { return imageFileName; },
		get imageUploading() { return imageUploading; },
		get imageRunning() { return imageRunActive || (reloading && !!(displayedHistoryItem?.image_ddl ?? result?.image_ddl)); },
		get imageCanvasAspectId() { return currentOptions().canvas_aspect; },
		set imageCanvasAspectId(value) { if (currentOptions().canvas_aspect !== value) invalidateWorkOptions(); currentOptions().canvas_aspect = value; },
		get drawOptions() { return currentOptions(); },
		tabModelRef,
		drawingConditionModelName,
		tabCatalogSelection,
		get batchTextOptions() { return drawChoices.batch_text; },
		get drawDefaults() { return drawDefaults; },
		setDrawDefaults,
		resetDrawDefaultsOwner: () => { defaultsOwner = null; },
		beginWorkOptions,
		invalidateWorkOptions,
		adoptWorkOptions,
		get imageBeforeReviewDdl() { return imageBeforeReviewDdl(); },
		replayImageBeforeReview,
		selectImage,
		submitImage,
		requestSubmitImage,
		imageFolder,
		runImageFolder,
		clearImage,
		noteImageProvenanceTyped: () => { imageProvenanceTyped = true; },
		get unfinishedWriting() { return currentUnfinishedWriting(); },
		settleWriting,
		get input() { return input; },
		set input(value) { input = value; },
		get stage1UserPrompt() { return stage1UserPrompt; },
		set stage1UserPrompt(value) { stage1UserPrompt = value; },
		get loading() { return loading; },
		set loading(value) { loading = value; },
		get activeRunMode() { return activeRunMode; },
		set activeRunMode(value) { activeRunMode = value; },
		// The composition reading and the laws stage name themselves while they run, on both drawing paths.
		get stageLabel() { return runningStageLabel(stageLabel, activeRunAttempt, t()); },
		set stageLabel(value) { stageLabel = value; },
		get error() { return error; },
		set error(value) { error = value; },
		get reloading() { return reloading; },
		set reloading(value) { reloading = value; },
		get reloadError() { return reloadError; },
		set reloadError(value) { reloadError = value; },
		get replayComparison() { return replayComparison; },
		set replayComparison(value) { replayComparison = value; },
		get ddl() { return ddl; },
		set ddl(value) { ddl = value; },
		get ddlGeneratedBaseline() { return ddlGeneratedBaseline; },
		set ddlGeneratedBaseline(value) { ddlGeneratedBaseline = value; },
		get thinking() { return thinking; },
		set thinking(value) { thinking = value; },
		get result() { return result; },
		set result(value) { result = value; },
		get sketchMode() { return currentOptions().sketch; },
		set sketchMode(value) { if (currentOptions().sketch !== value) invalidateWorkOptions(); currentOptions().sketch = value; },
		get drawRoute() { return currentOptions().route; },
		selectDrawRoute,
		get compositionMode() { return currentOptions().composition; },
		selectCompositionMode,
		get sketchText() { return sketchText; },
		set sketchText(value) { sketchText = value; },
		get sketchSource() { return sketchSource; },
		set sketchSource(value) { sketchSource = value; },
		get sketchState() { return sketchState; },
		set sketchState(value) { sketchState = value; },
		get lineageDetached() { return lineageDetached; },
		set lineageDetached(value) { lineageDetached = value; detachedByPicture = false; },
		get pendingCanvasAspectDerivation() { return pendingCanvasAspectDerivation; },
		set pendingCanvasAspectDerivation(value) { pendingCanvasAspectDerivation = value; },
		get elapsedStage1Ms() { return elapsedStage1Ms; },
		set elapsedStage1Ms(value) { elapsedStage1Ms = value; },
		get elapsedStage2Ms() { return elapsedStage2Ms; },
		set elapsedStage2Ms(value) { elapsedStage2Ms = value; },
		get elapsedTotalMs() { return elapsedTotalMs; },
		set elapsedTotalMs(value) { elapsedTotalMs = value; },
		get liveMs() { return liveMs; },
		get tokensInStage1() { return tokensInStage1; },
		set tokensInStage1(value) { tokensInStage1 = value; },
		get tokensOutStage1() { return tokensOutStage1; },
		set tokensOutStage1(value) { tokensOutStage1 = value; },
		get tokensInStage2() { return tokensInStage2; },
		set tokensInStage2(value) { tokensInStage2 = value; },
		get tokensOutStage2() { return tokensOutStage2; },
		set tokensOutStage2(value) { tokensOutStage2 = value; },
		get displayedHistoryItem() { return displayedHistoryItem; },
		set displayedHistoryItem(value) { displayedHistoryItem = value; },
		get activeRunTokensIn() { return activeRunTokensIn; },
		get activeRunTokensOut() { return activeRunTokensOut; },
		get activeRunAttempt() { return activeRunAttempt; },
		get activeRunProgress() { return activeRunProgress; },
		refreshImageBatchResume,
		sketchTextFor,
		adoptSketch,
		currentRefineParent,
		submitWouldRefine,
		confirmFallbackRefine,
		chooseCanvasFit,
		addTokens,
		paintTokensIn,
		paintTokensOut,
		startTimer,
		stopTimer,
		paintOne,
		pipelineCompatibilityError,
		authorDescription,
		authorDdl,
		selectHistoryAuthority,
		showSavedWorkNumbers,
		beginNewAuthoring,
		forkFromShownWork,
		detachLineage,
		forkPipelineDescription,
		approvePipelinePatch,
		declinePipelinePatch,
		cancelInterruptedSend,
		startDemo,
		stopDemo,
		requestSubmit,
		submit,
		submitBatch,
		stopBatch,
		stopReplay,
		stopDdlRender,
		cancelPipelineRun,
		keepWriting,
		startRun,
		dropDisplayedWork,
		writingToKeep,
		putWritingBack,
		clearForSignedOut,
		replay,
		clearInput,
		startFromExample,
	};
}

export type WorkState = ReturnType<typeof createWorkState>;
