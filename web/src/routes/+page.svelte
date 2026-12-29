<script module lang="ts">
	declare const __APP_VERSION__: string;
	declare const __BUILD_NUMBER__: string;
	declare const __BUILD_DATE__: string;
</script>

<script lang="ts">
 import {Placements} from '$lib/features/ddl-editor/placements.svelte';
	import { onDestroy, onMount, setContext, tick, untrack } from 'svelte';
	import { NoticeReader, EMPTY_NOTICE_STATE, type NoticeState } from '$lib/third-party-notices';
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import ThirdPartyNoticesDialog from '$lib/components/ThirdPartyNoticesDialog.svelte';
	import { pipelineDescription } from '$lib/description-labels';
	import { trimBatchWhitespace } from '$lib/features/batch/batch-lines';
	import { placementRequest, type Placement, type Span } from '$lib/features/ddl-editor/placement-states';
	import { highlightDDL } from '$lib/highlight';
	import type { ImportedPlugin } from '$lib/features/ddl-editor/ddl-import';
	import { clearDdlDraft, ddlDraftKey } from '$lib/features/ddl-editor/ddl-draft';
	import { ddlModelRefusal, redrawsAfterChoice } from '$lib/features/ddl-editor/model-refusal';
	import type { CompletionRangeWork } from '$lib/features/ddl-editor/completion-range-states';
	import { stableCompletionWork } from '$lib/features/ddl-editor/completion-range-states';
	import { ddlWorkKey } from '$lib/features/ddl-editor/work-key';
	import { pluginDisplayName } from '$lib/plugin-names';
	import { hydrateSaijiki, hydrateSaijikiEn, hydrateSaijikiBundles, type SaijikiBundle } from '$lib/saijiki';
	import { localizePreview } from '$lib/saijiki-surface';
	import { saijikiPreviewEntry } from '$lib/saijiki-preview-loader';
	import { instructionLangOf, resolveInstructionLang, type ResolvedInstructionLang } from '$lib/instructionLang';
	import AppRail from '$lib/components/AppRail.svelte';
	import AuthPanel from '$lib/components/AuthPanel.svelte';
	import { SettingSaveNotice, type SavedSetting } from '$lib/features/session/setting-save-notice';
	import { CopyOutcome } from '$lib/copy-outcome.svelte';
	import { DESCRIPTION_WINDOW, type DescriptionEdit, type DescriptionWindow } from '$lib/features/work/description-window';
	import WorkEditDialog from '$lib/components/WorkEditDialog.svelte';
	import { KeptOverExpiry } from '$lib/features/session/kept-over-expiry.svelte';
	import type { KeptWriting } from '$lib/features/work/state.svelte';
	import { GrabSession } from '$lib/features/grab/session.svelte';
	import { loadPicture } from '$lib/features/grab/picture';
	import { grabBlockedBy, grabLostText } from '$lib/features/grab/words';
	import type { DdlEditorEdit } from '$lib/features/ddl-editor/ddl-draft';
	import CanvasPanel from '$lib/components/CanvasPanel.svelte';
	import { CanvasViewportState } from '$lib/features/canvas/viewport-state.svelte';
	import { createRefinementCoordinator } from '$lib/features/canvas/refinement-coordinator.svelte';
	import { applyMeterSwitches, registerMeterTransport } from '$lib/descriptionMeter.svelte';
	import { acknowledgeUploadNotice, applyImageUploadNotice, forgetUploadNotice, uploadNoticeDue } from '$lib/features/image-provenance/upload-notice';
	import { RefinementSessionState } from '$lib/features/canvas/refinement-session.svelte';
	import { PipelineApi, PipelineApiError } from '$lib/features/pipeline/api';
	import { STOP_NOTICE, StopNotice } from '$lib/features/pipeline/stop-notice';
	import { LineageQueryState, LineageBrowsingState } from '$lib/features/history/lineage-state.svelte';
	import { makeSavedWorkExportActions } from '$lib/features/export/saved-work-actions';
	import type { LineageNode } from '$lib/features/history/types';
	import ConfirmDialog from '$lib/components/ConfirmDialog.svelte';
	import type { Confirmation } from '$lib/confirmation';
	import { CanvasWork } from '$lib/features/history/canvas-work.svelte';
	import { askBeforeUnload } from '$lib/features/work/page-leave';
	import { WorkTitleEdit } from '$lib/features/work-title/edit.svelte';
	import { leaveQuestion, writingLostByOpening, writingLostByRun, type WritingField } from '$lib/features/work/unfinished-writing';
	import { holeCompletionIssues } from '$lib/features/pipeline/hole-completion';
	import { normalizeSketchGrain, sketchGrainLabel, sketchModeLabel, sketchModeOf, sketchStateNote, type SketchMode } from '$lib/sketch';
	import { readingStateNote } from '$lib/draw-route';
	import { composeFallbackValue } from '$lib/composeFallback';
	import DdlViewer from '$lib/components/DdlViewer.svelte';
	import { type CoreRange, type RangePreview } from '$lib/composition-ranges';
	import HistoryStrip from '$lib/components/HistoryStrip.svelte';
	import InputPanel from '$lib/components/InputPanel.svelte';
	import DemoPanel from '$lib/components/DemoPanel.svelte';
	import ModelCardPicker from '$lib/components/ModelCardPicker.svelte';
	import CanvasAspectPlugin from '$lib/components/CanvasAspectPlugin.svelte';
	import SketchSelect from '$lib/components/SketchSelect.svelte';
	import PipelineStatus from '$lib/components/PipelineStatus.svelte';
	import RunStatus from '$lib/components/RunStatus.svelte';
	import Tooltip from '$lib/components/Tooltip.svelte';
	import { toggleHistoryStripField } from '$lib/historyStripFields';
	import { modelDisplayName, modelShortName, modelStripName, qualifiedModelRef, splitModelReference, type Provider, type ProviderGroup, type ModelLabel } from '$lib/models';
	import { setModelLabelTable, setRecommendationTierTable } from '$lib/modelMeta';
	import { clearChatGPTReferences, clearModelReferences, configureModelReferences, disableModelReferences, loadModelReferences, refreshModelReferences, type ReferenceQuery } from '$lib/modelReferences';
	import { t, getLang, initLang } from '$lib/i18n/index.svelte';
	import { initMascot } from '$lib/mascot.svelte';
	import { FALLBACK_CATALOG, catalogById, catalogNameplate, type ColorCatalog, type ColorCatalogsResponse } from '$lib/colors';
	import { describeApiErrorDetail, describeDrawingApiErrorDetail } from '$lib/apiError';
	import { modelReadiness } from '$lib/model-readiness';
	import { createApiFetch } from '$lib/transport/api-fetch';
	import { registerPageApiFetch } from '$lib/transport/page-api-fetch';
	import { createSessionState, type UserItem, type UserModelSettings } from '$lib/features/session/state.svelte';
	import { createWorkState } from '$lib/features/work/state.svelte';
	import { createSettingsController } from '$lib/features/settings/state.svelte';
	import { createExampleTexts } from '$lib/features/examples/examples.svelte';
	import ExamplePicker from '$lib/features/examples/ExamplePicker.svelte';
	import { newPngTemplate, patchExportTemplate, readExportTemplates, writeExportTemplates, type ExportTemplate } from '$lib/exportTemplates';
	import { loadSettingsDefaults, loadedSettingsDefaults } from '$lib/settings-defaults';
	import { BatchTextFileError } from '$lib/features/batch/text-file';
	// Persisted settings: one feature, one file.  Adding a setting must not send
	// every branch back into this file -- see lib/features/*/settings.svelte.ts.
	import { colorCatalogSettings } from '$lib/features/color-catalog/settings.svelte';
	import { bindDescribePanelPersist, describePanelSettings } from '$lib/features/describe-panel/settings.svelte';
	import CompositionSection from '$lib/features/composition-record/CompositionSection.svelte';
	import { ThingLinks } from '$lib/features/composition-record/things.svelte';
	import { inheritedOf, shownRecordOf } from '$lib/features/composition-record/record';
	import { asksItsLineage, heldBy, thingsMovedByHand } from '$lib/features/history/hand-moves';
	import { bindGenerationInfoSettingsPersist } from '$lib/features/canvas/generation-info-settings.svelte';
	import { bindAutoTitleSettingsPersist } from '$lib/features/work-title/auto-title-settings.svelte';
	import { bindCaptionSettingsPersist, captionSettings } from '$lib/features/canvas/caption-settings.svelte';
	import { bindTextSizePersist, textSizeSettings } from '$lib/features/appearance/text-size.svelte';
	import { bindColorCatalogFallback } from '$lib/features/color-catalog/render';
	import { AUTO_CATALOG_ID, bindColorCatalogRenderState, colorCatalogOverride, resolveCatalogId } from '$lib/features/color-catalog/render';
	import { renderSettingsPayload } from '$lib/features/render-payload';
	import { type PaintResult } from '$lib/features/run/current-work';
	import { loadPersistedSettings } from '$lib/features/persisted-settings';
	import { applyUserSettings, collectUserSettings } from '$lib/features/user-settings';
	import { BatchState } from '$lib/features/batch/state.svelte';
	import { DemoState } from '$lib/features/demo/state.svelte';
	import { demoInstructionModelGroups, type DemoSettings } from '$lib/demo';
	import { resumedComposition, resumedWild, type BatchRunConditions } from '$lib/features/batch/resume';
	import { loadBatchSavedWork } from '$lib/features/batch/saved-work';
	import { LEGACY_WILD_DEFAULT_KEY, recordedKotei, type DrawDefaults, type DrawOptions, type DrawTab, type RecordedDrawOptions } from '$lib/features/draw-options';
	import { bindWildRenderState, wildOverride } from '$lib/features/wild/render';
	import { exportSettings } from '$lib/features/export/settings.svelte';
	import { imageProvenanceSettings } from '$lib/features/image-provenance/settings.svelte';
	import { downloadCard, fetchCardPng } from '$lib/cardExport';
	import { browserClipboardEnvironment, ClipboardCopyRefused, clipboardUnavailableReason, writePngToClipboard } from '$lib/clipboardExport';
	import { rasterizeSvgToPng } from '$lib/features/export/download';
	import { fetchWatermarkedSvg, stampPngWithWatermark } from '$lib/watermarkExport';
	import { createModelInspection } from '$lib/features/model-inspection/state.svelte';
	import { resultLogSettings } from '$lib/features/result-log/settings.svelte';
	import { batchFailureReportStore } from '$lib/features/batch/failure-report.svelte';
	import {
		canvasAspectOptions as readCanvasAspectOptions,
		getCanvasAspectOption,
		installCanvasFormatRegistry,
		normalizeCanvasAspectId,
		type CanvasAspectId,
		type CanvasAspectOption,
		type CanvasFormatRegistryResponse,
	} from '$lib/plugins/system/canvas-aspect';
	import { readDeclaredCanvasRatio } from '$lib/canvas-ratio-api';
	import {
		type HistoryItem,
		type Score
	} from '$lib/historyManagerState.svelte';
	import {
		HISTORY_EXTERNAL_REFRESH_MS,
		HistoryBrowsingState,
		type HistoryClearedFilter,
		type HistoryStarProjection
	} from '$lib/features/history/browsing-state.svelte';
	import { HistoryMutationError, HistoryMutations, type HistoryBulkMutationPath } from '$lib/features/history/mutations';
	import type { LibraryModelFilter } from '$lib/features/library/model-filter';
	import { saveHistoryItem, type SaveHistoryOptions } from '$lib/features/history/save';
	import { replayHistoryItem as replaySavedHistoryItem, saveReplayComparison, type ReplaySource } from '$lib/features/history/replay';
	import { projectHistoryCurrentWork } from '$lib/features/history/current-work';
	import {
		focusSavedLineageChild,
		saveLineageNote as saveSavedLineageNote
	} from '$lib/features/history/lineage-actions';
	import { hashDigest } from '$lib/hashIdentity';
	import { setThumbnailHidpi } from '$lib/thumbnailSource';
	import { helpUrl } from '$lib/help';

	// Injected by vite.config from web/APP_VERSION, the single source shared with
	// the server (/api/info) and the CLI. Never write the version here again.
	const APP_VERSION = __APP_VERSION__;
	let bindingProtocolVersion = $state<string | null>(null);
	const REPOSITORY_URL = 'https://github.com/oikawas/inku-lang';
	// vite.config embeds BUILD_NUMBER's mtime. Treat an unreadable value as null.
	const buildDateLabel = $derived.by(() => {
		const stamp = new Date(__BUILD_DATE__);
		if (Number.isNaN(stamp.getTime())) return null;
		return stamp.toLocaleString(getLang() === 'ja' ? 'ja-JP' : 'en-US', { dateStyle: 'medium', timeStyle: 'short' });
	});
	type Iteration = HistoryItem;
	type BatchPaintResult = PaintResult & { ddl: string; thinking: string | null };

	type PluginEntry = {
		qualified_name: string;
		word_id?: string;
		word_kind?: 'object' | 'scene';
		surface_ja?: string[];
		surface_en?: string[];
		note_ja: string;
		note_en: string;
		written_ja?: string;
		written_en?: string;
		// A package installed from the Web gives the DDL call its check drew.
		example_ja?: string;
		example_en?: string;
		// Where the drawing baked from this word's own expansion is served,
		// shared by both languages the way the built-in previews share theirs.
		// "" when the document ships none at that scale.
		preview_url?: string;
		preview_url_2x?: string;
	};
	type CopyKind = 'sketch' | 'stage1' | 'composition' | 'laws' | 'colors' | 'reading' | 'stage2' | 'score';
	const copies = new CopyOutcome();
	let previousInputMode = $state<'single' | 'image' | 'batch'>('single');
	type TextDiffPart = { kind: "same" | "removed" | "added"; text: string };
	const refinementSession = new RefinementSessionState(undefined, (id, revision) =>
		new PipelineApi(apiFetch).discard(id, revision));
	let historyStarredFilterNotice = $state<string | null>(null);
	let historyStarredFilterNoticeTimer: number | null = null;

	// ── UI ──────────────────────────────────────────────────
	let windowWidth  = $state(1200);
	let windowHeight = $state(800);
	let saijikiOpen  = $state(false);
	let activeSaijikiPreview = $state<SaijikiPreview | null>(null);
	// DDL editor dialog (new / edit), shared by the Description-tab new button and lineage card menu.
	let ddlDialogOpen = $state(false);
	let ddlDialogMode = $state<'new' | 'edit'>('new');
	let ddlDialogNode = $state<LineageNode | null>(null);
	let ddlDialogInitial = $state('');
	let ddlDialogRestored = $state.raw<DdlEditorEdit | null>(null);
	let ddlDialogReturnFocus = $state<HTMLElement | null>(null);
	let ddlDialogDrawing = $state(false);
	let ddlDialogError = $state<string | null>(null);
	let ddlDialogComponent = $state<{ redraw: () => Promise<void>; editToKeep: () => DdlEditorEdit | null } | null>(null);
	// A DDL editor draw the Server refused its model for (model_not_offered):
	// the model picker is open over the dialog, and a new choice draws again.
	let ddlModelSelection = $state(false);
	let ddlRefusedModel: string | null = null;
	let appInfoOpen = $state(false);
	let noticesOpen = $state(false);
	let noticeState = $state<NoticeState>(EMPTY_NOTICE_STATE);
	let noticesButton = $state<HTMLButtonElement>();
	let noticeReader: NoticeReader | null = null;
	function openNotices() {
		noticeReader?.dispose();
		noticeState = EMPTY_NOTICE_STATE;
		noticeReader = new NoticeReader(fetch, (state) => { noticeState = state; });
		noticesOpen = true;
		void noticeReader.load();
	}
	function closeNotices() {
		noticeReader?.dispose();
		noticeReader = null;
		noticesOpen = false;
		void tick().then(() => { if (noticesButton?.isConnected) noticesButton.focus(); });
	}
	onDestroy(() => noticeReader?.dispose());
	let leftPanelCollapsed = $state(false);
	let userMenuOpen = $state(false);
	let catalogOpen  = $state(false);
	let canvasAspectMenuOpen = $state(false);
	let canvasAspectOptions = $state<CanvasAspectOption[]>(readCanvasAspectOptions());
	let catalogSelectionSnapshot = $state<string | null>(null);
	let instructionCaptionVisible = $state(true);
	let outputTab    = $state<'canvas' | 'refine' | 'lineage'>('canvas');
	const canvasViewport = new CanvasViewportState();
	type ModelSelectionSnapshot = {
		stage1Provider: Provider;
		stage1Model: string;
		stage2Provider: Provider;
		stage2Model: string;
		visionProvider: Provider;
		visionModel: string;
	};
	let modelSelectionSnapshot = $state<ModelSelectionSnapshot | null>(null);
	let modelSelectionAllowVision = $state(true);
	let modelSelectionVisionOnly = $state(false);
	let modelSelectionForDrawing = false;
	let modelSelectionOwner: string | undefined;
	let modelSelectionReference: string | null = null;
	let modelSelectionEdited = false;
	let pendingModelSettings: { owner: string; values: UserModelSettings } | null = null;
	let refinementModelSelection = $state(false);
	let acceptRefinementModel: ((model: string) => void) | null = null;
	// The Server config supplies the candidate-grid cap so it tracks render slots;
	// apiFetch handles 503 retries when other work temporarily occupies a slot.
	let renderFanoutLimit = $state(4);
	let developerMode = $state(false);
	// This server belongs to one person and signs them in by itself. The doors
	// that lead nowhere when there is nobody else to be -- signing out, above
	// all -- are dropped; the way back to a multi-user server (changing the
	// password) is deliberately kept.
	let singleUserMode = $state(false);
	let chatgptPlanAvailable = $state(false);
	// The subscriber's usage page, from the Server's sign-in services (the core's descriptor).
	let chatgptUsageUrl = $state<string | null>(null);
	let modelCatalogOwner = $state<string | undefined>();
	let modelCatalogRequest = 0;
	// The work whose guest list is open, if any. Sharing is offered only when
	// there is somebody to share with: a single-user server is one person's own,
	// so the button is withheld there rather than opening onto an empty list.
	let shareTarget = $state<HistoryItem | null>(null);
	let aclShareStatus = $state<Record<string, boolean>>({});
	let groupShareStatus = $state<Record<string, boolean>>({});
	let currentRenderEngineVersion = $state<string | null>(null);
	let currentOnpuEngineVersion = $state<string | null>(null);
	let currentDdlVersion = $state<string | null>(null);
	let currentDdlEngineVersion = $state<string | null>(null);
	let currentScoreVersion = $state<string | null>(null);
	let exportTemplates = $state<ExportTemplate[]>([]);
	let exportTemplateStatus = $state<string | null>(null);

	// DOM refs for outside-click handling
	let userMenuWrapEl = $state<HTMLDivElement | null>(null);

	type SaijikiPreview = {
		categoryKey: string;
		word: string;
		canonicalWord: string;
		effect: string;
		example: string;
		svg: string;
		/** Raster artwork, served by its own route. Set for plugin words;
		    built-in words carry their drawing in `svg` instead. */
		image?: string;
		image2x?: string;
	};

	// Entries are keyed by the Japanese surface. The caller pairs the two
	// display lists by position to derive the canonical word, an invariant the
	// saijiki table holds and server tests lock (test_saijiki_api.py).
	function saijikiPreview(categoryKey: string, canonicalWord: string, word: string, wordLang: ResolvedInstructionLang): SaijikiPreview {
		const uiLang = instructionLangOf(getLang());
		const base = {
			categoryKey,
			word,
			canonicalWord,
			effect: uiLang === 'ja' ? '記述の解釈に影響する語彙です。' : 'A vocabulary word that shapes how the description is read.',
			example: '',
			svg: '',
		};
		// The effect is prose for the reader and the example is a fragment of
		// DDL, so the two do not follow the same language when the DDL is not in
		// the UI's -- see localizePreview.
		const generated = categoryKey === 'ji' ? undefined : saijikiPreviewEntry(canonicalWord);
		if (generated) return { ...base, ...localizePreview({ example: generated.example_ja, exampleEn: generated.example_en }, { uiLang, wordLang }), svg: generated.svg };
		const lineSvg = () => '<svg viewBox="0 0 180 92" aria-hidden="true"><rect width="180" height="92" rx="6" fill="#fffdf8"/><path d="M22 56 C56 26 95 76 158 38" fill="none" stroke="#2b2b2b" stroke-width="5" stroke-linecap="round"/></svg>';
		const fallbackExamples: Record<string, { example: string; exampleEn: string }> = {
			点: { example: '点を置く', exampleEn: 'Place a point' },
			紙: { example: '紙。', exampleEn: 'Paper.' },
			和紙: { example: '和紙。', exampleEn: 'Washi.' },
			薄墨地: { example: '薄墨地。', exampleEn: 'Ink wash ground.' },
			木炭地: { example: '木炭地。', exampleEn: 'Charcoal ground.' },
			カンバス: { example: 'カンバス。', exampleEn: 'Canvas.' },
			画用紙: { example: '画用紙。', exampleEn: 'Drawing paper.' },
			メゾチント: { example: 'メゾチント。', exampleEn: 'Mezzotint.' },
			画面比: { example: '画面比16:9。', exampleEn: 'Aspect ratio 16:9.' },
			ゆるやかに: { example: 'ゆるやかに揺れる線', exampleEn: 'A loosely swaying line' },
			小刻みに: { example: '小刻みに揺れる線', exampleEn: 'A tightly swaying line' },
		};
		const fallbackExample = fallbackExamples[canonicalWord] ?? fallbackExamples[word];
		return {
			...base,
			...localizePreview(
				{
					example: fallbackExample?.example ?? `${word}を使う`,
					exampleEn: fallbackExample?.exampleEn ?? `Use "${word}"`,
				},
				{ uiLang, wordLang }
			),
			svg: lineSvg(),
		};
	}

	// Shown when a plugin document declares no artwork, or declares one the
	// server refused. The built-in table has the same shape of fallback: an
	// unknown word gets a generic mark rather than an empty frame.
	const PLUGIN_FALLBACK_SVG =
		'<svg viewBox="0 0 180 92" aria-hidden="true"><rect width="180" height="92" rx="6" fill="#fffdf8"/><path d="M32 48 C52 28 74 68 94 48 S132 28 150 48" stroke="#2a4a72" stroke-width="5" fill="none" stroke-linecap="round"/><path d="M34 62 C58 50 78 76 102 62 S134 50 150 62" stroke="#7d9cc4" stroke-width="3" fill="none" stroke-linecap="round"/></svg>';

	/**
	 * A plugin word's preview, in the same four parts a built-in word shows.
	 *
	 * The document supplies three of them already: the qualified name is the
	 * title, the note is the effect, and the first firing phrase is the example
	 * -- it is what a description would actually say to reach the word, which is
	 * what the built-in examples are too. A package installed from the Web has
	 * no firing phrases; its example is the DDL call the check drew. The fourth
	 * is the drawing baked from the word's own expansion.
	 */
	function pluginPreview(entry: PluginEntry, wordLang: ResolvedInstructionLang): SaijikiPreview {
		const uiLang = instructionLangOf(getLang());
		// The note explains the word, so it is the reader's language; the firing
		// phrase is what a description would say to reach it, so it is the DDL's.
		const example = wordLang === 'ja' ? entry.example_ja : entry.example_en;
		const details = [`${pluginDisplayName(entry, 'ja')} / ${pluginDisplayName(entry, 'en')}`, [...(entry.surface_ja ?? []).slice(1), ...(entry.surface_en ?? []).slice(1)].join(' / '), entry.word_kind === 'object' ? t().pluginObject : t().pluginScene, (uiLang === 'ja' ? entry.note_ja : entry.note_en) || ''].filter(Boolean).join('\n');
		return {
			categoryKey: 'plugin',
			word: pluginDisplayName(entry, wordLang),
			canonicalWord: entry.qualified_name,
			effect: details,
			example: example || `${pluginDisplayName(entry, wordLang)}${wordLang === 'ja' ? '。' : '.'}`,
			// The fallback is the drawing, not an empty frame; it is only read
			// when the word ships no artwork, since `image` wins where it is set.
			svg: PLUGIN_FALLBACK_SVG,
			image: entry.preview_url || undefined,
			image2x: entry.preview_url_2x || undefined,
		};
	}

	// ── Color catalog ────────────────────────────────────────
	// Null means the saved default, until this dialog chooses a value.
	let refineWildOverride = $state<boolean | null>(null);
	function setRefineWild(value: boolean | null) { refineWildOverride = value; }
	let colorCatalogs = $state<ColorCatalog[]>([FALLBACK_CATALOG]);
	let defaultCatalogId = $state('default');
	// Old catalog id -> the id it answers to today, served by /api/color-catalogs.
	let renamedCatalogIds = $state<Record<string, string>>({});

	// ── Settings tabs ────────────────────────────────────────
	let pluginEntries = $state<PluginEntry[]>([]);
	let availableModelCatalog = $state<ProviderGroup[]>([]);
	let demoPromptModelCatalog = $state<ProviderGroup[]>([]);
	let availableVisionModelCatalog = $state<ProviderGroup[]>([]);
	let availableModelsLoaded = $state(false);
	let modelCatalogStatus = $state<'loading' | 'ready' | 'error'>('loading');
	let drawActionTarget = $state<HTMLElement | null>(null);
	let inputTabsTarget = $state<HTMLElement | null>(null);
	let modelSettingsTarget = $state<string | null>(null);
	setContext('model-settings-target', { get: () => modelSettingsTarget, clear: () => { modelSettingsTarget = null; } });
	setContext('model-catalog-load', { status: () => modelCatalogStatus, retry: () => loadAvailableModels() });

	/**
	 * v1.98: Turn a Server failure detail into one human-readable line.
	 * Provider failures (retirement, authentication, and rate limiting) lead
	 * with their category and retain the provider's original message for diagnosis.
	 */
	function describeApiError(detail: unknown, status: number): string {
		return describeApiErrorDetail(detail, status, t());
	}

	// A 401 means this page's session is gone; the session owner returns to sign-in.
	const apiFetch = createApiFetch({ onUnauthorized: () => session.expireAfterUnauthorized() });
	// The description meter asks the Server for a description's sounds and syllables.
	registerMeterTransport(apiFetch);
	// Parts that are not handed apiFetch reach it here, so their 401 signs out too.
	registerPageApiFetch(apiFetch);
	const session = createSessionState({
		apiFetch,
		describeApiError,
		applyModelSettings: applyUserModelSettings,
		afterAuthenticated: completeAuthentication,
		afterSignedOut: resetAfterSignedOut,
		beforeExpired: keepWritingOverExpiry,
		settingWentBack: (setting, cause) => settingSaveNotice.wentBack(setting, cause),
		refreshUserAdministration: () => settings.userAdministration.load(),
		onVisibilityChanged: (visibility) => {
			if (!visibility.input_modes) work.inputMode = 'single';
			if (!visibility.work_tools) outputTab = 'canvas';
		}
	});
	const settingSaveNotice = new SettingSaveNotice({
		labels: () => t(),
		signedIn: () => session.currentUser !== null,
		show: (heading, message) => requestConfirmation({ heading, message, hideCancel: true, run: () => {} }),
	});
	const stopNotice = new StopNotice({
		signedIn: () => session.currentUser !== null,
		ask: (cause, again, leave) => requestConfirmation({
			heading: t().stopNotDeliveredHeading,
			message: [t().stopNotDeliveredMessage, cause instanceof PipelineApiError ? describeApiError(cause.detail, cause.status)
				: cause instanceof Error ? cause.message : String(cause)].join('\n'),
			runLabel: t().stopAgainButton, cancelLabel: t().closeLabel, run: again, cancelRun: leave,
		}),
	});
	setContext(STOP_NOTICE, stopNotice);
	setContext('ddl-tools-visible', () => session.uiVisibility.ddl_tools);
	const batch = new BatchState<BatchPaintResult, Iteration>({
		apiFetch,
		signedIn: () => session.currentUser !== null,
		paintable: (text) => !!trimBatchWhitespace(pipelineDescription(text)),
		setFailureReport: batchFailureReportStore.set,
		getFailureReport: () => batchFailureReportStore.report,
		retryUnavailableMessage: () => t().batchRetryUnavailable,
		describeApiError,
		stopNotDelivered: (cause, again) => stopNotice.failed(cause, again),
	});
	const demo = new DemoState({
		apiFetch,
		signedIn: () => session.currentUser !== null,
		instructionLang: () => work.instructionLang,
		uiLang: getLang,
		describeApiError,
	});
	const lineageBrowsingState = new LineageBrowsingState();
	const lineageState = new LineageQueryState(apiFetch, lineageBrowsingState);
	const titleEdit = new WorkTitleEdit();
	const grab = new GrabSession({ apiFetch, loadPicture, onSaved: (item) => showGrabbedWork(item),
		// The author went on meanwhile: the new work is in the strip, and the canvas stays theirs.
		onSavedAway: () => void history.refreshAfterServerSave(),
		onKeepLost: (notice) => {
			// An ended session has its own words, on the sign-in screen.
			if (!session.currentUser || (notice.kind === 'failed' && notice.status === 401)) return;
			void history.refreshExternal();
			requestConfirmation({ heading: t().grabLostHeading, message: grabLostText(notice, t()), hideCancel: true, run: () => {} });
		},
	});
	const keptWriting = new KeptOverExpiry<KeptPageWriting>();
	const descriptionWindow: DescriptionWindow = { toKeep: null };
	setContext(DESCRIPTION_WINDOW, descriptionWindow);
	/** The window put back after the author signed in again; otherwise its own panel shows it. */
	let restoredDescription = $state.raw<DescriptionEdit | null>(null);
	const work = createWorkState({
		apiFetch,
		describeApiError,
		session,
		batch,
		demo,
		refinementSession,
		history: () => history,
		canvasViewport,
		models: {
			stage1Provider: () => stage1Provider,
			stage1Model: () => stage1Model,
			stage2Provider: () => stage2Provider,
			stage2Model: () => stage2Model,
			visionProvider: () => visionProvider,
			visionModel: () => visionModel,
			available: () => availableModelCatalog
		},
		canvasAspectId: effectiveCanvasAspectId,
		resetTargetScopedState,
		ensureVisibleLineageParentId,
		showCanvas: () => { outputTab = 'canvas'; },
		requestConfirmation,
		displayLatestBatchRender,
		loadBatchSavedWork: (id) => loadBatchSavedWork(apiFetch, id),
		workOnCanvas: () => canvasWork.shown,
		titleWriting: () => titleEdit.writing,
		movedWriting: () => grab.writing,
		pushHistory,
		watchStop: stopNotice.watch,
		imageUploadNotice: {
			due: () => !!session.currentUser && uploadNoticeDue(String(session.currentUser.id)),
			acknowledge: () => { if (session.currentUser) acknowledgeUploadNotice(String(session.currentUser.id)); },
		}
	});
	bindWildRenderState(() => work.drawOptions.wild === 'on');
	bindColorCatalogRenderState(() => work.tabCatalogSelection());
	function clearPersonalModelCatalogs(): void {
		clearChatGPTReferences();
		availableModelCatalog = availableModelCatalog.filter((group) => group.id !== 'chatgpt');
		availableVisionModelCatalog = availableVisionModelCatalog.filter((group) => group.id !== 'chatgpt');
		demoPromptModelCatalog = demoPromptModelCatalog.filter((group) => group.id !== 'chatgpt');
	}

	const settings = createSettingsController({
		chatgptAvailable: () => chatgptPlanAvailable && modelCatalogOwner === session.currentUser?.id,
		invalidateChatGPTModels: () => {
			modelCatalogRequest++;
			clearPersonalModelCatalogs();
		},
		apiFetch,
		currentUser: () => session.currentUser,
		setCurrentUser: (actor) => session.setCurrentUser(actor),
		beginSettingsUpdate: () => session.beginSettingsUpdate(),
		acceptSettingsUpdate: (token, actor) => session.acceptSettingsUpdate(token, actor),
		loadAvailableModels,
		refreshCurrentUserSettings: () => session.refreshCurrentUserSettings(),
		loadExportTemplates,
		loadExampleTexts: () => examples.load(),
		cancelModelSelection: restoreModelSelection,
		requestConfirmation,
		setRenderFanoutLimit: (limit) => { renderFanoutLimit = limit; },
		describeApiError,
		// Read only once after sign-in otherwise, so a plugin added in the
		// settings would not reach the Saijiki until the page was reloaded.
		pluginsChanged: () => { void loadPluginVocabulary(); }
	});
	const examples = createExampleTexts({ apiFetch, describeApiError });
	let examplePickerOpen = $state(false);
	let chatgptActor: string | undefined;
	$effect(() => {
		const actor = session.currentUser?.id;
		const allowed = chatgptPlanAvailable && modelCatalogOwner === actor;
		if (chatgptActor !== actor || !allowed) {
			chatgptActor = actor;
			untrack(() => {
				settings.chatgpt.reset();
				if (modelCatalogOwner !== actor || !chatgptPlanAvailable) {
					clearPersonalModelCatalogs();
				}
			});
		}
	});

	/** Failed response -> Error carrying the localized message, never the raw body. */
	async function apiError(r: Response): Promise<Error> {
		const d = await r.json().catch(() => ({})) as { detail?: unknown };
		return new Error(describeApiError(d.detail, r.status));
	}

	/**
	 * The drawing of a listed work, fetched only if the listing did not carry it.
	 *
	 * The listing asks for thumbnails instead of pictures, so an item that came
	 * from it holds an empty `svg`. Anything that needs the drawing itself --
	 * putting it on the canvas, comparing it with a replay, building a contact
	 * sheet, saving it again -- asks for that one work rather than making the
	 * listing carry every work's picture for the sake of the one that is used.
	 *
	 * The answer is kept on the item, so looking at the same work twice asks
	 * once. Failure leaves the empty string the item already had: the caller
	 * behaves as it did before any of this, which is the point of not removing
	 * the field.
	 */
	async function ensureIterationSvg(it: { id?: string; svg?: string }, signal?: AbortSignal): Promise<string> {
		if (it.svg) return it.svg;
		if (!it.id) return '';
		try {
			const r = await apiFetch(`/api/history/${encodeURIComponent(it.id)}/svg`, { cache: 'no-store', signal });
			if (!r.ok) return '';
			const svg = await r.text();
			if (signal?.aborted) return '';
			it.svg = svg;
			return svg;
		} catch {
			return '';
		}
	}

	function modelsFor(provider: Provider) {
		const group = availableModelCatalog.find((item) => item.id === provider);
		if (group) return group.models;
		return [];
	}

	function visionModelsFor(provider: Provider) {
		return availableVisionModelCatalog.find((group) => group.id === provider)?.models ?? [];
	}

	function applyUserModelSettings(user: UserItem | null, options: { excludeUserSettingIds?: readonly string[] } = {}) {
		const settings = user?.model_settings;
		applyUserSettings(settings, { excludeIds: options.excludeUserSettingIds });
		if (!settings) return;
		if (user && settings.draw_defaults) work.setDrawDefaults(user.id, settings.draw_defaults);
		stage1Provider = settings.stage1_provider;
		stage1Model = settings.stage1_model;
		stage2Provider = settings.stage2_provider;
		stage2Model = settings.stage2_model;
		visionProvider = settings.vision_provider;
		visionModel = settings.vision_model;
		okugakiModel = settings.okugaki_model
			? qualifiedModelRef(settings.okugaki_provider ?? settings.vision_provider, settings.okugaki_model)
			: qualifiedModelRef(settings.vision_provider, settings.vision_model);
		instructionCaptionVisible = settings.instruction_caption_visible !== false;
	}

	let pendingDrawDefaults = $state<DrawDefaults | null>(null);
	let pendingDrawDefaultsOwner = $state<string | null>(null);
	let drawDefaultsSaveChain: Promise<void> = Promise.resolve();
	function rememberDrawDefaultsDraft(defaults: DrawDefaults) {
		pendingDrawDefaultsOwner = session.currentUser?.id ?? null;
		pendingDrawDefaults = defaults;
	}
	function saveDrawDefaults(defaults: DrawDefaults): Promise<void> {
		const owner = session.currentUser?.id;
		const snapshot = JSON.stringify(defaults);
		const save = drawDefaultsSaveChain.catch(() => {}).then(async () => {
			if (!owner || session.currentUser?.id !== owner) throw new Error('account changed');
			if (pendingDrawDefaultsOwner !== owner || JSON.stringify(pendingDrawDefaults) !== snapshot) return;
			await persistDrawDefaults(defaults);
			if (pendingDrawDefaultsOwner === owner && JSON.stringify(pendingDrawDefaults) === snapshot) pendingDrawDefaults = null;
		});
		drawDefaultsSaveChain = save;
		return save;
	}
	async function persistDrawDefaults(defaults: DrawDefaults): Promise<void> {
		const user = session.currentUser;
		if (!user) throw new Error('not signed in');
		const token = session.beginSettingsUpdate();
		const response = await apiFetch('/api/auth/me/settings', { method: 'PATCH', headers: { 'Content-Type': 'application/json' },
			body: JSON.stringify({ model_settings: { draw_defaults: defaults } }) });
		if (!response.ok) throw new Error(`HTTP ${response.status}`);
		const updated = await response.json() as UserItem;
		if (session.currentUser?.id !== user.id) throw new Error('account changed');
		session.acceptSettingsUpdate(token, updated);
		if (updated.model_settings?.draw_defaults) work.setDrawDefaults(user.id, updated.model_settings.draw_defaults);
	}

	async function persistInstructionCaptionVisible(visible: boolean) {
		instructionCaptionVisible = visible;
		if (!session.currentUser) return;
		const token = session.beginSettingsUpdate();
		try {
			const r = await apiFetch('/api/auth/me/settings', { method: 'PATCH', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ model_settings: { instruction_caption_visible: visible } }) });
			if (!r.ok) throw new Error(`HTTP ${r.status}`);
			session.acceptSettingsUpdate(token, await r.json() as UserItem);
			settingSaveNotice.saved('caption');
		} catch (e) {
			console.warn('failed to save instruction caption setting', e);
			settingSaveNotice.stays('caption', e);
		}
	}

	async function persistOkugakiModel(provider: Provider, model: string): Promise<void> {
		const nextModel = qualifiedModelRef(provider, model.trim());
		if (!nextModel || nextModel === okugakiModel) return;
		const previous = okugakiModel;
		okugakiModel = nextModel;
		if (!session.currentUser) return;
		const token = session.beginSettingsUpdate();
		try {
			const r = await apiFetch('/api/auth/me/settings', {
				method: 'PATCH',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ model_settings: { okugaki_provider: provider, okugaki_model: model.trim() } })
			});
			if (!r.ok) throw new Error(`HTTP ${r.status}`);
			session.acceptSettingsUpdate(token, await r.json() as UserItem);
		} catch (e) {
			okugakiModel = previous;
			console.warn('failed to save okugaki model', e);
			throw e;
		}
	}

	/** Put back the conditions the last work of the stopped run was drawn under. */
	async function applyBatchRunConditions(conditions: BatchRunConditions) {
		const choices = work.batchTextOptions;
		await loadModelReferences([conditions.stage1Model, conditions.stage2Model].filter((ref): ref is string => !!ref).map((ref) => ({action: 'split_ref', ref})));
		// `auto` reads each description anew, so a run made under it must resume
		// under it -- the resolved id is what the last line happened to get, not
		// what was asked for. A work older than the column records no mode, and
		// then the resolved id is the best that was ever stored.
		if (conditions.catalogId) choices.catalog.id = conditions.catalogId;
		if (conditions.catalogMode) choices.catalog.mode = conditions.catalogMode === 'auto' ? 'auto' : 'fixed';
		if (conditions.stage1Model) choices.models.stage1 = conditions.stage1Model;
		if (conditions.stage2Model) choices.models.stage2 = conditions.stage2Model;
		// The route first: choosing read and draw turns the sketch on, and the
		// line after puts back the sketch the run was drawn with.
		if (conditions.route) choices.route = conditions.route;
		choices.composition = resumedComposition(conditions.composition, choices.composition);
		// Not conditional: a work with no prose was drawn with the layer off, and
		// leaving the switch where it is would resume under other conditions.
		choices.sketch = sketchModeOf(conditions.sketchGrain);
		// A batch predating explicit notation used coordinates alone.
		choices.placement = conditions.placement ?? 'numbers';
		choices.wild = resumedWild(conditions.wild, choices.wild);
		if (conditions.canvasAspectId) choices.canvas_aspect = normalizeCanvasAspectId(conditions.canvasAspectId);
	}

	/** Resume and retry use the batch start checks. restoreRunSource asks before replacing a file or draft. */
	function continueBatch(run: () => Promise<void>): void {
		work.startRun('batch', () => { void run(); });
	}

	const confirmReplaceBatchSource = () => askToLeave(['batch'], 'replace');

	async function chooseBatchTextFile(file: File): Promise<void> {
		const owner = session.currentUser?.id;
		if (!owner || batch.running || batch.resuming) return;
		if (batch.textFile && !batch.textFileStarted && !(await confirmReplaceBatchSource())) return;
		if (session.currentUser?.id !== owner || batch.running || batch.resuming) return;
		work.error = null;
		try {
			await batch.selectTextFile(file);
		} catch (error) {
			const copy = t();
			if (!(error instanceof BatchTextFileError)) {
				work.error = error instanceof Error ? error.message : copy.batchFileReadFailed;
				return;
			}
			const { code, actual, limit, line } = error;
			work.error = {
				type: copy.batchFileType, encoding: copy.batchFileEncoding, empty: copy.batchFileEmpty,
				bytes: copy.batchFileBytes(actual, limit), characters: copy.batchFileCharacters(actual, limit),
				works: copy.batchFileWorks(actual, limit), line: copy.batchFileLine(actual, limit, line ?? 0),
			}[code];
		}
	}

	async function removeBatchTextFile(): Promise<void> {
		const file = batch.textFile;
		if (file && !batch.textFileStarted && !(await confirmReplaceBatchSource())) return;
		if (batch.textFile === file && !batch.running && !batch.resuming) {
			batch.removeTextFile();
			work.error = null;
		}
	}

	async function resumeInterruptedBatch() {
		try {
			await batch.resumeInterrupted({
				blocked: () => work.loading || work.reloading || refinementSession.gridBusy,
				applyConditions: applyBatchRunConditions,
				confirmReplaceFile: confirmReplaceBatchSource,
				confirmReplaceBox: confirmReplaceBatchSource,
				run: (lines) => work.submit({ resumeLines: lines }),
			});
		} catch (e) {
			work.error = e instanceof Error ? e.message : String(e);
		}
	}

	async function retryFailedBatch() {
		try {
			await batch.retryFailed({
				blocked: () => work.loading || work.reloading || refinementSession.gridBusy || demoRunning,
				applyConditions: applyBatchRunConditions,
				confirmReplaceFile: confirmReplaceBatchSource,
				confirmReplaceBox: confirmReplaceBatchSource,
				run: (lines) => work.submit({ retryFailedLines: lines }),
			});
		} catch (e) {
			work.error = e instanceof Error ? e.message : String(e);
		}
	}

	async function loadCanvasFormats(): Promise<void> {
		try {
			const response = await apiFetch('/api/pipeline/canvas-formats', { cache: 'no-store' });
			if (!response.ok) throw new Error(`HTTP ${response.status}`);
			canvasAspectOptions = installCanvasFormatRegistry(await response.json() as CanvasFormatRegistryResponse);
		} catch (error) {
			canvasAspectOptions = readCanvasAspectOptions();
			console.warn('failed to load canvas formats', error);
		}
	}

	function effectiveCanvasAspectId(): CanvasAspectId {
		return work.drawOptions.canvas_aspect;
	}

	async function selectCanvasAspect(id: CanvasAspectId) {
		const nextAspectId = normalizeCanvasAspectId(id);
		const currentAspectId = effectiveCanvasAspectId();
		canvasAspectMenuOpen = false;
		if (nextAspectId === currentAspectId) {
			return;
		}
		work.invalidateWorkOptions();
		const existingPending = work.pendingCanvasAspectDerivation;
		const parentNodeId = existingPending?.parentNodeId ?? await ensureVisibleLineageParentId();
		work.pendingCanvasAspectDerivation = parentNodeId
			? { parentNodeId, fromAspectId: existingPending?.fromAspectId ?? currentAspectId, toAspectId: nextAspectId }
			: null;
		work.drawOptions.canvas_aspect = nextAspectId;
		outputTab = 'canvas';
		canvasViewport.fit();
	}

	async function loadExportTemplates() {
		if (!session.currentUser) {
			exportTemplates = [];
			exportTemplateStatus = null;
			return;
		}
		try {
			exportTemplates = await readExportTemplates(apiFetch);
			exportTemplateStatus = null;
		} catch (e) {
			exportTemplates = loadedSettingsDefaults()?.export_templates.map((item) => ({ ...item })) ?? exportTemplates;
			exportTemplateStatus = t().settingsExportTemplateSaveFailed;
			console.warn('failed to load export templates', e);
		}
	}

	let exportTemplatesSaving = false;
	async function saveExportTemplates(nextTemplates: ExportTemplate[]): Promise<boolean> {
		if (exportTemplatesSaving) return false;
		const next = nextTemplates;
		exportTemplateStatus = null;
		if (!session.currentUser) {
			exportTemplates = next;
			return true;
		}
		exportTemplatesSaving = true;
		try {
			exportTemplates = await writeExportTemplates(apiFetch, next, describeApiError);
			return true;
		} catch (e) {
			exportTemplateStatus = t().settingsExportTemplateSaveFailed;
			console.warn('failed to save export templates', e);
			return false;
		} finally {
			exportTemplatesSaving = false;
		}
	}

	function addExportTemplate(): Promise<boolean> {
		const id = `png-${Date.now().toString(36)}`;
		return saveExportTemplates([
			...exportTemplates,
			newPngTemplate(id)
		]);
	}

	function updateExportTemplate(id: string, patch: Partial<ExportTemplate>): Promise<boolean> {
		return saveExportTemplates(exportTemplates.map((template) => (
			template.id === id ? patchExportTemplate(template, patch) : template
		)));
	}

	function removeExportTemplate(id: string): Promise<boolean> {
		return saveExportTemplates(exportTemplates.filter((template) => template.id !== id));
	}

	function openModelSelection(allowVision = true, visionOnly = false, forDrawing = false) {
		modelSelectionAllowVision = allowVision;
		modelSelectionVisionOnly = visionOnly;
		modelSelectionForDrawing = forDrawing;
		modelSelectionOwner = session.currentUser?.id;
		modelSelectionEdited = false;
		modelSelectionReference = null;
		pendingModelSettings = null;
		modelSelectionSnapshot = { stage1Provider, stage1Model, stage2Provider, stage2Model, visionProvider, visionModel };
		if (forDrawing) {
			const ref = visionOnly ? work.drawOptions.models.vision : work.drawOptions.models.stage1;
			if (ref) {
				modelSelectionReference = ref;
				const selected = splitModelReference(ref, visionOnly ? availableVisionModelCatalog : availableModelCatalog);
				if (visionOnly) { if (selected.provider) visionProvider = selected.provider; visionModel = selected.model; }
				else { if (selected.provider) stage1Provider = stage2Provider = selected.provider; stage1Model = stage2Model = selected.model; }
			}
		}
		settings.openModelSelection();
	}

	// The picker of the tab's drawing model, over the DDL editor whose draw was
	// refused; it starts at the tab's other model when the Server offers it.
	function openDdlModelSelection() {
		const refusal = ddlModelRefusal({ stage1: work.tabModelRef('stage1'), stage2: work.tabModelRef('stage2') },
			availableModelCatalog.flatMap((group) => group.models.map((model) => model.qualified_id ?? qualifiedModelRef(group.id, model.id))));
		ddlModelSelection = true;
		openModelSelection(false, false, true);
		ddlRefusedModel = refusal.refused;
		if (refusal.start !== refusal.refused) {
			const selected = splitModelReference(refusal.start, availableModelCatalog);
			modelSelectionReference = refusal.start;
			if (selected.provider) stage1Provider = stage2Provider = selected.provider;
			stage1Model = stage2Model = selected.model;
		}
	}

	function openRefinementModelSelection(current: string, accept: (model: string) => void) {
		const selected = splitModelReference(current, availableModelCatalog);
		acceptRefinementModel = accept;
		refinementModelSelection = true;
		openModelSelection(false, false, true);
		modelSelectionReference = current;
		if (selected.provider) stage1Provider = stage2Provider = selected.provider;
		stage1Model = stage2Model = selected.model;
	}

	async function persistModelSelection() {
		if (!session.currentUser) return;
		const previousUser = session.currentUser;
		const userId = previousUser.id;
		const token = session.beginSettingsUpdate();
		try {
		await loadModelReferences([{action: 'split_ref', ref: okugakiModel}]);
		// What the page owns; the features add their own fields to the save.
		const pageModelSettings: UserModelSettings = {
			stage1_provider: stage1Provider,
			stage1_model: stage1Model,
			stage2_provider: stage2Provider,
			stage2_model: stage2Model,
			vision_provider: visionProvider,
			vision_model: visionModel,
			okugaki_provider: splitModelReference(okugakiModel).provider ?? visionProvider,
			okugaki_model: splitModelReference(okugakiModel).model,
			instruction_caption_visible: instructionCaptionVisible,
		};
		const model_settings = { ...pageModelSettings, ...collectUserSettings({ excludeIds: ['text-size'] }) };
			const r = await apiFetch('/api/auth/me/settings', {
				method: 'PATCH',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ model_settings })
			});
			if (!r.ok) {
				const d = await r.json().catch(() => ({})) as { detail?: unknown };
				throw new Error(describeApiError(d.detail, r.status));
			}
			const actor = await r.json() as UserItem;
			if (session.currentUser?.id !== userId) return;
			const actorWithTextSizePreview = {
				...actor,
				model_settings: actor.model_settings
					? { ...actor.model_settings, ui_text_size: textSizeSettings.step }
					: actor.model_settings
			};
			if (session.acceptSettingsUpdate(token, actorWithTextSizePreview)) applyUserModelSettings(actorWithTextSizePreview, { excludeUserSettingIds: ['text-size'] });
		} catch (e) {
			if (session.currentUser?.id === userId) {
				session.setCurrentUser({
					...session.currentUser,
					model_settings: previousUser.model_settings && session.currentUser.model_settings
						? { ...session.currentUser.model_settings,
							stage1_provider: previousUser.model_settings.stage1_provider, stage1_model: previousUser.model_settings.stage1_model,
							stage2_provider: previousUser.model_settings.stage2_provider, stage2_model: previousUser.model_settings.stage2_model,
							vision_provider: previousUser.model_settings.vision_provider, vision_model: previousUser.model_settings.vision_model,
							okugaki_provider: previousUser.model_settings.okugaki_provider, okugaki_model: previousUser.model_settings.okugaki_model,
							instruction_caption_visible: previousUser.model_settings.instruction_caption_visible, ui_text_size: textSizeSettings.step }
						: session.currentUser.model_settings
				});
			}
			console.warn('failed to update model selection', e);
		}
	}

	async function confirmModelSelection() {
		if (acceptRefinementModel) {
			acceptRefinementModel(qualifiedModelRef(stage1Provider, stage1Model));
			restoreModelSelection();
			settings.finishModelSelection();
			return;
		}
		if (modelSelectionForDrawing) {
			const selected = modelSelectionVisionOnly
				? qualifiedModelRef(visionProvider, visionModel)
				: qualifiedModelRef(stage1Provider, stage1Model);
			// A confirmed choice for a refused DDL draw: not the cancel restore reads.
			const refused = ddlModelSelection ? ddlRefusedModel : null;
			ddlModelSelection = false;
			restoreModelSelection();
			work.invalidateWorkOptions();
			if (modelSelectionVisionOnly) work.drawOptions.models.vision = selected;
			else work.drawOptions.models.stage1 = work.drawOptions.models.stage2 = selected;
			settings.finishModelSelection();
			if (refused !== null) {
				if (redrawsAfterChoice(selected, refused)) void ddlDialogComponent?.redraw();
				else ddlDialogError = t().errorModelNotOffered;
			}
			return;
		}
		modelSelectionSnapshot = null;
		await persistModelSelection();
		settings.finishModelSelection();
	}

	function restoreModelSelection() {
		if (modelSelectionSnapshot && modelSelectionOwner === session.currentUser?.id) {
			stage1Provider = modelSelectionSnapshot.stage1Provider;
			stage1Model = modelSelectionSnapshot.stage1Model;
			stage2Provider = modelSelectionSnapshot.stage2Provider;
			stage2Model = modelSelectionSnapshot.stage2Model;
			visionProvider = modelSelectionSnapshot.visionProvider;
			visionModel = modelSelectionSnapshot.visionModel;
		}
		modelSelectionSnapshot = null;
		modelSelectionOwner = undefined;
		modelSelectionReference = null;
		modelSelectionEdited = false;
		acceptRefinementModel = null;
		refinementModelSelection = false;
		// The picker closed without a choice: the DDL editor stays, with the refusal.
		if (ddlModelSelection) ddlDialogError = t().errorModelNotOffered;
		ddlModelSelection = false;
		ddlRefusedModel = null;
		const pending = pendingModelSettings;
		pendingModelSettings = null;
		if (pending && session.currentUser?.id === pending.owner) {
			applyUserModelSettings({ ...session.currentUser, model_settings: {
				...pending.values, ...session.currentUser.model_settings
			} }, { excludeUserSettingIds: ['text-size'] });
		}
	}

	function openCatalogModal() {
		catalogSelectionSnapshot = work.tabCatalogSelection();
		catalogOpen = true;
	}

	function setSelectedCatalog(id: string) {
		if (work.tabCatalogSelection() !== id) work.invalidateWorkOptions();
		work.drawOptions.catalog.mode = id === AUTO_CATALOG_ID ? 'auto' : 'fixed';
		if (id !== AUTO_CATALOG_ID) work.drawOptions.catalog.id = id;
	}

	// The folds ride in the user's model_settings for the same reason the
	// catalogue does: neither section has anything to show without a session.
	// A failed save leaves the fold as the user just set it -- it is a view
	// state, and refolding it under them would be worse than forgetting it.
	async function persistDescribePanelFolds(fields: Record<string, boolean>) {
		if (!session.currentUser) return;
		const token = session.beginSettingsUpdate();
		try {
			const r = await apiFetch('/api/auth/me/settings', { method: 'PATCH', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ model_settings: fields }) });
			if (!r.ok) throw new Error(`HTTP ${r.status}`);
			session.acceptSettingsUpdate(token, await r.json() as UserItem);
		} catch (e) { console.warn('failed to save describe panel folds', e); }
	}
	bindDescribePanelPersist((fields) => { void persistDescribePanelFolds(fields); });
	// A view preference of the account like the folds: a failed save leaves
	// the choice as the user just made it.
	async function persistGenerationInfoSettings(fields: Record<string, boolean>, told?: SavedSetting) {
		if (!session.currentUser) return;
		const token = session.beginSettingsUpdate();
		try {
			const r = await apiFetch('/api/auth/me/settings', { method: 'PATCH', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ model_settings: fields }) });
			if (!r.ok) throw new Error(`HTTP ${r.status}`);
			session.acceptSettingsUpdate(token, await r.json() as UserItem);
			if (told) settingSaveNotice.saved(told);
		} catch (e) {
			console.warn('failed to save generation info settings', e);
			if (told) settingSaveNotice.stays(told, e);
		}
	}
	bindGenerationInfoSettingsPersist((fields) => { void persistGenerationInfoSettings(fields); });
	// The automatic title is an account setting saved the same way (2026-11-28).
	// It changes what is drawn, so a failed save is told.
	bindAutoTitleSettingsPersist((fields) => { void persistGenerationInfoSettings(fields, 'auto-title'); });

	// Serialize quick direction changes so the last choice is also the saved one.
	let captionSettingsWrite = Promise.resolve();
	bindCaptionSettingsPersist((fields) => {
		const userId = session.currentUser?.id;
		if (!userId) return;
		captionSettingsWrite = captionSettingsWrite.then(async () => {
			if (session.currentUser?.id !== userId) return;
			const token = session.beginSettingsUpdate();
			try {
				const response = await apiFetch('/api/auth/me/settings', {
					method: 'PATCH',
					headers: { 'Content-Type': 'application/json' },
					body: JSON.stringify({ model_settings: fields })
				});
				if (!response.ok) throw new Error(`HTTP ${response.status}`);
				const actor = await response.json() as UserItem;
				session.acceptSettingsUpdate(token, actor);
				settingSaveNotice.saved('caption');
			} catch (cause) {
				console.warn('failed to save headnote direction', cause);
				settingSaveNotice.stays('caption', cause);
			}
		});
	});
	bindTextSizePersist(async (step) => {
		const userId = session.currentUser?.id;
		if (!userId) throw new Error('No signed-in user');
		const token = session.beginSettingsUpdate();
		const response = await apiFetch('/api/auth/me/settings', {
			method: 'PATCH',
			headers: { 'Content-Type': 'application/json' },
			body: JSON.stringify({ model_settings: { ui_text_size: step } })
		});
		if (!response.ok) throw new Error(`HTTP ${response.status}`);
		const actor = await response.json() as UserItem;
		const currentUser = session.currentUser;
		if (!currentUser || currentUser.id !== userId) throw new Error('User changed during save');
		if (actor.model_settings?.ui_text_size !== step) throw new Error('Text size was not persisted');
		// Only merge this preference; another settings request may have completed
		// while the slider save was in flight.
		session.acceptSettingsUpdate(token, {
			...currentUser,
			model_settings: { ...actor.model_settings, ...currentUser.model_settings, ui_text_size: step }
		});
		return step;
	});
	// Where `auto` lands when the server cannot read a description.
	bindColorCatalogFallback(() => defaultCatalogId);

	function confirmCatalogSelection() {
		catalogSelectionSnapshot = null;
		catalogOpen = false;
	}

	function cancelCatalogSelection() {
		if (catalogSelectionSnapshot !== null) {
			setSelectedCatalog(catalogSelectionSnapshot);
		}
		catalogSelectionSnapshot = null;
		catalogOpen = false;
	}

	// Raised on sign-out: an answer asked for by the previous account is dropped
	// (11-28 review B7), so the next account never starts with its catalogs.
	let accountEpoch = 0;

	async function loadColorCatalogs() {
		const epoch = accountEpoch;
		try {
			const r = await apiFetch('/api/color-catalogs', { cache: 'no-store' });
			if (!r.ok) throw new Error(`HTTP ${r.status}`);
			const data = await r.json() as ColorCatalogsResponse;
			if (epoch !== accountEpoch) return;
			if (!Array.isArray(data.catalogs) || data.catalogs.length === 0) throw new Error('empty color catalog list');
			colorCatalogs = data.catalogs;
			defaultCatalogId = data.default_catalog_id || 'default';
			renamedCatalogIds = data.renamed_catalog_ids ?? {};
			if (!colorCatalogSettings.isAuto && !catalogById(colorCatalogs, colorCatalogSettings.selected)) colorCatalogSettings.selected = defaultCatalogId;
		} catch (e) {
			console.warn('failed to load color catalogs', e);
		}
	}

	async function loadAvailableModels() {
		const request = ++modelCatalogRequest;
		const userId = session.currentUser?.id;
		if (!userId) {
			availableModelsLoaded = false;
			modelCatalogStatus = 'loading';
			return;
		}
		configureModelReferences(apiFetch, getLang);
		const refreshing = modelCatalogOwner === userId && availableModelsLoaded;
		if (!refreshing) {
			modelCatalogStatus = 'loading';
			availableModelsLoaded = false;
			if (modelCatalogOwner !== userId) {
				clearModelReferences();
				availableModelCatalog = [];
				availableVisionModelCatalog = [];
				demoPromptModelCatalog = [];
			}
		}
		try {
			const r = await apiFetch('/api/models', { cache: 'no-store' });
			if (!r.ok) throw new Error(`HTTP ${r.status}`);
			const data = await r.json() as { catalog: ProviderGroup[]; llm_catalog?: ProviderGroup[]; drawing_catalog?: ProviderGroup[]; vision_catalog?: ProviderGroup[]; chatgpt_plan_available?: boolean; sign_in_services?: { id: string; usage_url: string }[]; model_labels?: ModelLabel[]; recommendation_tiers?: Record<string, number>; settings: { model_settings?: UserModelSettings; model_defaults?: UserModelSettings } };
			if (session.currentUser?.id !== userId || request !== modelCatalogRequest) return;
			const groups = [data.catalog, data.llm_catalog, data.drawing_catalog, data.vision_catalog].flatMap((catalog) => catalog ?? []);
			const queries: ReferenceQuery[] = groups.flatMap((group) => group.models.flatMap((model): ReferenceQuery[] => [
				{ action: 'qualify_ref', provider: group.id, ref: model.id }, { action: 'split_ref', ref: model.id }
			]));
			const userModels = { ...data.settings.model_defaults, ...data.settings.model_settings } as UserModelSettings;
			for (const stage of ['stage1', 'stage2', 'vision', 'okugaki'] as const) {
				const provider = userModels?.[`${stage}_provider`];
				const model = userModels?.[`${stage}_model`];
				if (provider && model) queries.push({ action: 'qualify_ref', provider, ref: model }, { action: 'split_ref', ref: model });
			}
			await refreshModelReferences(queries, () => session.currentUser?.id === userId && request === modelCatalogRequest);
			if (session.currentUser?.id !== userId || request !== modelCatalogRequest) return;
			for (const group of groups) for (const model of group.models) model.qualified_id = qualifiedModelRef(group.id, model.id);
			await loadModelReferences(groups.flatMap((group) => group.models.map((model): ReferenceQuery => ({action: 'split_ref', ref: model.qualified_id ?? ''}))));
			if (session.currentUser?.id !== userId || request !== modelCatalogRequest) return;
			const pendingRef = modelSelectionReference;
			if (settings.opened && settings.mode === 'model' && pendingRef && !modelSelectionEdited) {
				await loadModelReferences([{ action: 'split_ref', ref: pendingRef }]);
				if (session.currentUser?.id !== userId || request !== modelCatalogRequest) return;
				if (settings.opened && settings.mode === 'model' && modelSelectionOwner === userId && modelSelectionReference === pendingRef && !modelSelectionEdited) {
					const selected = splitModelReference(pendingRef);
					if (selected.provider) {
						await loadModelReferences([{ action: 'qualify_ref', provider: selected.provider, ref: selected.model }]);
						if (session.currentUser?.id !== userId || request !== modelCatalogRequest) return;
						if (settings.opened && settings.mode === 'model' && modelSelectionOwner === userId && modelSelectionReference === pendingRef && !modelSelectionEdited) {
							if (modelSelectionVisionOnly) { visionProvider = selected.provider; visionModel = selected.model; }
							else { stage1Provider = stage2Provider = selected.provider; stage1Model = stage2Model = selected.model; }
						}
					}
				}
			}
			chatgptPlanAvailable = data.chatgpt_plan_available === true;
			chatgptUsageUrl = data.sign_in_services?.find((service) => service.id === 'chatgpt')?.usage_url ?? null;
			setModelLabelTable(data.model_labels);
			setRecommendationTierTable(data.recommendation_tiers);
			modelCatalogOwner = userId;
			availableModelCatalog = data.drawing_catalog ?? data.llm_catalog ?? data.catalog;
			demoPromptModelCatalog = demoInstructionModelGroups(availableModelCatalog);
			availableVisionModelCatalog = (data.vision_catalog ?? data.catalog)
				.map((group) => ({ ...group, models: group.models.filter((model) => model.purposes?.includes('vision')) }))
				.filter((group) => group.models.length > 0);
			availableModelsLoaded = true;
			modelCatalogStatus = 'ready';
			const modelSelectionOpen = settings.opened && settings.mode === 'model';
			if (modelSelectionOpen && Object.keys(userModels).length > 0) {
				pendingModelSettings = { owner: userId, values: userModels };
			}
			if (!modelSelectionOpen && !refinementModelSelection && Object.keys(userModels).length > 0) {
				applyUserModelSettings(
					{ ...session.currentUser, model_settings: userModels },
					{ excludeUserSettingIds: ['text-size'] }
				);
			}
			if (!modelSelectionOpen && !refinementModelSelection && stage1Provider !== 'chatgpt' && !modelsFor(stage1Provider).some((model) => model.id === stage1Model)) {
				const fallbackGroup = availableModelCatalog.find((group) => group.id !== 'chatgpt' && group.models.length > 0);
				stage1Provider = fallbackGroup?.id ?? stage1Provider;
				stage1Model = fallbackGroup?.models[0]?.id ?? stage1Model;
			}
			if (!modelSelectionOpen && !refinementModelSelection && stage2Provider !== 'chatgpt' && !modelsFor(stage2Provider).some((model) => model.id === stage2Model)) {
				const fallbackGroup = availableModelCatalog.find((group) => group.id !== 'chatgpt' && group.models.length > 0);
				stage2Provider = fallbackGroup?.id ?? stage2Provider;
				stage2Model = fallbackGroup?.models[0]?.id ?? stage2Model;
			}
			if (!modelSelectionOpen && !refinementModelSelection && !visionModelsFor(visionProvider).some((model) => model.id === visionModel)) {
				const fallbackGroup = availableVisionModelCatalog.find((group) => group.models.length > 0);
				visionProvider = fallbackGroup?.id ?? visionProvider;
				visionModel = fallbackGroup?.models[0]?.id ?? visionModel;
			}
			const okugakiModelAvailable = availableVisionModelCatalog.some((group) =>
				group.models.some((model) => qualifiedModelRef(group.id, model.id) === okugakiModel)
			);
			if (!modelSelectionOpen && !refinementModelSelection && !okugakiModelAvailable) {
				okugakiModel = qualifiedModelRef(visionProvider, visionModel);
			}
			demo.reconcilePromptModel(demoPromptModelCatalog, availableModelsLoaded);
		} catch (e) {
			if (session.currentUser?.id === userId && request === modelCatalogRequest && !refreshing) modelCatalogStatus = 'error';
			console.warn('failed to load model catalog', e);
		}
	}

	let ddlRangePreview = $state<RangePreview | null>(null);
	// The displayed work's things joined to its drawing, DDL and caption (step 1c).
	// Fetched for a saved work only while "composition and laws" is open.
	const thingLinks = new ThingLinks();
	const thingWork = $derived(work.displayedHistoryItem ?? null);
	// A child without its own record joins its things through the ancestor's (step 1d).
	const thingAnswer = $derived(shownRecordOf(thingWork).record?.answer ?? null);
	$effect(() => {
		const id = thingWork?.id, ddl = thingWork?.ddl;
		if (!id || !ddl || !thingAnswer) { thingLinks.clear(); return; }
		if (describePanelSettings.compositionOpen) thingLinks.load(apiFetch, id, ddl);
		else thingLinks.retain(id, ddl);
	});
	const pointedThing = $derived(thingLinks.active === null ? null
		: (thingAnswer?.things ?? []).find((thing) => thing.thing === thingLinks.active) ?? null);
	const thingFrame = $derived.by(() => {
		const box = thingLinks.activeBox;
		if (!box || !pointedThing) return null;
		return { box, label: `${pointedThing.thing} ${pointedThing.what ?? ''}`.trim() };
	});
	function revealThing(thing: number): void {
		const line = thingLinks.units.find((unit) => unit.thing === thing)?.lines[0];
		if (line !== undefined) ddlViewer?.revealLine(line);
	}
	let ddlViewer = $state<DdlViewer | null>(null);
	async function loadPluginVocabulary() {
		type SaijikiPayload = {
			bundles?: SaijikiBundle[];
			categories: { key: string; name_ja: string; name_en: string; bundle: string; words: string[]; ids: string[]; facets: (string | null)[]; descriptions: (string | null)[] }[];
			plugins: PluginEntry[];
		};
		const fetchSaijiki = async (lang: 'ja' | 'en'): Promise<SaijikiPayload> => {
			const response = await apiFetch(`/api/saijiki?lang=${lang}`, { cache: "no-store" });
			if (!response.ok) throw new Error(`HTTP ${response.status}`);
			return await response.json() as SaijikiPayload;
		};
		const epoch = accountEpoch;
		try {
			// Both languages: highlighting matches the DDL's own language, which
			// follows instruction_lang and need not agree with the UI language.
			const [ja, en] = await Promise.all([fetchSaijiki('ja'), fetchSaijiki('en')]);
			if (epoch !== accountEpoch) return;
			if (Array.isArray(ja.bundles)) hydrateSaijikiBundles(ja.bundles);
			hydrateSaijiki(
				ja.categories.map((c) => ({ key: c.key, label: c.name_ja, en: c.name_en, bundle: c.bundle, words: c.words, ids: c.ids, facets: c.facets, descriptions: c.descriptions }))
			);
			hydrateSaijikiEn(
				en.categories.map((c) => ({ key: c.key, label: c.name_ja, en: c.name_en, bundle: c.bundle, words: c.words, ids: c.ids, facets: c.facets, descriptions: c.descriptions }))
			);
			pluginEntries = ja.plugins ?? [];
		} catch (error) {
			if (epoch !== accountEpoch) return;
			// keep the bundled saijiki snapshot; only plugin words are cleared
			pluginEntries = [];
			console.warn("failed to load saijiki vocabulary", error);
		}
	}

	async function loadPublicAppInfo() {
		chatgptPlanAvailable = false;
		currentRenderEngineVersion = null;
		currentOnpuEngineVersion = null;
		currentDdlVersion = null;
		currentDdlEngineVersion = null;
		currentScoreVersion = null;
		try {
			const r = await fetch('/api/info', {
				cache: 'no-store',
				credentials: 'same-origin'
			});
			if (!r.ok) throw new Error(`HTTP ${r.status}`);
			const data = await r.json() as { developer_mode?: boolean; single_user_mode?: boolean; chatgpt_plan_available?: boolean; thumbnail_hidpi?: boolean; render_engine_version?: string; onpu_engine_version?: string; ddl_version?: string; ddl_engine_version?: string; score_version?: string };
			developerMode = data.developer_mode === true;
			singleUserMode = data.single_user_mode === true;
			if (singleUserMode) {
				shareTarget = null;
				if (history.forShareOnly) history.setForShareOnly(false);
				if (historyManager.forShareOnly) historyManager.setForShareOnly(false);
			}
			if (data.chatgpt_plan_available !== true) {
				modelCatalogRequest++;
				settings.chatgpt.reset();
				clearChatGPTReferences();
				availableModelCatalog = availableModelCatalog.filter((group) => group.id !== 'chatgpt');
				availableVisionModelCatalog = availableVisionModelCatalog.filter((group) => group.id !== 'chatgpt');
			}
			setThumbnailHidpi(data.thumbnail_hidpi === true);
			currentRenderEngineVersion = typeof data.render_engine_version === 'string'
				? data.render_engine_version
				: null;
			currentOnpuEngineVersion = typeof data.onpu_engine_version === 'string' ? data.onpu_engine_version : null;
			// The layer versions come from the same public info response.
			currentDdlVersion = typeof data.ddl_version === 'string' ? data.ddl_version : null;
			currentDdlEngineVersion = typeof data.ddl_engine_version === 'string' ? data.ddl_engine_version : null;
			currentScoreVersion = typeof data.score_version === 'string' ? data.score_version : null;
		} catch (error) {
			console.warn('failed to load public app info', error);
		}
	}

	// Server-owned client limit. Any authenticated user may read it; only admins
	// may change it, so a failure keeps the built-in default rather than blocking.
	async function loadClientConfig() {
		try {
			const r = await apiFetch('/api/client-config', { cache: 'no-store' });
			if (!r.ok) throw new Error(`HTTP ${r.status}`);
			const data = await r.json() as { render_fanout_limit?: number; description_meter?: unknown; image_upload_notice?: unknown; binding_protocol_version?: unknown };
			if (Number.isFinite(data.render_fanout_limit)) renderFanoutLimit = Number(data.render_fanout_limit);
			bindingProtocolVersion = typeof data.binding_protocol_version === 'string' ? data.binding_protocol_version : null;
			applyMeterSwitches(data.description_meter);
			applyImageUploadNotice(data.image_upload_notice);
		} catch (error) {
			console.warn('failed to load client config', error);
		}
	}

	/** The author's own change. A running demo saves its settings too, and says nothing. */
	async function saveDemoSettings(next: DemoSettings): Promise<void> {
		const save = await demo.saveSettings(next);
		if (save === 'saved') settingSaveNotice.saved('demo');
		else if (save) settingSaveNotice.stays('demo', save.failed);
	}

	async function completeAuthentication(source: 'resume' | 'login'): Promise<void> {
		if (source === 'login') history.clear();
		// At once: another account's sign-in drops what was kept.
		const kept = keptWriting.of(session.currentUser?.id);
		// The failure that ended the session is no news to the one signing in.
		work.error = work.reloadError = null;
		// A sign-in warns again before the first picture is painted.
		if (source === 'login' && session.currentUser) forgetUploadNotice(String(session.currentUser.id));
		// The strip's first page needs neither the paper sizes nor the model
		// list, so it is read alongside them. The first work opens as soon as
		// the strip is read and the paper sizes are known; it does not wait for
		// the model list (5.9 s on 5173, 2026-12-03). What the list fills in
		// afterwards is display only (model names through the references), and
		// the work's own draw choices are not replaced by it: the user's draw
		// defaults were applied from /api/auth/me before this runs, so the
		// list's repeat of them leaves the opened work's choices alone.
		const historyLoaded = Promise.all([history.fetchOffset(0), history.fetchTrashPage()]);
		historyLoaded.catch(() => {});
		try {
			const defaults = await loadSettingsDefaults(apiFetch);
			demo.setDefaults(defaults.demo_settings);
		} catch (error) {
			console.warn('failed to load settings defaults', error);
		}
		await loadCanvasFormats();
		const loads = Promise.all([
			loadAvailableModels(),
			settings.userAdministration.load(),
			settings.loadStatus(),
			batch.loadPromptHistory(),
			demo.loadSettings(),
			loadPluginVocabulary(),
			loadExportTemplates(),
			// The page may still be open from before the session ended.
			...(settings.opened && settings.tab === 'examples' ? [examples.load()] : []),
			loadClientConfig(),
			...(source === 'login' ? [loadColorCatalogs()] : [])
		]);
		loads.catch(() => {});
		await historyLoaded;
		if (kept) await putPageWritingBack(kept);
		else if (historyItems.length > 0) loadIteration(0);
		await loads;
		demo.reconcilePromptModel(demoPromptModelCatalog, availableModelsLoaded);
	}

	function resetAfterSignedOut(): void {
		accountEpoch += 1;
		pendingModelSettings = null;
		if (settings.opened && settings.mode === 'model') settings.close();
		work.resetDrawDefaultsOwner();
		cancelConfirmation();
		settingSaveNotice.forget();
		stopNotice.forget();
		work.clearForSignedOut();
		ddlDialogOpen = false;
		ddlDialogNode = null;
		ddlDialogInitial = '';
		restoredDescription = null;
		titleEdit.close();
		grab.forget();
		ddlRangePreview = null;
		userMenuOpen = false;
		demo.resetForSignedOut();
		demoPromptModelCatalog = [];
		exportTemplates = [];
		exportTemplateStatus = null;
		examplePickerOpen = false;
		examples.forget();
		settings.resetForLoggedOut();
		chatgptPlanAvailable = false;
		modelCatalogRequest++;
		disableModelReferences();
		availableModelCatalog = availableModelCatalog.filter((group) => group.id !== 'chatgpt');
		availableVisionModelCatalog = availableVisionModelCatalog.filter((group) => group.id !== 'chatgpt');
		history.clear();
		libraryMounted = false;
		lineageState.reset();
		lineageBrowsingState.reset();
	}

	type KeptPageWriting = {
		writing: KeptWriting;
		title: ReturnType<WorkTitleEdit['toKeep']>;
		moved: ReturnType<GrabSession['toKeep']>;
		editor: { edit: DdlEditorEdit; mode: 'new' | 'edit'; node: LineageNode | null; initial: string; placements: Placements } | null;
		description: DescriptionEdit | null;
		examples: ReturnType<typeof examples.toKeep>;
	};

	/** The session ended by itself: the author's writing waits in this page's memory for them. */
	function keepWritingOverExpiry(userId: string): void {
		const writing = work.writingToKeep();
		const edit = ddlDialogOpen ? ddlDialogComponent?.editToKeep() ?? null : null;
		const description = descriptionWindow.toKeep?.() ?? null;
		const moved = grab.toKeep(), exampleTexts = examples.toKeep();
		const written = writing.fields.length > 0 || !!writing.batchFile || !!edit || !!description || !!moved || !!exampleTexts;
		// The choices for the next drawing come back too, but are not called writing.
		keptWriting.keep(userId, !written && !writing.choices ? null : {
			writing, description, title: titleEdit.toKeep(), moved, examples: exampleTexts,
			editor: edit && { edit, mode: ddlDialogMode, node: ddlDialogNode, initial: ddlDialogInitial, placements: dialogPlacements },
		}, written);
	}

	/** Its author signed in again: the writing goes back in place, over the work it
	 *  belonged to. A work that no longer opens leaves the words, without a parent. */
	async function putPageWritingBack(kept: KeptPageWriting): Promise<void> {
		const epoch = accountEpoch;
		const open = (id: string | null | undefined) => !id ? null : loadBatchSavedWork(apiFetch, id).then((item) => item.trashed ? null : item, () => null);
		const editorWorkId = kept.editor?.node?.history?.id;
		const [item, editorItem] = await Promise.all([open(kept.writing.workId), open(editorWorkId)]);
		if (epoch !== accountEpoch) return;
		if (item) {
			loadIterationItem(item);
			// The canvas takes the work's name before the writing may let go of it.
			await tick();
		}
		work.putWritingBack(kept.writing, item !== null);
		if (kept.title) titleEdit.putBack(kept.title);
		if (item && kept.moved && kept.moved.workId === item.id) void grab.begin(kept.moved.workId, kept.moved.laid);
		if (kept.editor) {
			ddlDialogReturnFocus = null;
			ddlDialogMode = editorItem ? kept.editor.mode : 'new';
			ddlDialogNode = editorItem ? kept.editor.node : null;
			ddlDialogInitial = kept.editor.initial;
			ddlDialogRestored = kept.editor.edit;
			dialogPlacements = kept.editor.placements;
			ddlDialogError = null;
			ddlDialogOpen = true;
		}
		restoredDescription = kept.description;
		if (kept.examples) examples.putWritingBack(kept.examples);
		keptWriting.drop();
	}

	// ── Models ──────────────────────────────────────────────
	let stage1Provider  = $state<Provider>('');
	let stage1Model     = $state<string>('');
	let stage2Provider  = $state<Provider>('');
	let stage2Model     = $state<string>('');
	let visionProvider  = $state<Provider>('');
	let visionModel     = $state<string>('');
	let okugakiModel    = $state<string>('');
	let currentResultStarState = $state<HistoryStarProjection | null>(null);
	const visibleThumbCount = $derived(Math.max(1, Math.floor((windowWidth - 40) / 89)));
	const history = new HistoryBrowsingState({
		apiFetch,
		signedIn: () => !!session.authToken,
		drawing: () => work.loading,
		visible: () => document.visibilityState === 'visible',
		navigationLocked: () => demoRunning,
		currentHistoryId: () => canvasHistoryId,
		currentItem: () => work.displayedHistoryItem,
		managerPageSize: estimatedHistoryManagerPageSize,
		onFiltersCleared: showHistoryFiltersClearedNotice
	});
	const historyManager = history.manager;
	let libraryMounted = $state(false);
	let canvasPanelHandle = $state<{
		openDirectActionMenu: () => Promise<void>;
		focusCurrentWork: () => Promise<void>;
		runCurrentWorkAction: (action: 'composition-form' | 'layout') => Promise<void>;
	} | null>(null);
	let libraryFocusRequest = $state(0);
	$effect(() => {
		if (historyManager.open) libraryMounted = true;
	});
	const historyMutations = new HistoryMutations({
		apiFetch,
		signedIn: () => !!session.authToken,
		browsing: history,
		currentItem: () => canvasWork.shown,
		setCurrentItem: (item) => canvasWork.replace(item),
		applyCurrentResultStarState: (item) => {
			const historyId = work.result?.history_id ?? null;
			if (!work.displayedHistoryItem && historyId && item.id === historyId) {
				currentResultStarState = { id: historyId, starred: item.starred, note: item.note };
			}
		},
		applyLineageStarState: (item) => lineageState.applyStarState(item),
		applyLineageForRevisionState: (item) => lineageState.applyForRevisionState(item),
		applyLineageForShareState: (item) => lineageState.applyForShareState(item),
		focusedLineageNodeId: () => lineageState.graph?.focus_node_id ?? null,
		reloadLineage: (nodeId) => lineageState.load(nodeId, true),
		// The displayed work left for the trash and its neighbour takes its place by
		// itself. Unfinished writing is not replaced: then nothing takes the place.
		// While a run draws over its picture, the run's end settles the canvas.
		displayCurrentItem: (item) => {
			if (work.runHoldsPicture) return;
			// What was moved in the work went with it.
			grab.end();
			if (writingLostByShowing(item).length > 0) work.dropDisplayedWork();
			else loadIterationItem(item);
		},
		clearCurrentWork: () => { if (!work.runHoldsPicture) work.dropDisplayedWork(); },
		// The sharing dialog says so itself, beside its switch.
		markFailed: (mark, cause) => { if (mark !== 'share' || !shareTarget) noticeHistoryMutationFailed(cause); }
	});
	const toggleHistoryStar = historyMutations.toggleStar;
	const toggleHistoryForRevision = historyMutations.toggleForRevision;
	const toggleHistoryForShare = historyMutations.toggleForShare;
	const historyItems = $derived(history.items);
	const historyTotal = $derived(history.total);
	const historyOffset = $derived(history.offset);
	const historyCursor = $derived(history.cursor);
	const historyWindowSize = $derived(history.windowSize);
	const historyPage = $derived(history.page);
	const historyTotalPages = $derived(history.totalPages);
	const historyStarredOnly = $derived(history.starredOnly);
	const historyForRevisionOnly = $derived(history.forRevisionOnly);
	const historyForShareOnly = $derived(history.forShareOnly);
	const historyModelFilter = $derived(history.modelFilter);
	const historyStripFiltered = $derived(history.filtered);
	const trashTotal = $derived(history.trashTotal);
	let confirmAction = $state<Confirmation | null>(null);
	// A question put aside for another one is answered no: something may be
	// waiting for it, and would otherwise wait for ever.
	function requestConfirmation(next: Confirmation): void {
		const replaced = confirmAction;
		confirmAction = next;
		replaced?.cancelRun?.();
	}
	function cancelConfirmation(): void {
		const cancel = confirmAction?.cancelRun;
		confirmAction = null;
		cancel?.();
	}
	function runConfirmation(): void {
		const run = confirmAction?.run;
		confirmAction = null;
		run?.();
	}
	function runSecondaryConfirmation(): void {
		const run = confirmAction?.secondaryRun;
		confirmAction = null;
		run?.();
	}
	function confirmDiscardEdits(run: () => void, cancelRun: () => void): void {
		if (confirmAction) return;
		confirmAction = { heading: t().ddlDiscardEdits, message: t().ddlDiscardMessage, runLabel: t().ddlDiscardConfirm, destructive: true, run, cancelRun };
	}

	// ── Batch derived ────────────────────────────────────────
	const batchRunning = $derived(batch.running);
	const batchSketchGrainLabel = $derived(
		sketchModeLabel(sketchModeOf(batch.sketchGrain), getLang() === 'ja')
	);
	const demoRunning = $derived(demo.running);

	// ── History ─────────────────────────────────────────────
	// A prediction, used only for the first fetch made before the manager opens.
	// The canonical page size is what the manager measures on its own grid
	// (calculatePageSize() in HistoryManager.svelte); this estimate never
	// overrides it. minCardWidth mirrors the minmax() in that component's
	// .history-thumb-grid rule and must move whenever the CSS does.
	function estimatedHistoryManagerPageSize(): number {
		const modalWidth = Math.max(320, windowWidth * 0.8);
		const modalHeight = Math.max(280, windowHeight * 0.8);
		const gridWidth = Math.max(1, modalWidth - 20);
		const gridHeight = Math.max(1, modalHeight - 94);
		const gap = 8;
		const minCardWidth = 142;
		const columns = Math.max(1, Math.floor((gridWidth + gap) / (minCardWidth + gap)));
		const cardWidth = Math.max(minCardWidth, (gridWidth - gap * (columns - 1)) / columns);
		const imageWidth = Math.max(1, cardWidth - 12);
		const cardHeight = imageWidth * 58 / 82 + 75;
		const rows = Math.max(1, Math.floor((gridHeight + gap) / (cardHeight + gap)));
		return Math.max(historyWindowSize, Math.min(100, columns * rows));
	}


	async function pushHistory(it: Iteration, options: SaveHistoryOptions = {}): Promise<Iteration | null> {
		return saveHistoryItem(it, options, {
			catalogId: resolveCatalogId(work.tabCatalogSelection()),
			catalogMode: work.drawOptions.catalog.mode,
			canvasAspectId: effectiveCanvasAspectId(),
			instructionLang: work.instructionLang,
			uiLang: getLang()
		}, {
			apiFetch,
			signedIn: () => !!session.authToken,
			apiError,
			ensureSvg: ensureIterationSvg,
			composeFallbackFor: (item) => item.compose_fallback
				?? (typeof item.compose_fallback_used === 'boolean' ? composeFallbackValue(item) : null),
			refreshCountedUser: async () => { await session.refreshGenerationCount(); },
			activeHistoryId: () => canvasHistoryId,
			currentOffset: () => historyOffset,
			fetchOffset: async (offset, fetchOptions) => {
				const refreshed = await history.fetchOffset(offset, fetchOptions);
				if (refreshed === 'found' || refreshed === 'missing') {
					const id = canvasWork.shown?.id;
					if (id) refreshDisplayedLineageMaximum(history.items.find((item) => item.id === id));
				}
				return refreshed;
			},
			clearSelection: () => history.clearSelection()
		});
	}

	async function saveCurrentDemoToHistory(): Promise<void> {
		await demo.saveCurrent({
			stage1Model: qualifiedModelRef(stage1Provider, stage1Model),
			stage2Model: qualifiedModelRef(stage2Provider, stage2Model),
			effectiveCatalogId: resolveCatalogId(work.tabCatalogSelection()),
			canvasAspectId: effectiveCanvasAspectId(),
			instructionLang: work.instructionLang,
			uiLang: getLang(),
			savedStatus: t().demoSavedCurrent,
			onSaved: (saved) => { work.result = saved; },
			refreshHistory: async () => {
				await history.fetchOffset(0);
			},
		});
	}

	function toggleHistorySelection(id: string) {
		historyManager.toggleSelection(id);
	}

	function selectAllManagedHistory() {
		historyManager.toggleSelectAll();
	}

	// The confirmation has closed by the time the request answers, so a failure
	// opens the same dialog as a notice. A refused request leaves every work
	// where it was; saying nothing let a failed delete read as a finished one.
	/** The works last moved to the trash or deleted, whose preview the Library closes. */
	let libraryRemovedIds = $state.raw<string[]>([]);

	function postHistoryIds(path: HistoryBulkMutationPath, ids: string[]): void {
		historyMutations.postIds(path, ids).then(() => {
			if (path !== '/api/history/restore') libraryRemovedIds = ids;
		}).catch(noticeHistoryMutationFailed);
	}

	function noticeHistoryMutationFailed(cause: unknown): void {
		const reason = cause instanceof HistoryMutationError
			? describeApiError(cause.detail, cause.status)
			: cause instanceof Error ? cause.message : String(cause);
		requestConfirmation({ heading: t().historyMutationFailed, message: reason, hideCancel: true, run: () => {} });
	}

	function askTrash(ids: string[]) {
		if (ids.length === 0) return;
		requestConfirmation({
			heading: t().confirmTrashRun,
			message: t().confirmTrashMessage(ids.length),
			runLabel: t().confirmTrashRun,
			run: () => postHistoryIds('/api/history/trash', ids)
		});
	}

	// Nothing is lost by a restore, so nothing is asked.
	function restoreFromTrash(ids: string[]) {
		if (ids.length > 0) postHistoryIds('/api/history/restore', ids);
	}

	function askPermanentDelete(ids: string[]) {
		if (ids.length === 0) return;
		requestConfirmation({
			heading: t().confirmPermanentDeleteRun,
			message: t().confirmPermanentDeleteMessage(ids.length),
			runLabel: t().confirmPermanentDeleteRun,
			destructive: true,
			run: () => postHistoryIds('/api/history/permanent-delete', ids)
		});
	}

	function loadIteration(idx: number) {
		if (demoRunning) return;
		const item = history.select(idx);
		if (item) loadIterationItem(item);
	}



	const refinement = createRefinementCoordinator({
		apiFetch,
		apiError,
		work,
		session: refinementSession,
		watchStop: stopNotice.watch,
		history: {
			syncToItem: (item) => history.syncToItem(item)
		},
		// Derived drawings use the tab's choices (an opened work's, by default),
		// not the legacy user setting (one source, 2026-11-05).
		models: {
			stage1: () => work.tabModelRef('stage1'),
			stage2: () => work.tabModelRef('stage2'),
			label: statusModelName,
			shortLabel: (model) => modelShortName(model)
		},
		catalog: {
			defaultId: () => defaultCatalogId,
			effectiveId: () => resolveCatalogId(work.tabCatalogSelection()),
			available: () => colorCatalogs,
			name: catalogName
		},
		render: {
			canvasAspectId: effectiveCanvasAspectId,
			wild: () => effectiveRefineWild,
			layoutWild: () => effectiveRefineWild,
			fanoutLimit: () => renderFanoutLimit
		},
		seeds: {
			composition: createSafeIntegerSeed
		},
		workOnCanvas: () => canvasWork.shown,
		// "Start a new root" is about the next drawing. A refinement is always of
		// the work on the canvas, so its options are that work's children.
		lineageParentId: () => currentLineageNodeId,
		ensureVisibleLineageParentId: async () => await ensureVisibleLineageParentId() ?? currentLineageNodeId,
		pushHistory,
		resetTargetScopedState
	});

	const modelInspection = createModelInspection({
		availableModelCatalog: () => availableModelCatalog,
		result: () => work.result,
		stage1Provider: () => splitModelReference(work.tabModelRef('stage1'), availableModelCatalog).provider ?? stage1Provider,
		stage1Model: () => splitModelReference(work.tabModelRef('stage1'), availableModelCatalog).model,
		stage2Provider: () => splitModelReference(work.tabModelRef('stage2'), availableModelCatalog).provider ?? stage2Provider,
		stage2Model: () => splitModelReference(work.tabModelRef('stage2'), availableModelCatalog).model,
		currentUser: () => session.currentUser,
		setCurrentUser: (user) => session.setCurrentUser(user as UserItem),
		beginSettingsUpdate: () => session.beginSettingsUpdate(),
		acceptSettingsUpdate: (token, user) => session.acceptSettingsUpdate(token, user as UserItem),
		apiFetch,
		describeApiError,
		selectionSaved: () => settingSaveNotice.saved('model-compare'),
		selectionNotSaved: (cause) => settingSaveNotice.stays('model-compare', cause),
	});

	// The "change the model" dialog: each picked model draws an option, and a
	// model that failed is marked in the picker.
	async function generateModelCandidates(): Promise<void> {
		modelInspection.recordFailures(await refinement.generateModelCandidates(modelInspection.drawableModels()));
	}

	async function replayHistoryItem(it: Iteration, source: ReplaySource = outputTab) {
		if (demoRunning || work.reloading) return;
		const contextVersion = refinement.contextVersion;
		work.reloading = true;
		work.reloadError = null;
		try {
			const comparison = await replaySavedHistoryItem(it, source, {
				effectiveCatalogId: resolveCatalogId(work.tabCatalogSelection()),
				effectiveCanvasAspectId: effectiveCanvasAspectId(),
				currentRenderEngineVersion,
				renderPayload: (item, catalogId) => ({
					...refinement.workReferencePayload(item.id),
					...renderSettingsPayload('render-score', {
						...colorCatalogOverride(catalogId),
						...wildOverride(Boolean(item.render_wild))
					})
				}),
				versionMismatchMessage: (recorded, current) => t().historyReplayVersionMismatch(recorded, current),
				versionNotRecordedMessage: (current) => t().historyReplayVersionNotRecorded(current)
			}, {
				apiFetch,
				apiError,
				ensureSvg: ensureIterationSvg,
				acceptRendered: () => contextVersion === refinement.contextVersion
			});
			if (!comparison) return;
			work.replayComparison = comparison;
		} catch (e) {
			if (contextVersion === refinement.contextVersion) work.reloadError = e instanceof Error ? e.message : String(e);
		} finally {
			work.reloading = false;
		}
	}

	async function saveReplayAsChild(): Promise<void> {
		const comparison = work.replayComparison;
		if (!comparison) return;
		const wasSaved = Boolean(comparison.savedItem);
		const saved = await saveReplayComparison(comparison, pushHistory, t().replayComparisonSaveFailed);
		if (!saved || wasSaved || work.replayComparison !== comparison) return;
		// Refresh the existing owners without switching the comparison's source.
		await Promise.allSettled([
			historyManager.fetch(),
			...(saved.lineage_node_id ? [lineageState.load(saved.lineage_node_id, true)] : []),
		]);
	}

	function closeReplayComparison() {
		if (work.replayComparison?.saving) return;
		const source = work.replayComparison?.source;
		work.replayComparison = null;
		if (!source) return;
		if (source === 'history-manager') {
			historyManager.open = true;
			return;
		}
		outputTab = source;
	}

// A lineage node's work carries no derivation of its own: its edge to the
// parent does. Opened from the lineage, the work takes that edge's kind and
// metadata, as the history list's item has them (step 4c: the thesis source).
function lineageNodeWork(node: LineageNode): NonNullable<LineageNode['history']> {
	const history = node.history!;
	const edge = lineageState.graph?.edges.find((entry) => entry.child_node_id === node.id);
	if (!edge) return history;
	return { ...history, derivation_kind: edge.derivation_kind, derivation_metadata: edge.metadata ?? {} } as NonNullable<LineageNode['history']>;
}

async function openLineageNode(node: LineageNode): Promise<boolean> {
	if (!node.history || !(await leaveWriting(node.history))) return false;
	loadIterationItem(lineageNodeWork(node));
	outputTab = 'lineage';
	work.lineageDetached = false;
	await lineageState.load(node.id, true);
	return true;
}

// In the Lineage tab, double-click opens the work in Canvas; single-click only selects it.
async function openLineageNodeInCanvas(node: LineageNode): Promise<boolean> {
	if (!node.history || !(await leaveWriting(node.history))) return false;
	loadIterationItem(lineageNodeWork(node));
	outputTab = 'canvas';
	return true;
}

async function toggleLineageStar(node: LineageNode, event?: Event): Promise<void> {
	if (!node.history?.id) return;
	await toggleHistoryStar({ id: node.history.id, starred: !!node.history.starred }, event);
}

async function toggleLineageForRevision(node: LineageNode, event?: Event): Promise<void> {
	if (!node.history?.id) return;
	await toggleHistoryForRevision({ id: node.history.id, for_revision: !!node.history.for_revision }, event);
}

function lineageCatalogId(node: LineageNode): string {
	return node.history?.render_color_catalog_id ?? node.history?.catalog_id ?? resolveCatalogId(work.tabCatalogSelection());
}

function lineageCanvasAspectId(node: LineageNode): CanvasAspectId {
	return normalizeCanvasAspectId(node.history?.render_canvas_aspect_id ?? node.history?.score?.canvas ?? effectiveCanvasAspectId());
}

async function showNewLineageChild(historyId: string | null | undefined, nodeId: string | null | undefined): Promise<void> {
	await focusSavedLineageChild(historyId, nodeId, {
		fetchOffset: (offset, options) => history.fetchOffset(offset, options),
		filtered: () => historyStripFiltered,
		clearFilters: () => {
			showHistoryFiltersClearedNotice(history.clearFilters());
		},
		items: () => historyItems,
		displayCurrentItem: (item) => {
			// The saved child becomes the lineage focus without replacing an
			// unfinished description or next-drawing conditions in the left pane.
			outputTab = 'lineage';
			loadIterationItem(item, { preserveAuthoring: true });
		},
		loadLineage: (id) => lineageState.load(id, true),
		missingIdentityError: () => new Error(getLang() === 'ja' ? '描画結果を系譜へ保存できませんでした。' : 'The finished work could not be saved to the lineage.'),
		missingWorkError: () => new Error(getLang() === 'ja' ? '保存した作品を読み込めませんでした。' : 'The saved work could not be loaded.')
	});
}

/** False when the author declined to go on from a fallback work, so the dialog keeps
 *  the words. */
async function drawLineageDescriptionEdit(node: LineageNode, text: string, signal?: AbortSignal, wild?: boolean | null, model?: string): Promise<boolean> {
	const sourceText = trimBatchWhitespace(text);
	if (!sourceText || !node.history?.id) return true;
	const parent = node.history, parentId = node.history.id;
	// Ask before the words are carried into a child (contract § stage 4).
	if (!(await work.confirmFallbackRefine(parent)) || !(await leaveMoved())) return false;
	if (!(await work.selectHistoryAuthority(parentId, parent.pipeline_variation_id, signal))) return true;
	// The edit dialog's stop aborts `signal`, which reaches only the request
	// that starts the run; cancel the run as the DDL dialog does. Without this
	// the stop did nothing until every attempt had timed out.
	const cancelRun = () => work.cancelPipelineRun();
	signal?.addEventListener('abort', cancelRun, { once: true });
	try {
		const view = await work.keepWriting(() => work.authorDescription(sourceText, {
			sourceText,
			stage1Model: model, stage2Model: model,
			canvasAspectId: lineageCanvasAspectId(node),
			lineageParentNodeId: node.id,
			placement: work.drawDefaults.describe.placement,
			derivationKind: 'description_edit',
			derivationMetadata: { edited_from_history_id: parentId },
			// The dialog supplies its own choice; otherwise the parent's recorded one
			// (not recorded reads as off, as opening the work reads it).
			renderOverrides: {
				...colorCatalogOverride(lineageCatalogId(node)),
				...wildOverride(wild ?? recordedWild(parent))
			},
		}, signal));
		// A cancelled run hands back its last view instead of throwing; a stop
		// keeps the dialog open all the same.
		signal?.throwIfAborted();
		await showNewLineageChild(view.result?.history_id, view.result?.lineage_node_id);
		return true;
	} finally {
		signal?.removeEventListener('abort', cancelRun);
	}
}

/** Redraw a saved work with the sketch off or on, as its child. The
 *  sketch is asked again (or dropped) -- replaying the stored one would leave
 *  the choice dead. */
/** A derived drawing's stroke limit: the work's recorded choice; unrecorded is off. */
function recordedWild(item: { draw_options?: RecordedDrawOptions | null } | null | undefined): boolean {
	return item?.draw_options?.wild === 'on';
}

async function drawLineageSketchGrain(node: LineageNode, mode: SketchMode, signal?: AbortSignal, wild = recordedWild(node.history), model?: string): Promise<boolean> {
	if (!node.history) return true;
	const parent = node.history;
	// Ask before the words are carried into a child (contract § stage 4).
	if (!(await work.confirmFallbackRefine(parent)) || !(await leaveMoved())) return false;
	const sourceText = parent.source_text ?? parent.input ?? '';
	if (!trimBatchWhitespace(sourceText)) return true;
	const rendered = await work.keepWriting(() => work.paintOne(sourceText, {
		sourceText,
		stage1Model: model, stage2Model: model,
		historyInput: sourceText,
		canvasAspectId: lineageCanvasAspectId(node),
		lineageParentNodeId: node.id,
		sketchMode: mode,
		// The paint stream reads no parent, so the child names the parent's
		// process words itself, as it names the stroke limit (P9, 2026-12-06).
		kotei: recordedKotei(parent.draw_options),
		placement: work.drawDefaults.describe.placement,
		derivationKind: 'sketch_grain_change',
		derivationMetadata: {
			edited_from_history_id: parent.id ?? null,
			from_sketch_state: parent.sketch_state ?? null,
			to_sketch_mode: mode
		},
		signal,
		renderOverrides: {
			...colorCatalogOverride(lineageCatalogId(node)),
			...wildOverride(wild)
		},
	}));
	await showNewLineageChild(rendered.history_id, rendered.lineage_node_id);
	return true;
}

/** Draw an edited DDL as the node's child. False when the author cancelled the
 *  fallback or the fit question, so the dialog keeps the text (DDL 26). */
async function drawLineageDdlEdit(node: LineageNode, editedDdl: string, signal?: AbortSignal): Promise<boolean> {
	const nextDdl = editedDdl.trim();
	if (!nextDdl || !node.history?.id) return true;
	const parent = node.history, parentId = node.history.id;
	// Ask before the words are carried into a child (contract § stage 4).
	if (!(await work.confirmFallbackRefine(parent)) || !(await leaveMoved())) return false;
	const sourceText = parent.source_text ?? parent.input ?? '';
	// An edited DDL that declares another ratio than the work's paper (DDL 26).
	const paperId = lineageCanvasAspectId(node);
	const fit = parent.image_ddl ? 'fit' : await work.chooseCanvasFit(
		await readDeclaredCanvasRatio(apiFetch, nextDdl, resolveInstructionLang(nextDdl, instructionLangOf(getLang())), describeApiError, signal), paperId);
	if (fit === null) return false;
	if (!(await work.selectHistoryAuthority(parentId, parent.pipeline_variation_id, signal))) return true;
	// The window of the displayed work was opened with the box's own text.
	const carried = ddlDialogInitial !== '' && ddlDialogInitial === work.ddl;
	const view = await work.keepWriting(() => work.authorDdl(nextDdl, {
		sourceText,
		canvasAspectId: paperId,
		...(fit === 'fit' ? { canvasFit: 'contain' as const }
			: fit === 'stretch' ? { canvasFit: 'none' as const } : {}),
		lineageParentNodeId: node.id,
		derivationKind: 'ddl_edit',
		derivationMetadata: { edited_from_history_id: parentId },
		// The model is the input panel's for its tab; the stroke limit is the
		// work's recorded one, off when unrecorded (2026-11-19, the author).
		renderOverrides: {
			...colorCatalogOverride(lineageCatalogId(node)),
			...wildOverride(recordedWild(parent))
		},
	}, signal, dialogPlacements.draft), carried ? ['instructions'] : []);
	await showNewLineageChild(view.result?.history_id, view.result?.lineage_node_id);
	return true;
}

// Draw a standalone artwork authored directly in DDL (no instruction, no parent).
// False when the author cancelled the fit question, so the dialog keeps the text.
async function drawNewDdl(rawDdl: string, signal?: AbortSignal, importedPlugins?: ImportedPlugin[]): Promise<boolean> {
	const nextDdl = rawDdl.trim();
	if (!nextDdl) return true;
	// A DDL without a declaration is given the paper's; one written for
	// another ratio is fitted into the paper or drawn to it (DDL 26).
	const paperId = effectiveCanvasAspectId();
	// The new work takes the boxes over. The instructions the window was opened
	// with are not lost: they are what is drawn. One question for one press: the
	// question about the paper names the writing too.
	const carried = ddlDialogInitial !== '' && ddlDialogInitial === work.ddl;
	const lost = writingLostByRun(work.unfinishedWriting, 'new-instructions').filter((field) => !(carried && field === 'instructions'));
	const fit = await work.chooseCanvasFit(
		await readDeclaredCanvasRatio(apiFetch, nextDdl, resolveInstructionLang(nextDdl, instructionLangOf(getLang())), describeApiError, signal), paperId, lost);
	if (fit === null) return false;
	if (fit === 'inherit' && !(await askToLeave(lost, 'new'))) return false;
	work.beginNewAuthoring();
	await work.authorDdl(nextDdl, {
		canvasAspectId: paperId,
		...(fit === 'fit' ? { canvasFit: 'contain' as const }
			: fit === 'stretch' ? { canvasFit: 'none' as const } : {}),
		displayLabel: 'DDL',
		...(importedPlugins?.length ? { importedPlugins } : {}),
	}, signal);
	return true;
}

function openNewDdlDialog(): void {
	ddlDialogReturnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
	ddlDialogMode = 'new';
	ddlDialogRestored = null;
	ddlDialogNode = null;
	ddlDialogInitial = '';
	dialogPlacements=new Placements();
	ddlDialogError = null;
	ddlDialogOpen = true;
}

// Description tab entry to the same dialog. Edit mode needs a lineage node, so
// resolve the displayed artwork's node from the loaded graph, fetching the
// lineage first when that tab has not been opened in this session.
async function openCurrentDdlEditor(): Promise<void> {
	const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
	const nodeId = currentLineageNodeId;
	if (!nodeId) {
		// Instructions that belong to no work are drawn as a new one.
		if (!canWriteUnownedDdl) return;
		openNewDdlDialog();
		ddlDialogInitial = work.ddl ?? '';
		return;
	}
	const item = work.displayedHistoryItem ?? historyItems.find((entry) => entry.id === work.result?.history_id) ?? null;
	if (!lineageState.graph?.nodes.some((entry) => entry.id === nodeId)) await lineageState.load(nodeId, true);
	const node = lineageState.graph?.nodes.find((entry) => entry.id === nodeId) ?? null;
	if (!node) return;
	openLineageDdlEditor(node.history ? node : { ...node, history: item }, opener);
	ddlDialogInitial = work.ddl ?? ddlDialogInitial;
}

function openLineageDdlEditor(node: LineageNode, opener = document.activeElement instanceof HTMLElement ? document.activeElement : null): void {
	ddlDialogReturnFocus = opener;
	ddlDialogMode = 'edit';
	ddlDialogRestored = null;
	ddlDialogNode = node;
	ddlDialogInitial = node.history?.ddl ?? '';
	dialogPlacements=new Placements();
	if(node.history?.id && node.history.id===canvasHistoryId) dialogPlacements.draft=placements.draft;
	ddlDialogError = null;
	ddlDialogOpen = true;
}

// Resolves the displayed saved work for the canvas work menu. Loading this
// read-only lineage projection must not select the work again, because that
// would replace an unfinished description in the authoring pane.
async function resolveCurrentLineageNode(): Promise<LineageNode | null> {
	const nodeId = currentLineageNodeId;
	if (!nodeId) return null;
	if (!lineageState.graph?.nodes.some((entry) => entry.id === nodeId)) await lineageState.load(nodeId, true);
	const node = lineageState.graph?.nodes.find((entry) => entry.id === nodeId) ?? null;
	if (!node || node.state === 'tombstone' || node.redacted || !node.history?.id || node.history.trashed) return null;
	return node;
}

// A direct refinement returns to the newest saved child after an actual save.
// Loading the child keeps the unfinished authoring pane unchanged.
async function focusLatestRefinementChild(parentNodeId: string, knownChildNodeIds: Set<string>): Promise<boolean> {
	await lineageState.load(parentNodeId, true);
	const graph = lineageState.graph;
	const childNodeIds = new Set(graph?.edges.filter((edge) => edge.parent_node_id === parentNodeId).map((edge) => edge.child_node_id));
	const latestChild = graph?.nodes
		.filter((node) => childNodeIds.has(node.id) && !knownChildNodeIds.has(node.id) && node.state !== 'tombstone' && !node.redacted && !!node.history?.id && !node.history.trashed)
		.sort((left, right) => right.at - left.at)[0];
	if (!latestChild?.history) return false;
	loadIterationItem(latestChild.history, { preserveAuthoring: true });
	outputTab = 'lineage';
	await lineageState.load(latestChild.id, true);
	return true;
}

function closeDdlDialog(): void {
	if (ddlDialogDrawing) return;
	ddlDialogOpen = false;
}

// Refresh the lineage tree when the comparison dialog closes so adopted
// results (saved as children) appear without reopening the tab.
async function refreshLineageAfterRefine(): Promise<void> {
	const focusId = work.displayedHistoryItem?.lineage_node_id ?? work.result?.lineage_node_id ?? lineageState.graph?.focus_node_id;
	if (!focusId) return;
	await lineageState.load(focusId, true);
	refreshDisplayedLineageMaximum(lineageState.graph?.nodes.find((node) => node.id === focusId)?.history);
}

function refreshDisplayedLineageMaximum(fresh: Iteration | null | undefined): void {
	const displayed = canvasWork.shown;
	if (displayed?.id && displayed.id === fresh?.id && fresh.lineage_max_generation != null
		&& fresh.lineage_max_generation !== displayed.lineage_max_generation) {
		canvasWork.replace({ ...displayed, lineage_max_generation: fresh.lineage_max_generation });
	}
}

// This browser's draft of the dialog's target (new: one per account, edit: one per work).
const ddlDialogDraftKey = $derived(ddlDraftKey({ owner: session.currentUser?.id, mode: ddlDialogMode, historyId: ddlDialogNode?.history?.id }));

async function handleDdlDialogDraw(nextDdl: string, signal?: AbortSignal, importedPlugins?: ImportedPlugin[]): Promise<void> {
	if (ddlDialogDrawing) return;
	ddlDialogDrawing = true;
	ddlDialogError = null;
	const draftKey = ddlDialogDraftKey;
	// The dialog's stop aborts `signal`, which reaches only the request that
	// starts the run. The execution on the server and the polling that waits
	// for it end when the pipeline is cancelled, as the description panel's
	// stop does. Without this the stop did nothing, and the dialog -- which
	// cannot be closed while drawing -- stayed until the model answered.
	const cancelRun = () => work.cancelPipelineRun();
	signal?.addEventListener('abort', cancelRun, { once: true });
	try {
		const drawn = ddlDialogMode === 'edit' && ddlDialogNode
			? await drawLineageDdlEdit(ddlDialogNode, nextDdl, signal)
			: await drawNewDdl(nextDdl, signal, importedPlugins);
		// A cancelled run hands back its last view instead of throwing; a stop
		// keeps the dialog open all the same, as a cancelled question does.
		signal?.throwIfAborted();
		if (drawn) {
			clearDdlDraft(draftKey);
			ddlDialogOpen = false;
		}
	} catch (cause) {
		if (cause instanceof PipelineApiError && cause.detail.code === 'model_not_offered') {
			// Choose another model rather than read the refusal (2026-12-09, the author).
			openDdlModelSelection();
		} else if (cause instanceof PipelineApiError) {
			ddlDialogError = describeDrawingApiErrorDetail(cause.detail, cause.status, t());
		// Aborted by the dialog stop button: keep the dialog open, no error.
		} else if (!(cause instanceof DOMException && cause.name === 'AbortError') && !(cause instanceof Error && cause.name === 'AbortError')) {
			ddlDialogError = cause instanceof Error ? cause.message : String(cause);
		}
	} finally {
		signal?.removeEventListener('abort', cancelRun);
		ddlDialogDrawing = false;
	}
}

async function saveLineageNote(node: LineageNode, note: string): Promise<void> {
	await saveSavedLineageNote(node, note, {
		apiFetch,
		contextVersion: () => refinement.contextVersion,
		applyStarState: (item) => historyMutations.applyStarState(item),
		loadLineage: (id) => lineageState.load(id, true)
	});
}

function detachLineage(): void {
	work.detachLineage();
	outputTab = 'canvas';
}

const currentLineageNodeId = $derived(work.displayedHistoryItem?.lineage_node_id ?? work.result?.lineage_node_id ?? null);
const placementWorkKey = $derived.by(() => ddlWorkKey(canvasHistoryId, work.result));
const placements = $derived.by(() => {
	// A draft record belongs to one work, including while switching tabs.
	void placementWorkKey;
	return new Placements();
});
let dialogPlacements = $state(new Placements());
const retainCompletionWork = stableCompletionWork();
const currentCompletionWork: CompletionRangeWork | null = $derived.by(() => {
	const historyId = work.displayedHistoryItem?.id ?? work.result?.history_id;
	const view = work.pipelineView;
	if (view && (!historyId || view.result?.history_id === historyId)) return retainCompletionWork({ execution_id: view.execution_id });
	return retainCompletionWork(historyId ? { history_id: historyId } : null);
});
const dialogCompletionWork: CompletionRangeWork | null = $derived.by(() => {
	const historyId = ddlDialogMode === 'edit' ? ddlDialogNode?.history?.id : null;
	if (!historyId) return null;
	const view = work.pipelineView;
	return view?.result?.history_id === historyId ? { execution_id: view.execution_id } : { history_id: historyId };
});
// The description tab's edit button needs both a node to branch from and a DDL
// to load into the editor.
	// The language the shown DDL is read in: the one recorded when it was
	// drawn, else the Server's auto rule on the text itself.
	const shownDdlLang = $derived.by((): ResolvedInstructionLang | null => {
		if (work.ddl === null) return null;
		const recorded = work.result?.instruction_lang_resolved ?? work.displayedHistoryItem?.instruction_lang_resolved;
		if (recorded === 'ja' || recorded === 'en') return recorded;
		return resolveInstructionLang(work.ddl, instructionLangOf(getLang()));
	});
	// Instructions left in the box after their work went to the trash.
	const canWriteUnownedDdl = $derived(work.ddl !== null && !work.displayedHistoryItem && !work.result);
const canEditCurrentDdl = $derived(canWriteUnownedDdl || (!!currentLineageNodeId && !!(work.displayedHistoryItem?.ddl ?? work.ddl)));
	const rangeEditingLocked = $derived(demoRunning || work.loading || work.reloading || refinementSession.gridBusy || grab.open);
	function insertDdlWordFromDrawer(word: string): void {
		if (!session.uiVisibility.ddl_tools || ddlDialogOpen || !canEditCurrentDdl || rangeEditingLocked) return;
		ddlViewer?.insertWord(word);
	}
	$effect(() => {
		work.result;
		work.displayedHistoryItem;
		outputTab;
		ddlRangePreview = null;
	});

// Why the shown work's description is held, and which of its things were moved
// by hand, can be further up its lineage than its own edge.
const shownHeldBy = $derived(work.displayedHistoryItem?.description_locked ? heldBy(work.displayedHistoryItem, lineageState.graph)
	: work.result?.image_ddl ? 'picture' : 'edited');
const shownMovedByHand = $derived.by(() => {
	const ancestor = inheritedOf(work.displayedHistoryItem)?.historyId;
	return ancestor ? thingsMovedByHand(work.displayedHistoryItem, lineageState.graph, ancestor) : new Set<number>();
});

$effect(() => {
	if (outputTab === 'lineage' && currentLineageNodeId) void lineageState.load(currentLineageNodeId);
});
$effect(() => {
	work.result; // Opening the same work again drops the lineage read for it.
	const nodeId = currentLineageNodeId;
	if (nodeId && asksItsLineage(work.displayedHistoryItem) && !lineageState.graph?.nodes.some((node) => node.id === nodeId)) void lineageState.load(nodeId);
});

	function resetTargetScopedState(options: { preserveVariationCandidates?: boolean; preserveLineageBrowsing?: boolean } = {}): void {
		refinement.resetTarget(options);

		modelInspection.reset();

		work.reloadError = null;
		work.replayComparison = null;

		lineageState.reset();
		if (!options.preserveLineageBrowsing) lineageBrowsingState.reset();
	}

	/** Put an opened work's choices into its tab, by the shared core's rule
	 *  (recorded value; off for an unrecorded switch; the tab default otherwise). */
	async function adoptWorkOptions(recorded: RecordedDrawOptions | null | undefined, tab: DrawTab, signal?: AbortSignal): Promise<void> {
		const sequence = work.beginWorkOptions(tab);
		if (!session.currentUser) return;
		try {
			const response = await apiFetch('/api/auth/me/draw-options/for-tab', {
				method: 'POST', headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ options: recorded ?? {}, tab }), signal,
			});
			if (!response.ok) throw new Error(`HTTP ${response.status}`);
			const answer = await response.json() as { options: DrawOptions };
			if (!signal?.aborted) work.adoptWorkOptions(sequence, tab, answer.options);
		} catch (cause) {
			if (!signal?.aborted) console.warn('failed to adopt the opened work\'s drawing choices', cause);
		}
	}

	let openedWorkController: AbortController | null = null;
	// A work opened from the lineage graph (a node, or the child just saved by a
	// refinement) carries the graph's history row, which has no composition: not
	// its own record (description_ddl) nor the one it keeps (composition_inherited).
	// Once the history listing holds the work, its composition joins the work shown
	// (step 3, 2026-11-13: "Composition and laws" said there was no record).
	function adoptListedComposition(it: Iteration, signal: AbortSignal): void {
		// By id: the state wraps a plain object in a proxy, so a work built here
		// (a lineage node's work with its edge, step 4c) is never the same object.
		// The signal already drops an older opening.
		if (signal.aborted || !it.id || canvasWork.shown?.id !== it.id) return;
		const listed = history.items.find((item) => item.id === it.id);
		if (!listed || listed === it || (listed.description_ddl == null && listed.composition_inherited == null)) return;
		if (it.description_ddl != null || it.composition_inherited != null) return;
		canvasWork.replace({ ...canvasWork.shown, description_ddl: listed.description_ddl, composition_inherited: listed.composition_inherited });
	}

	// A work opened from the lineage graph carries the graph's history row, which
	// has no saved context: no stage times nor tokens by stage. Once the history
	// listing holds the work, the result log takes the listed work's numbers
	// (2026-12-10), unless the reader has moved on or a run has replaced them.
	function adoptListedNumbers(it: Iteration, signal: AbortSignal): void {
		if (signal.aborted || !it.id || work.displayedHistoryItem?.id !== it.id || (work.result?.history_id ?? it.id) !== it.id) return;
		const listed = history.items.find((item) => item.id === it.id);
		if (!listed || listed === it) return;
		work.showSavedWorkNumbers(projectHistoryCurrentWork(listed).result);
	}

	function loadIterationItem(it: Iteration, options: { preserveAuthoring?: boolean; /** The picture stays as large, and where, it is. */ keepView?: boolean } = {}) {
		if (demoRunning) return;
		// Opened over itself, a work shows as it is saved.
		if (grab.phase !== 'saved') grab.end();
		openedWorkController?.abort();
		const signal = (openedWorkController = new AbortController()).signal;
		const preserveLineageTab = outputTab === 'lineage';
		const projection = projectHistoryCurrentWork(it);
		const sameTree = !!lineageBrowsingState.treeId && it.lineage_root_node_id === lineageBrowsingState.treeId;
		resetTargetScopedState({ preserveLineageBrowsing: sameTree });
		work.pendingCanvasAspectDerivation = null;
		work.displayedHistoryItem = it;
		const imageWork = !!it.image_ddl || it.image_provenance != null;
		void adoptWorkOptions(it.draw_options, imageWork ? 'image' : 'describe', signal);
		if (it.id) void work.selectHistoryAuthority(it.id, it.pipeline_variation_id, signal).catch((error) => { if (!signal.aborted) console.warn(error); });
		void history.syncToItem(it, signal).then(() => {
			adoptListedComposition(it, signal);
			adoptListedNumbers(it, signal);
		});
		work.lineageDetached = false;
		if (!options.preserveAuthoring) {
			if (work.inputMode !== 'batch') work.inputMode = imageWork ? 'image' : 'single';
			if (imageWork && work.inputMode === 'image') {
				work.clearImage();
				work.showImageProvenance(it.image_provenance ?? '');
			}
			work.input = projection.sourceText;
			work.ddl = projection.ddl;
			work.ddlGeneratedBaseline = projection.ddl;
			work.settleWriting();
			work.thinking = projection.thinking;
			work.stage1UserPrompt = projection.sourceText;
			work.adoptSketch(projection.sketchText, projection.sketchGrain, projection.sourceText, projection.sketchState);
		}
		work.result = projection.result;
		work.showSavedWorkNumbers(projection.result);
		work.error = null;
		outputTab = preserveLineageTab ? 'lineage' : 'canvas';
		if (preserveLineageTab && it.lineage_node_id) void lineageState.load(it.lineage_node_id, true);
		if (!options.keepView) canvasViewport.fit();
		// The listing carries thumbnails, not drawings, so the work being put on
		// the canvas fetches its own. One request for the one work being looked
		// at, rather than a page of them for the one that gets opened.
		if (!it.svg && it.id) void fillCanvasSvg(it, signal, options.keepView);
	}

	/** Put the fetched drawing on the canvas, unless the reader has moved on. */
	async function fillCanvasSvg(it: Iteration, signal: AbortSignal, keepView = false): Promise<void> {
		const target = it.id;
		const svg = await ensureIterationSvg(it, signal);
		if (signal.aborted || !svg || canvasWork.shown?.id !== target || !work.result) return;
		const filled = { ...work.result, svg };
		canvasWork.keepFor(filled);
		work.result = filled;
		if (!keepView) canvasViewport.fit();
	}

	const currentRenderedAt = $derived.by(() => {
		// The same work the strip names (held while a drawing runs over its picture).
		const at = statusHistoryItem?.at ?? work.result?.history_at ?? null;
		return at == null ? null : new Date(at).toLocaleString(getLang() === 'ja' ? 'ja-JP' : 'en-US', {
			year: 'numeric',
			month: 'numeric',
			day: 'numeric',
			hour: '2-digit',
			minute: '2-digit'
		});
	});


	// ── Leaving unsaved writing ─────────────────────────────
	// Asked where the author opens another work, before the selection moves, so
	// that staying leaves the work, the selection and the writing as they are.
	// loadIterationItem does not ask: a run's result, a sign-in and a deleted
	// work's neighbour also go through it.
	/** True to go on. `item` is the work to be opened, when it is known already. */
	function leaveWriting(item?: Iteration): Promise<boolean> {
		if (demoRunning) return Promise.resolve(true);
		return askToLeave(writingLostByShowing(item), 'open');
	}

	/** What showing a work in the boxes would replace; the work may not be known yet. */
	function writingLostByShowing(item?: Iteration): WritingField[] {
		return writingLostByOpening(work.unfinishedWriting, {
			imageWork: item ? !!item.image_ddl || item.image_provenance != null : null,
			batch: work.inputMode === 'batch',
		});
	}

	function askToLeave(lost: readonly WritingField[], step: Parameters<typeof leaveQuestion>[1]): Promise<boolean> {
		if (lost.length === 0) return Promise.resolve(true);
		return new Promise((resolve) => {
			requestConfirmation({
				...leaveQuestion(lost, step, t()), destructive: true,
				run: () => resolve(true), cancelRun: () => resolve(false),
			});
		});
	}

	/** A drawing asked for in a window leaves the boxes alone, but takes the picture. */
	function leaveMoved(): Promise<boolean> {
		return askToLeave(work.unfinishedWriting.filter((field) => field === 'moved'), 'new');
	}

	/** Out of moving things, back to the saved picture. */
	async function leaveGrab(): Promise<boolean> {
		if (!grab.writing.text) return true;
		return new Promise((resolve) => {
			requestConfirmation({
				heading: t().grabLeaveHeading, message: t().grabLeaveMessage,
				runLabel: t().grabLeaveRun, cancelLabel: t().grabLeaveStay, destructive: true,
				run: () => resolve(true), cancelRun: () => resolve(false),
			});
		});
	}

	/** The work saved from the moved picture takes the canvas. What the author has unfinished in the boxes stays there. */
	function showGrabbedWork(item: Iteration): void {
		loadIterationItem(item, { preserveAuthoring: writingLostByShowing(item).length > 0, keepView: true });
		outputTab = 'canvas';
		void canvasPanelHandle?.focusCurrentWork();
	}

	/** Reloading or closing the tab loses all of it, also what waits for its author
	 *  to sign in again. The demo shows none. */
	function writingLostByUnload(): boolean {
		return keptWriting.waiting || !!session.currentUser && !demoRunning && work.unfinishedWriting.length > 0;
	}

	/** The next sign-in opens the newest work over the boxes. */
	async function signOut(): Promise<void> {
		const lost: WritingField[] = [...(writingLostByUnload() ? work.unfinishedWriting : []), ...(examples.dirty ? ['examples' as const] : [])];
		if (!(await askToLeave(lost, 'sign-out'))) return;
		await session.logout();
		keptWriting.drop();
	}

	/** A past batch picked from the list replaces the text in the box. */
	async function replaceBatchText(text: string): Promise<boolean> {
		const lost = work.unfinishedWriting.filter((field) => field === 'batch');
		if (!(await askToLeave(lost, 'replace'))) return false;
		if (batch.running || batch.resuming) return false;
		batch.input = text;
		return true;
	}

	/** The same for a step through the listing; a step with nowhere to go asks nothing. */
	async function leaveForPlace(destination: Iteration | 'elsewhere' | null): Promise<boolean> {
		if (!destination) return false;
		return leaveWriting(destination === 'elsewhere' ? undefined : destination);
	}

	async function openStripWork(item: Iteration): Promise<void> {
		if (await leaveWriting(item)) loadIterationItem(item);
	}

	/** One work older. */
	async function gotoPrev() {
		if (!(await leaveForPlace(history.destination('work', 'older')))) return;
		const item = await history.move('older');
		if (!item) return;
		// Read after the await, not before it. Read before, a tab the user chose
		// while the page was arriving was quietly put back to the one they left.
		const preservedTab = outputTab;
		loadIterationItem(item);
		outputTab = preservedTab;
	}

	/** One work newer. */
	async function gotoNext() {
		if (!(await leaveForPlace(history.destination('work', 'newer')))) return;
		const item = await history.move('newer');
		if (!item) return;
		const preservedTab = outputTab;
		loadIterationItem(item);
		outputTab = preservedTab;
	}

	async function gotoLatest() {
		if (!(await leaveForPlace(history.destination('work', 'latest')))) return;
		const item = await history.move('latest');
		if (item) loadIterationItem(item);
	}

	async function gotoOldest() {
		if (!(await leaveForPlace(history.destination('page', 'oldest')))) return;
		const item = await history.movePage('oldest');
		if (item) loadIterationItem(item);
	}

	async function gotoHistoryNewerPage(): Promise<void> {
		if (!(await leaveForPlace(history.destination('page', 'newer')))) return;
		const item = await history.movePage('newer');
		if (item) loadIterationItem(item);
	}

	async function gotoHistoryOlderPage(): Promise<void> {
		if (!(await leaveForPlace(history.destination('page', 'older')))) return;
		const item = await history.movePage('older');
		if (item) loadIterationItem(item);
	}

	async function gotoHistoryLatestPage(): Promise<void> {
		if (!(await leaveForPlace(history.destination('page', 'latest')))) return;
		const item = await history.movePage('latest');
		if (item) loadIterationItem(item);
	}

	async function gotoHistoryOldestPage(): Promise<void> {
		if (!(await leaveForPlace(history.destination('page', 'oldest')))) return;
		const item = await history.movePage('oldest');
		if (item) loadIterationItem(item);
	}

	async function jumpToHistoryPage(page: number): Promise<void> {
		if (page === historyPage + 1 || !(await leaveWriting())) return;
		const item = await history.jumpToPage(page);
		if (item) loadIterationItem(item);
	}

	// Both canvas controls and the strip pager read one owner projection.
	const historyNavButtonsDisabled = $derived(history.navDisabled);
	const historyPageNavDisabled = $derived(history.pageDisabled);
	// Null while the work on the canvas is not in the listing: no number is its place.
	const navPos       = $derived(historyCursor < 0 ? null : historyOffset + historyCursor + 1);
	// ── Saijiki ─────────────────────────────────────────────
	function handleKeydown(e: KeyboardEvent) {
		// The confirmation takes its own keys; nothing behind it moves or closes.
		if (confirmAction) return;
		if (e.key === 'Escape' && ((e.target instanceof Element && e.target.closest('[data-settings-nested-dialog]')) || document.querySelector('[data-settings-nested-dialog], .settings-modal [role="dialog"][aria-modal="true"]'))) return;
		if (e.target instanceof Element && e.target.closest('dialog[open], [role="menu"]')) return;
		// A field that undoes its own edit on Escape (the Library's page number).
		if (e.key === 'Escape' && e.target instanceof Element && e.target.closest('[data-escape-undoes-edit]')) return;
		if (e.key === 'Escape') {
			// One press closes one thing: moving things of the picture goes on.
			if (grab.open && (saijikiOpen || userMenuOpen || session.profileOpen || settings.opened || catalogOpen || historyManager.open)) e.preventDefault();
			saijikiOpen = false;
			userMenuOpen = false;
			if (session.profileOpen) session.closeProfile();
			if (settings.opened) settings.close();
			if (catalogOpen) cancelCatalogSelection();
			historyManager.open = false;
		}
		if (!shouldIgnoreCanvasShortcut(e)) handleCanvasKeydown(e);
	}

	function shouldIgnoreCanvasShortcut(e: KeyboardEvent) {
		if (!session.currentUser || session.profileOpen || settings.opened || catalogOpen || historyManager.open || confirmAction) return true;
		const target = e.target;
		if (!(target instanceof HTMLElement)) return false;
		if (target.isContentEditable) return true;
		return !!target.closest('input, textarea, select, [contenteditable="true"]');
	}

	function handleDocClick(e: MouseEvent) {
		if (userMenuOpen && userMenuWrapEl && !userMenuWrapEl.contains(e.target as Node)) userMenuOpen = false;
		if (canvasAspectMenuOpen) canvasAspectMenuOpen = false;
	}

	// ── Model selection ─────────────────────────────────────
	function setStage1Provider(v: Provider) {
		if (settings.opened && settings.mode === 'model') modelSelectionEdited = true;
		stage1Provider = v; stage1Model = modelsFor(v)[0]?.id ?? stage1Model;
	}
	function setStage1Model(v: string) {
		stage1Model = v;
	}
	function setStage2Provider(v: Provider) {
		stage2Provider = v; stage2Model = modelsFor(v)[0]?.id ?? stage2Model;
	}
	function setStage2Model(v: string) {
		stage2Model = v;
	}
	function setDrawingModel(provider: Provider, model: string) {
		setStage1Provider(provider);
		setStage1Model(model);
		setStage2Provider(provider);
		setStage2Model(model);
	}
	function setVisionProvider(v: Provider) {
		if (settings.opened && settings.mode === 'model') modelSelectionEdited = true;
		visionProvider = v;
		visionModel = visionModelsFor(v)[0]?.id ?? visionModel;
	}
	function setVisionModel(v: string) {
		visionModel = v;
	}

	function createSafeIntegerSeed(excluded: Set<number> = new Set()): number {
		for (let attempt = 0; attempt < 32; attempt += 1) {
			let seed: number;
			if (typeof globalThis.crypto?.getRandomValues === 'function') {
				const words = new Uint32Array(2);
				globalThis.crypto.getRandomValues(words);
				seed = ((words[0] ?? 0) & 0x1fffff) * 0x100000000 + (words[1] ?? 0);
			} else {
				seed = Math.floor(Math.random() * (Number.MAX_SAFE_INTEGER + 1));
			}
			if (!excluded.has(seed)) return seed;
		}
		throw new Error('Could not allocate a unique seed');
	}

	const unsavedRefinementPreview = $derived(!!work.result && !work.result.lineage_node_id && !!work.result.lineage_parent_node_id && !!work.result.derivation_kind);

	/**
	 * Say that a strip filter was cleared, because nothing else says it.
	 *
	 * Clearing it is a rescue and stays: a work reached from somewhere else --
	 * a lineage, a shared link, the manager -- can be unstarred, and leaving the
	 * filter on would put the user in front of a strip their work is not in. But
	 * the filter button goes back to off on its own, which reads as the press
	 * having failed. Same mechanism as the lineage notice above: a string and a
	 * five second timer.
	 */
	function showHistoryFilterClearedNotice(text: string): void {
		historyStarredFilterNotice = text;
		if (historyStarredFilterNoticeTimer !== null) window.clearTimeout(historyStarredFilterNoticeTimer);
		historyStarredFilterNoticeTimer = window.setTimeout(() => {
			historyStarredFilterNotice = null;
			historyStarredFilterNoticeTimer = null;
		}, 5000);
	}

	function historyClearedFilterLabel(filter: HistoryClearedFilter): string {
		switch (filter) {
			case 'starred': return t().historyClearedFilterStarred;
			case 'forRevision': return t().historyClearedFilterForRevision;
			case 'forShare': return t().historyClearedFilterForShare;
			case 'model': return t().historyClearedFilterModel;
			case 'instructionLang': return t().historyDescriptionLanguage;
			case 'search': return t().historyClearedFilterSearch;
		}
	}

	/** Name every filter that was cleared, the model included; nothing cleared says nothing. */
	function showHistoryFiltersClearedNotice(cleared: HistoryClearedFilter[]): void {
		if (cleared.length === 0) return;
		showHistoryFilterClearedNotice(t().historyFiltersClearedNotice(cleared.map(historyClearedFilterLabel)));
	}

	function currentLineageParentId(): string | null {
		if (work.lineageDetached) return null;
		return work.displayedHistoryItem?.lineage_node_id ?? work.result?.lineage_node_id ?? null;
	}

async function ensureLineageParentId(): Promise<string | null> {
	const existing = currentLineageParentId();
	// A saved work needs no saving, also when the next drawing is detached from it.
	if (existing || !work.result || work.result.lineage_node_id || !work.ddl || !work.result.lineage_parent_node_id || !work.result.derivation_kind) return existing;
	const saved = await pushHistory({
		...work.result,
		input: trimBatchWhitespace(work.input), ddl: work.ddl, score: work.result.score, svg: work.result.svg, at: Date.now(),
		elapsed_ms: work.result.elapsed_total_ms ?? 0,
		tokens_in: (work.result.tokens_in_stage1 ?? 0) + (work.result.tokens_in_stage2 ?? 0) || null,
		tokens_out: (work.result.tokens_out_stage1 ?? 0) + (work.result.tokens_out_stage2 ?? 0) || null,
	}, {
		sourceText: trimBatchWhitespace(work.input), selectSaved: true,
		lineageParentNodeId: work.result.lineage_parent_node_id,
		derivationKind: work.result.derivation_kind,
		derivationMetadata: work.result.derivation_metadata ?? {},
	});
	if (!saved?.lineage_node_id) return null;
	work.result = { ...work.result, history_id: saved.id, history_at: saved.at, lineage_node_id: saved.lineage_node_id, description_hash: saved.description_hash };
	return saved.lineage_node_id;
}

async function ensureVisibleLineageParentId(): Promise<string | null> {
	const materializingIntermediate = unsavedRefinementPreview;
	const nodeId = await ensureLineageParentId();
	if (materializingIntermediate && !nodeId) {
		work.error = t().lineageIntermediateSaveFailed;
		throw new Error(work.error);
	}
	return nodeId;
}


	// ── Download ────────────────────────────────────────────
	const savedWorkExportActions = makeSavedWorkExportActions({
		apiFetch, catalogName, formatDate: formatHistoryDate, previewText: historyPreviewText,
		rememberAnimation: (value) => exportSettings.rememberAnimation(session.currentUser?.id ?? null, value)
	});
	setContext('workpack-export', savedWorkExportActions.onDownloadWorkPack);

	// The canvas toolbar builds the card from the work it is showing, which is
	// the listed item when one is selected and the fresh drawing otherwise. The
	// seal comes from the same settings the history modal uses.
	async function downloadCurrentCard(): Promise<void> {
		const id = canvasHistoryId;
		if (!id) return;
		await downloadCard(apiFetch, id, exportSettings.card);
	}

	// The canvas button's clipboard copy: the picture alone, or the share card,
	// at the height chosen in Settings > Export > Clipboard. The picture is laid
	// on white, since an application that does not read transparency pastes it
	// as black. A refusal the author can act on throws ClipboardCopyRefused.
	async function copyCurrentWorkToClipboard(): Promise<void> {
		const unavailable = clipboardUnavailableReason(browserClipboardEnvironment());
		if (unavailable === 'insecure') throw new ClipboardCopyRefused(t().clipboardInsecure);
		if (unavailable) throw new ClipboardCopyRefused(t().clipboardUnsupported);
		const { format, height } = exportSettings.clipboard;
		let png: Promise<Blob>;
		if (format === 'card') {
			const id = canvasHistoryId;
			if (!id) throw new ClipboardCopyRefused(t().clipboardNeedsSavedWork);
			png = fetchCardPng(apiFetch, id, exportSettings.card, height);
		} else {
			const id = canvasHistoryId;
			const svg = work.result?.svg;
			if (!svg) throw new Error(t().clipboardCopyFailed);
			const aspect = getCanvasAspectOption(effectiveCanvasAspectId());
			const wm = exportSettings.watermark;
			png = (async () => {
				const renderSvg = wm?.enabled && wm.visible
					? await fetchWatermarkedSvg(apiFetch, {
							id,
							svg: id ? null : svg,
							profile: 'display',
							watermark: wm
						})
					: svg;
				const raw = await rasterizeSvgToPng(renderSvg, height, aspect, false);
				return wm?.enabled
					? stampPngWithWatermark(apiFetch, raw, {
							id,
							render_hash: id ? null : (work.result?.render_hash ?? null),
							created_at_ms: id ? null : (work.result?.history_at ?? null),
							export_kind: 'clipboard',
							watermark: wm
						})
					: raw;
			})();
		}
		await writePngToClipboard(png);
	}

	const copyPromptText = (kind: CopyKind, text: string | null | undefined): Promise<void> => copies.copy(kind, text ?? '');

	async function copyStatusHash(): Promise<void> {
		if (statusHashFull) await copies.copy('hash', statusHashFull);
	}

	function displayLatestBatchRender(): void {
		if (!batch.latestResult) return;
		work.result = batch.latestResult;
		work.ddl = batch.latestDdl;
		work.ddlGeneratedBaseline = batch.latestDdl;
		work.thinking = batch.latestThinking;
		outputTab = 'canvas';
		canvasViewport.fit();
	}

	function resumeBatchLatestFollow(): void {
		// Coming back to the tab is no order to replace what is being written.
		if (work.unfinishedWriting.includes('instructions')) return;
		resetTargetScopedState();
		batch.startFollowingLatest();
		work.displayedHistoryItem = null;
		history.clearSelection();
		displayLatestBatchRender();
		work.forkFromShownWork();
	}

	function statusModelName(m: string | null | undefined): string {
		return modelDisplayName(m);
	}

	function catalogName(id: string | null | undefined): string {
		return catalogById(colorCatalogs, id ?? defaultCatalogId)?.name ?? 'inku Default';
	}

	function svgAspect(svg: string | null | undefined): { ratioW: number; ratioH: number } | null {
		if (!svg) return null;
		const viewBox = svg.match(/\bviewBox="[^"]*?([\d.]+)\s+([\d.]+)\s+([\d.]+)\s+([\d.]+)"/);
		if (viewBox) {
			const width = Number(viewBox[3]);
			const height = Number(viewBox[4]);
			if (width > 0 && height > 0) return { ratioW: width, ratioH: height };
		}
		const widthMatch = svg.match(/\bwidth="([\d.]+)"/);
		const heightMatch = svg.match(/\bheight="([\d.]+)"/);
		const width = widthMatch ? Number(widthMatch[1]) : 0;
		const height = heightMatch ? Number(heightMatch[1]) : 0;
		return width > 0 && height > 0 ? { ratioW: width, ratioH: height } : null;
	}

	const statusStage1Model = $derived(work.displayedHistoryItem
		? (work.displayedHistoryItem.stage1_model ? statusModelName(work.displayedHistoryItem.stage1_model) : '-')
		: (work.result?.stage1_model ? statusModelName(work.result.stage1_model) : '-'));
	const statusStage2Model = $derived(work.displayedHistoryItem
		? (work.displayedHistoryItem.stage2_model ? statusModelName(work.displayedHistoryItem.stage2_model) : '-')
		: (work.result?.stage2_model ? statusModelName(work.result.stage2_model) : '-'));
	const statusStage1ModelOnly = $derived(work.displayedHistoryItem
		? (work.displayedHistoryItem.stage1_model ? modelShortName(work.displayedHistoryItem.stage1_model) : '-')
		: (work.result?.stage1_model ? modelShortName(work.result.stage1_model) : '-'));
	const statusStage2ModelOnly = $derived(work.displayedHistoryItem
		? (work.displayedHistoryItem.stage2_model ? modelShortName(work.displayedHistoryItem.stage2_model) : '-')
		: (work.result?.stage2_model ? modelShortName(work.result.stage2_model) : '-'));
	const nextStage1Model = $derived(statusModelName(work.tabModelRef('stage1')));
	const nextStage2Model = $derived(statusModelName(work.tabModelRef('stage2')));
	const nextCatalogName = $derived(work.drawOptions.catalog.mode === 'auto' ? (work.inputMode === 'image' ? t().imageCatalogAuto : t().colorCatalogAuto) : (catalogById(colorCatalogs, work.drawOptions.catalog.id)?.name ?? work.drawOptions.catalog.id));
	// The catalog a work was drawn with, named as it stands today. Two things
	// the bare name cannot say are said here instead of being papered over: an
	// id nothing current answers to is marked retired rather than shown as the
	// default, and a work saved before the colors were recorded is marked as
	// having no record -- that one draws from today's definition, not its own.
	const statusCatalogName = $derived.by(() => {
		const renderedWork = work.displayedHistoryItem ?? work.result ?? null;
		if (!renderedWork) return '-';
		const catalogId = renderedWork.render_color_catalog_id
			?? (work.displayedHistoryItem ? work.displayedHistoryItem.catalog_id : null)
			?? null;
		if (!catalogId) return '-';
		const plate = catalogNameplate(colorCatalogs, renamedCatalogIds, catalogId, renderedWork.render_color_catalog_name);
		const notes: string[] = [];
		if (plate.retired) notes.push(t().colorCatalogRetired);
		const colorMap = renderedWork.render_color_map;
		if (!colorMap || Object.keys(colorMap).length === 0) notes.push(t().colorCatalogNoRecord);
		return notes.length ? t().colorCatalogNote(plate.name, notes) : plate.name;
	});
	const currentCanvasAspect = $derived(getCanvasAspectOption(effectiveCanvasAspectId()));
	const displayCanvasAspect = $derived(svgAspect(work.result?.svg) ?? currentCanvasAspect);
	const statusCanvasName = $derived.by(() => {
		const canvasId = work.displayedHistoryItem?.render_canvas_aspect_id ?? work.displayedHistoryItem?.score?.canvas ?? work.result?.render_canvas_aspect_id ?? work.result?.score?.canvas ?? null;
		return canvasId ? getCanvasAspectOption(canvasId).label : '-';
	});
	// The digest, not the stored `<scheme>:<digest>`: the scheme is a property of
	// the value rather than part of it, and nothing in the app takes a prefixed
	// string as input. See lib/hashIdentity.ts.
	const statusHashFull = $derived(hashDigest(
		work.displayedHistoryItem?.render_hash
			?? work.result?.render_hash
			?? ''
	));
	const statusHashLabel = $derived((
		work.displayedHistoryItem?.render_hash_short
			?? work.displayedHistoryItem?.render_hash?.slice(-4)
			?? work.result?.render_hash_short
			?? work.result?.render_hash?.slice(-4)
			?? ''
	).toUpperCase());
	// Also while a drawing runs over its picture: the strip and the work's tools
	// keep naming the work the picture belongs to (author, 2026-11-05).
	const canvasWork: CanvasWork<Iteration> = new CanvasWork<Iteration>({
		displayed: () => work.displayedHistoryItem,
		setDisplayed: (item) => { work.displayedHistoryItem = item; },
		result: () => work.result,
		listed: () => historyItems,
	});
	const statusHistoryItem = $derived(canvasWork.shown);
	// The one answer to which saved work the canvas shows, listed in the strip or not.
	const canvasHistoryId: string | null = $derived(work.displayedHistoryItem?.id ?? work.result?.history_id ?? statusHistoryItem?.id ?? null);
	// Another work came on the canvas, or none is left on it: the strip's mark follows.
	$effect(() => {
		void canvasHistoryId;
		untrack(() => history.markDisplayed());
	});
	/** Why the things of the picture on the canvas cannot be moved now. */
	const grabLocked = $derived(demoRunning || work.loading || work.reloading || refinementSession.gridBusy || batch.running || batch.resuming || work.imageFolder.running);
	const grabBlockedReason = $derived(grabBlockedBy(!work.result || unsavedRefinementPreview ? null : {
		id: canvasHistoryId, trashed: statusHistoryItem?.trashed,
		// Only another's work says that it is shared, in the listing and in the lineage.
		shared: statusHistoryItem?.shared ?? historyItems.some((item) => item.id === canvasHistoryId && item.shared),
	}, grabLocked, t()));
	$effect(() => {
		const workId = grabBlockedReason === null ? canvasHistoryId : null;
		untrack(() => grab.follow(workId));
	});
	// A newly saved result can be on the canvas before it appears in the
	// history strip, and never does under a filter or on an older page. The
	// strip and the other readers read the result itself then; the star and
	// revision marks still need the work's id and a reactive projection of the
	// star, or the PATCH succeeds while the button redraws itself as unstarred.
	const markHistoryItem = $derived.by((): Iteration | HistoryItem | null => {
		if (statusHistoryItem) return statusHistoryItem;
		const historyId = work.result?.history_id;
		if (!historyId) return null;
		const projected = currentResultStarState?.id === historyId ? currentResultStarState : null;
		return { id: historyId, starred: projected?.starred ?? false, note: projected?.note ?? null } as HistoryItem;
	});
	const replayableStatusHistoryItem = $derived(
		statusHistoryItem && "score" in statusHistoryItem && "svg" in statusHistoryItem
			? statusHistoryItem as Iteration
			: null
	);
	const effectiveRefineWild = $derived(refineWildOverride ?? recordedWild(statusHistoryItem));
	const statusGeneration = $derived(statusHistoryItem?.lineage_generation ?? null);

	function formatHistoryDate(at: number): string {
		return new Date(at).toLocaleString(getLang() === 'ja' ? 'ja-JP' : 'en-US');
	}

	function historyModelStage1Short(it: Iteration): string {
		if (!it.stage1_model) return '-';
		return modelStripName(it.stage1_model);
	}

	function historyModelStage1Full(it: Iteration): string {
		return it.stage1_model ? statusModelName(it.stage1_model) : '-';
	}

	function historyModelStage2Full(it: Iteration): string {
		return it.stage2_model ? statusModelName(it.stage2_model) : '-';
	}

	function historyPreviewText(text: string): string {
		return text.length > 42 ? `${text.slice(0, 42)}...` : text;
	}

	function historyIndexLabel(index: number): number {
		return historyOffset + index + 1;
	}

	function openHistoryManager() {
		if (demoRunning) return;
		history.openManager();
	}

	async function openLibraryWork(item: Iteration, destination: 'canvas' | 'lineage' | 'refine'): Promise<void> {
		if (demoRunning || item.trashed) return;
		// Refining keeps the authoring boxes as they are.
		if (destination !== 'refine' && !(await leaveWriting(item))) return;
		if (destination === 'refine' && !(await leaveMoved())) return;
		loadIterationItem(item, { preserveAuthoring: destination === 'refine' });
		outputTab = destination === 'lineage' ? 'lineage' : 'canvas';
		historyManager.open = false;
		if (destination === 'lineage' && item.lineage_node_id) {
			libraryFocusRequest += 1;
			await lineageState.load(item.lineage_node_id, true);
		} else if (destination === 'canvas') {
			await canvasPanelHandle?.focusCurrentWork();
		}
		if (destination === 'refine') {
			await tick();
			await canvasPanelHandle?.openDirectActionMenu();
		}
	}

	function setHistoryStarredOnly(value: boolean) {
		history.setStarredOnly(value);
	}

	function setHistoryForRevisionOnly(value: boolean) {
		history.setForRevisionOnly(value);
	}

	function setHistoryForShareOnly(value: boolean) {
		history.setForShareOnly(value);
	}

	function setHistoryModelFilter(value: LibraryModelFilter | null) {
		history.setModelFilter(value);
	}

	$effect(() => {
		const q = trimBatchWhitespace(historyManager.search);
		if (!historyManager.open) return;
		historyManager.view;
		const handle = setTimeout(() => {
			untrack(() => { historyManager.searchChanged(q); });
		}, q ? 250 : 0);
		return () => clearTimeout(handle);
	});

	function tokenPair(input: number | null, output: number | null): string {
		return `${input ?? '-'}→${output ?? '-'}tok`;
	}
	function totalTokenPair(
		firstIn: number | null,
		firstOut: number | null,
		secondIn: number | null,
		secondOut: number | null,
	): string {
		const hasInput = firstIn !== null || secondIn !== null;
		const hasOutput = firstOut !== null || secondOut !== null;
		const input = hasInput ? (firstIn ?? 0) + (secondIn ?? 0) : null;
		const output = hasOutput ? (firstOut ?? 0) + (secondOut ?? 0) : null;
		return tokenPair(input, output);
	}
	const scoreJsonPayload = $derived.by(() => {
		if (!work.result) return null;
		const payload: Record<string, unknown> = {};
		if (work.result.stage1_model !== undefined) payload.stage1_model = work.result.stage1_model;
		if (work.result.stage2_model !== undefined) payload.stage2_model = work.result.stage2_model;
		if (work.result.render_platform !== undefined) payload.render_platform = work.result.render_platform;
		if (work.result.render_build_number !== undefined) payload.render_build_number = work.result.render_build_number;
		if (work.result.render_color_profile !== undefined) payload.render_color_profile = work.result.render_color_profile;
		if (work.result.render_engine_id !== undefined) payload.render_engine_id = work.result.render_engine_id;
		if (work.result.render_engine_version !== undefined) payload.render_engine_version = work.result.render_engine_version;
		if (work.result.ddl_version !== undefined) payload.ddl_version = work.result.ddl_version;
		if (work.result.ddl_engine_version !== undefined) payload.ddl_engine_version = work.result.ddl_engine_version;
		if (work.result.render_canvas_aspect !== undefined) payload.render_canvas_aspect = work.result.render_canvas_aspect;
		if (work.result.render_canvas_aspect_id !== undefined) payload.render_canvas_aspect_id = work.result.render_canvas_aspect_id;
		if (work.result.render_canvas_aspect_ratio !== undefined) payload.render_canvas_aspect_ratio = work.result.render_canvas_aspect_ratio;
		if (work.result.instruction_lang_requested !== undefined) payload.instruction_lang_requested = work.result.instruction_lang_requested;
		if (work.result.instruction_lang_resolved !== undefined) payload.instruction_lang_resolved = work.result.instruction_lang_resolved;
		const derivationMetadata = work.result.derivation_metadata ?? {};
		const resolvedLang = work.result.instruction_lang_resolved ?? null;
		payload.stage1_instruction_lang = typeof derivationMetadata.stage1_language === 'string' ? derivationMetadata.stage1_language : resolvedLang;
		payload.stage2_instruction_lang = typeof derivationMetadata.stage2_language === 'string' ? derivationMetadata.stage2_language : resolvedLang;
		if (work.result.ui_lang !== undefined) payload.ui_lang = work.result.ui_lang;
		if (work.result.render_hash !== undefined) payload.render_hash = work.result.render_hash;
		if (work.result.render_hash_short !== undefined) payload.render_hash_short = work.result.render_hash_short;
		if (work.result.render_color_catalog_id !== undefined) payload.render_color_catalog_id = work.result.render_color_catalog_id;
		if (work.result.render_color_catalog_name !== undefined) payload.render_color_catalog_name = work.result.render_color_catalog_name;
		if (work.result.render_color_catalog_sub !== undefined) payload.render_color_catalog_sub = work.result.render_color_catalog_sub;
		if (work.result.render_color_map !== undefined) payload.render_color_map = work.result.render_color_map;
		if (work.result.render_seed !== undefined) payload.render_seed = work.result.render_seed;
		if (work.result.composition_seed !== undefined) payload.composition_seed = work.result.composition_seed;
		if (work.result.interpretation_seed !== undefined) payload.interpretation_seed = work.result.interpretation_seed;
		if (work.result.description_hash !== undefined) payload.description_hash = work.result.description_hash;
		payload.elapsed_ms = work.displayedHistoryItem?.elapsed_ms ?? work.result.elapsed_total_ms;
		payload.tokens_in = work.displayedHistoryItem?.tokens_in ?? ((work.result.tokens_in_stage1 ?? 0) + (work.result.tokens_in_stage2 ?? 0) || null);
		payload.tokens_out = work.displayedHistoryItem?.tokens_out ?? ((work.result.tokens_out_stage1 ?? 0) + (work.result.tokens_out_stage2 ?? 0) || null);
		if (work.result.derivation_kind !== undefined) payload.derivation_kind = work.result.derivation_kind;
		if (work.result.derivation_metadata !== undefined) payload.derivation_metadata = work.result.derivation_metadata;
		payload.score = work.result.score;
		return payload;
	});
	const scoreJsonText = $derived(scoreJsonPayload ? JSON.stringify(scoreJsonPayload, null, 2) : '');
	const scoreJsonLines = $derived(scoreJsonText ? scoreJsonText.split('\n') : []);
	const scoreJsonSeparatorLine = $derived.by(() => {
		const index = scoreJsonLines.findIndex((line) => line.startsWith('  "score"'));
		return index >= 0 ? index : null;
	});
	function ddlColors(getSource: () => string | null) {
		let spans = $state.raw<{ quoted: Span[]; places: Span[] }>({ quoted: [], places: [] });
		$effect(() => {
			const source = getSource();
			spans = { quoted: [], places: [] };
			if (!source || !session.currentUser) return;
			const c = new AbortController();
			void placementRequest(apiFetch, 'placement-states', { source }, c.signal).then(data => {
				if (!c.signal.aborted) spans = {
					quoted: (data.placements as Placement[]).filter(p => p.quoted).map(p => p.words_span),
					places: ((data.ranges ?? []) as CoreRange[]).flatMap(r => r.name_span ? [r.name_span] : [])
				};
			}).catch(() => {});
			return () => c.abort();
		});
		return (source: string) => highlightDDL(source, null, [], spans.quoted, spans.places);
	}
	const highlightBatch = ddlColors(() => batch.activeDdl);
	const highlightDemo = ddlColors(() => demo.generatedDdl);
	const batchActiveDdlHighlighted = $derived(batch.activeDdl !== null
		? highlightBatch(batch.activeDdl)
		: escapeHtml(t().batchActiveDdlPending));
	const demoGeneratedDdlHighlighted = $derived(demo.generatedDdl !== null
		? highlightDemo(demo.generatedDdl)
		: '');

	function escapeHtml(value: string) {
		return value
			.replaceAll('&', '&amp;')
			.replaceAll('<', '&lt;')
			.replaceAll('>', '&gt;');
	}

	function handleCanvasKeydown(event: KeyboardEvent) {
		canvasViewport.handleKeydown(event, outputTab === 'canvas');
	}

	const historyNavSpan = $derived(history.windowSize);

	$effect(() => {
		void history.resize(visibleThumbCount);
	});

	// ── Mount ───────────────────────────────────────────────
	onMount(() => {
		windowWidth = window.innerWidth;
		windowHeight = window.innerHeight;
		// The old browser-only stroke-limit default is ignored and removed.
		try { localStorage.removeItem(LEGACY_WILD_DEFAULT_KEY); } catch { /* storage unavailable */ }
		function onResize() {
			windowWidth = window.innerWidth;
			windowHeight = window.innerHeight;
		}
		window.addEventListener('resize', onResize);
		document.addEventListener('keydown', handleKeydown, true);
		const externalHistoryRefreshTimer = window.setInterval(() => {
			void history.refreshExternal();
		}, HISTORY_EXTERNAL_REFRESH_MS);
		const checkBatchAfterDisconnect = () => {
			if (document.visibilityState === 'visible' && session.currentUser && work.inputMode === 'batch' && !batch.running && !batch.resuming) {
				const shared = apiFetch('/api/pipeline/batches', { cache: 'no-store' });
				void batch.refreshResume(shared);
				void work.refreshImageBatchResume(false, false, shared);
			}
		};
		const batchLeaseTimer = window.setInterval(checkBatchAfterDisconnect, 15_000);
		window.addEventListener('online', checkBatchAfterDisconnect);
		// Coming back to the tab still refreshes at once; what it no longer does
		// is jump the floor. Both of these fire on a single alt-tab.
		function onHistoryVisibilityChange() {
			if (document.visibilityState === 'visible') { void history.refreshExternal(true); checkBatchAfterDisconnect(); }
		}
		function onHistoryWindowFocus() {
			void history.refreshExternal();
		}
		document.addEventListener('visibilitychange', onHistoryVisibilityChange);
		window.addEventListener('focus', onHistoryWindowFocus);

		initLang();
		initMascot();
		try {
			settings.restoreDetail();
			loadPersistedSettings();
		} catch {}
		void (async () => {
			await Promise.all([loadColorCatalogs(), loadPublicAppInfo(), session.loadCurrentUser()]);
		})();

		return () => {
			window.removeEventListener('resize', onResize);
			document.removeEventListener('keydown', handleKeydown, true);
			window.clearInterval(externalHistoryRefreshTimer);
			window.clearInterval(batchLeaseTimer);
			window.removeEventListener('online', checkBatchAfterDisconnect);
			document.removeEventListener('visibilitychange', onHistoryVisibilityChange);
			window.removeEventListener('focus', onHistoryWindowFocus);
		};
	});

	// persist() reads every field it writes, so this effect tracks them all
	// without the page having to name them one by one.
	$effect(() => exportSettings.persist());
	// What this browser keeps of an author's own words and folders is read for
	// the account signed in, and leaves the page with it.
	$effect(() => {
		const owner = session.currentUser?.id ?? null;
		untrack(() => {
			exportSettings.setOwner(owner);
			batchFailureReportStore.setOwner(owner);
			work.imageFolder.setOwner(owner);
			void work.imageFolder.takeUnowned(async () => {
				const response = await apiFetch('/api/pipeline/batches', { cache: 'no-store' });
				const data = await response.json() as { batches?: { run_id: string }[] };
				return new Set((response.ok && data.batches || []).map((item) => item.run_id));
			}).catch((cause) => console.warn('failed to look up older picture folders', cause));
		});
	});
	$effect(() => imageProvenanceSettings.persist());
	$effect(() => {
		if (typeof document === 'undefined') return;
		document.documentElement.dataset.theme = session.darkMode ? 'dark' : 'light';
		// On the root element, since the settings, the library and every dialog
		// are drawn outside this page's own box.
		document.documentElement.dataset.tooltips = session.tooltipsEnabled ? 'on' : 'off';
	});
	$effect(() => {
		const mode = work.inputMode;
		const wasMode = previousInputMode;
		if (mode === wasMode) return;
		previousInputMode = mode;
		if (mode === 'batch' && !demoRunning && (work.activeRunMode === 'batch' || batch.latestResult)) {
			untrack(resumeBatchLatestFollow);
		} else if (wasMode === 'batch') {
			batch.stopFollowingLatest();
		}
		// Asked on arrival rather than kept up to date: works are saved from other
		// windows too, and the answer is only ever read here.
		if (mode === 'batch') void untrack(() => batch.refreshResume());
	});
</script>

<svelte:window onclick={handleDocClick} onbeforeunload={(event) => askBeforeUnload(event, writingLostByUnload() || grab.keeping || examples.dirty)} />

<!-- ══════════════════════════════════════════════════════════ -->
<!--  ROOT                                                       -->
<!-- ══════════════════════════════════════════════════════════ -->
{#if !session.currentUser}
	<AuthPanel
		bind:loginUserName={session.loginUserName}
		bind:loginPassword={session.loginPassword}
		bind:loginPasswordVisible={session.loginPasswordVisible}
		loginStatus={session.loginStatus}
		loggingIn={session.loggingIn}
		connectionLost={session.connectionLost}
		writingWaits={keptWriting.waiting}
		logoutUnsent={session.logoutUnsent}
		loggingOut={session.loggingOut}
		onLogoutAgain={() => session.logoutAgain()}
		onLogin={() => session.login()}
		appVersion={APP_VERSION}
		buildNumber={__BUILD_NUMBER__}
		{developerMode}
	/>
{:else}
<div
	class="root"
	class:ui-hide-input-modes={!session.uiVisibility.input_modes}
	class:ui-hide-drawing-settings={!session.uiVisibility.drawing_settings}
	class:ui-hide-ddl-tools={!session.uiVisibility.ddl_tools}
	class:ui-hide-detail-status={!session.uiVisibility.detail_status}
	class:ui-hide-work-tools={!session.uiVisibility.work_tools}
	class:ui-hide-history={!session.uiVisibility.history}
>
	<AppRail
		currentUser={session.currentUser}
		bind:userMenuOpen
		bind:userMenuWrapEl
		settingsOpen={settings.opened}
		darkMode={session.darkMode}
		buildNumber={__BUILD_NUMBER__}
		{developerMode}
		{singleUserMode}
		showAuxiliary={session.uiVisibility.auxiliary}
		uiMode={session.uiMode}
		tooltipsEnabled={session.tooltipsEnabled}
		themeSaving={session.themeSaving}
		tooltipsSaving={session.tooltipsSaving}
		onSetUiMode={(mode) => void session.updateUiMode(mode)}
		onToggleTooltips={() => void session.updateTooltipsEnabled(!session.tooltipsEnabled)}
		onToggleUserMenu={() => (userMenuOpen = !userMenuOpen)}
		onOpenProfile={() => { session.openProfile(); userMenuOpen = false; }}
		onLogout={() => void signOut()}
		onOpenSettings={() => settings.openSettings()}
		onToggleTheme={() => void session.updateUiTheme(!session.darkMode)}
		onOpenAppInfo={() => (appInfoOpen = true)}
	/>

	<!-- ══ BODY ══ -->
	<div class="main-shell" class:library-away={historyManager.open} inert={historyManager.open || ddlDialogOpen} aria-hidden={historyManager.open || ddlDialogOpen}>
		<div class="body">
			<!-- ── LEFT PANEL ── -->
			{#if !leftPanelCollapsed}
			{@const hasWorkRecord = work.inputMode !== 'batch' && (work.result !== null || work.ddl !== null || work.sketchText !== null || work.imageBeforeReviewDdl !== null || work.limitNotesShown.length > 0)}
			{@const selectedVisionRef = work.drawOptions.models.vision ?? qualifiedModelRef(visionProvider, visionModel)}
			{@const visionUnavailableReason = selectedVisionRef.startsWith('chatgpt:') ? (chatgptPlanAvailable ? 'unpublished' : 'disconnected') : availableModelCatalog.some(group => group.models.some(model => model.qualified_id === selectedVisionRef)) ? 'not_vision' : 'missing'}
			{#snippet newDdlAction()}
				<Tooltip placement="left" text={t().tooltipDdlNew}>
					<button class="ghost-btn has-icon" type="button" onclick={openNewDdlDialog}><InkuIcon name="btn-ddl-new" />{t().ddlNewButton}</button>
				</Tooltip>
			{/snippet}
			<div class="left-panel">
				<div class="input-tabs-target" bind:this={inputTabsTarget}></div>
				<div class="panel-scroll" class:description-scroll={work.inputMode === 'single'} class:empty-record={!hasWorkRecord}>
					{#if demoRunning}
						<div class="demo-running-banner">
							<button class="ghost-btn" onclick={() => settings.openSettings('demo')}>{t().demoOpenSettings}</button>
							<RunStatus
								label={demo.waitingSeconds !== null ? t().demoWaiting(demo.waitingSeconds) : work.stageLabel || t().modeDemo}
								elapsedMs={work.liveMs}
								tokensIn={work.activeRunTokensIn}
								tokensOut={work.activeRunTokensOut}
								attempt={work.activeRunAttempt}
								progress={demo.waitingSeconds === null ? work.activeRunProgress : null}
								onStop={work.stopDemo}
							/>
						</div>
					{/if}
					<InputPanel
						{drawActionTarget}
						tabsTarget={inputTabsTarget}
						visionCatalogReady={modelCatalogStatus === 'ready' && modelCatalogOwner === session.currentUser?.id}
						{visionUnavailableReason}
						nextDrawParentNodeId={work.nextDrawParentNodeId}
						chatgptPlanSelected={(work.drawOptions.models.stage1 ?? '').startsWith('chatgpt:')}
						{chatgptUsageUrl}
						modelReadiness={modelReadiness(modelCatalogOwner === session.currentUser?.id ? modelCatalogStatus : 'loading', availableModelCatalog, work.drawOptions.models.stage1 ?? '', session.isAdmin, chatgptPlanAvailable)}
						onOpenConnectionSettings={(provider) => { modelSettingsTarget = provider ?? null; settings.openSettings('models'); }}
						sketchMode={work.sketchMode}
						wild={work.drawOptions.wild === 'on'}
						onSelectWild={(value) => { if ((work.drawOptions.wild === 'on') !== value) work.invalidateWorkOptions(); work.drawOptions.wild = value ? 'on' : 'off'; }}
						onSelectSketchMode={(mode) => (work.sketchMode = mode)}
						drawRoute={work.drawRoute}
						onSelectDrawRoute={work.selectDrawRoute}
						compositionMode={work.compositionMode}
						onSelectCompositionMode={work.selectCompositionMode}
						bind:inputMode={work.inputMode}
						bind:imageProvenance={work.imageProvenance}
						uploadedImage={work.uploadedImage}
						imageFileName={work.imageFileName}
						imageUploading={work.imageUploading}
						imageRunning={work.imageRunning}
						imageCanvasAspectId={work.imageCanvasAspectId}
						visionModelName={statusModelName(selectedVisionRef)}
						visionModelAvailable={availableVisionModelCatalog.some((group) => group.models.some((model) => model.qualified_id === selectedVisionRef))}
						onSelectImage={work.selectImage}
						onImageProvenanceInput={work.noteImageProvenanceTyped}
						onSubmitImage={work.requestSubmitImage}
						onSelectImageCanvasAspect={(id) => { work.imageCanvasAspectId = id; canvasAspectMenuOpen = false; }}
						imageFolder={work.imageFolder}
						onRunImageFolder={work.runImageFolder}
						onOpenImageModelSelection={() => openModelSelection(true, true, true)}
						bind:input={work.input}
						bind:batchInput={batch.input}
						batchTextFile={batch.textFile}
						batchResumeFilename={batch.resumeFilename}
						onBatchFilePick={chooseBatchTextFile}
						onBatchFileRemove={removeBatchTextFile}
						lineNumbersText={batch.lineNumbersText}
						batchNonEmpty={batch.nonEmpty}
						{batchRunning}
						singleRunning={work.singleRunning}
						descriptionLocked={work.descriptionLocked}
						heldBy={shownHeldBy}
						hideRunStatus={work.reloading}
						singleDdlReady={work.ddl !== null}
						batchActiveLine={batch.activeLine}
						batchObservedLine={batch.observedLine}
						batchRunningLineText={batch.runningLineText}
						batchSketchText={batch.sketchText}
						{batchSketchGrainLabel}
						{batchActiveDdlHighlighted}
						batchTotal={batch.total}
						batchCurrent={batch.current}
						batchSummaryCurrent={batch.summaryCurrent}
						batchSummaryTotal={batch.summaryTotal}
						batchStartedAt={batch.startedAt}
						batchWorkStartedAt={batch.workStartedAt}
						batchAverageWorkMs={batch.averageWorkMs}
						batchRetryRound={batch.retryRound}
						batchActiveTokensIn={batch.activeTokensIn}
						batchActiveTokensOut={batch.activeTokensOut}
						batchTokensInTotal={batch.tokensInTotal}
						batchTokensOutTotal={batch.tokensOutTotal}
						liveMs={work.liveMs}
						batchFailureReport={batchFailureReportStore.report}
						batchPromptHistory={batch.promptHistory}
						canResumeBatch={batch.canResume}
						canRetryBatchFailures={batch.canRetryFailures}
						batchResumeInfo={batch.resumeInfo}
						batchResuming={batch.resuming}
						batchInterrupted={batch.interrupted}
						batchWaitingLine={batch.waitingForServer}
						batchServerLost={batch.serverLost}
						batchSuccess={batch.success}
						onResumeBatch={() => continueBatch(resumeInterruptedBatch)}
						onRetryBatchFailures={() => continueBatch(retryFailedBatch)}
						onReplaceBatchText={replaceBatchText}
						canSubmit={work.canSubmit}
						generationDisabled={modelCatalogStatus !== 'ready' || refinementSession.gridBusy || work.reloading || demoRunning || batch.resuming || work.imageFolder.running}
						error={work.error}
						stageLabel={work.stageLabel}
						canvasAspectId={work.drawOptions.canvas_aspect}
						{canvasAspectOptions}
						{canvasAspectMenuOpen}
						stage1ModelLabel={work.stage1ModelLabel}
						stage2ModelLabel={work.stage2ModelLabel}
						runTokensIn={work.activeRunTokensIn}
						runTokensOut={work.activeRunTokensOut}
						runAttempt={work.activeRunAttempt}
						runProgress={work.activeRunProgress}
						{nextStage1Model}
						{nextStage2Model}
						{nextCatalogName}
						onToggleCanvasAspectMenu={() => (canvasAspectMenuOpen = !canvasAspectMenuOpen)}
						onSelectCanvasAspect={selectCanvasAspect}
						onOpenModelSelection={() => openModelSelection(false, false, true)}
						onOpenCatalogModal={openCatalogModal}
						onClearInput={work.clearInput}
						onOpenExamples={() => (examplePickerOpen = true)}
						onRememberBatchPrompt={(prompt) => batch.rememberPrompt(prompt)}
						onSubmit={work.requestSubmit}
						onForkDescription={work.forkPipelineDescription}
						onStop={work.stopBatch}
					/>

					<!-- thinking -->
					{#if work.thinking}
						<section class="panel-section">
							<details class="thinking-details">
								<summary>{t().thinkingLabel}</summary>
								<pre>{work.thinking}</pre>
							</details>
						</section>
					{/if}

					<PipelineStatus
						{pluginEntries}
						patch={work.pipelinePatch}
						committedDdl={work.pipelineView?.document?.source ?? ''}
						diagnostics={work.pipelineDiagnostics}
						diagnosticsUnavailable={work.pipelineDiagnosticsUnavailable}
						busy={work.pipelineBusy}
						actionError={work.pipelineActionError}
						reason={work.endedRunView?.view?.reason ?? null}
						messageKey={work.endedRunView?.view?.message_key ?? null}
						providerFailure={work.endedRunView?.view?.display_provider_failure ?? null}
						interruptedSend={work.pipelineView?.next?.kind === 'cancel_interrupted_send'}
						onCancelInterrupted={work.cancelInterruptedSend}
						usageUrl={chatgptUsageUrl}
						completionIssues={holeCompletionIssues(work.endedRunView, t())}
						onApprove={work.approvePipelinePatch}
						onDecline={work.declinePipelinePatch}
					/>

				</div><!-- /panel-scroll -->
				<div class="description-action-target" bind:this={drawActionTarget}></div>
				{#if !hasWorkRecord && work.inputMode === 'single'}<div class="ddl-empty-head ddl-new-action"><span class="ddl-empty-label"><InkuIcon name="label-ddl" />{t().ddlLabel}</span>{@render newDdlAction()}</div>{/if}
				{#if hasWorkRecord}
				<div class="work-record-scroll">
					{#if work.ddl === null && work.inputMode === 'single'}<div class="ddl-empty-head ddl-new-action"><span class="ddl-empty-label"><InkuIcon name="label-ddl" />{t().ddlLabel}</span>{@render newDdlAction()}</div>{/if}
					{#if work.inputMode !== 'batch' && (work.result !== null || work.ddl !== null || work.sketchText !== null)}
						<h3 class="displayed-work-heading">{t().displayedWorkProcessWithComposition}</h3>
					{/if}

					<!-- DDL-run status belongs below the action buttons, not inside the input field. -->
					{#snippet ddlRunStatus()}
						<RunStatus
							label={work.stageLabel || t().stageDdlGenerating}
							stage2Model={work.stage2ModelLabel}
							elapsedMs={work.liveMs}
							tokensIn={work.activeRunTokensIn}
							tokensOut={work.activeRunTokensOut}
							attempt={work.activeRunAttempt}
							progress={work.activeRunProgress}
							onStop={work.stopDdlRender}
						/>
					{/snippet}

					<!-- Sketching (Stage 0.5). Above the instructions because it comes before
					     them: the author reads the prose the layer wrote, and may
					     rewrite it. What is left here is what Stage 1 reads. -->
					{#if work.inputMode === 'single' && (work.sketchText !== null || work.result !== null)}
						<section class="panel-section sketch-section">
							<div class="sketch-head">
								<Tooltip placement="right" text={t().tooltipSketchToggle}>
									<button class="sketch-toggle" type="button" aria-expanded={describePanelSettings.sketchOpen} onclick={describePanelSettings.toggleSketch}>
										<span class="sketch-arrow" class:open={describePanelSettings.sketchOpen}>▶</span>
										<!-- A read-and-draw work keeps its reading here, where it is read and edited the same way. -->
										<span class="sketch-title">{work.result?.description_ddl ? t().readDrawReadingLabel : t().sketchLabel}</span>
									</button>
								</Tooltip>
								{#if work.sketchText !== null}
									<span class="sketch-grain">{#if normalizeSketchGrain(work.result?.sketch_grain)}{t().sketchGrainLabel}: {sketchGrainLabel(normalizeSketchGrain(work.result?.sketch_grain) ?? 'fine', getLang() === 'ja')}{:else}{sketchModeLabel(work.sketchMode, getLang() === 'ja')}{/if}</span>
								{/if}
							</div>
							{#if describePanelSettings.sketchOpen}
								{#if work.result?.sketch_fallback_used}
									<p class="sketch-note">{t().sketchFallbackNote}</p>
								{:else if work.sketchText === null}
									<!-- No prose. Which of the silences this is comes from the
									     record, not from the absence: a work drawn with the
									     layer off and a work drawn before the layer was
									     recorded read the same here otherwise. -->
									<p class="sketch-note">{work.result?.description_ddl ? readingStateNote(work.result.description_ddl.reading_state, getLang() === 'ja') : sketchStateNote(work.sketchState, getLang() === 'ja')}</p>
								{:else}
									<p class="sketch-body">{work.sketchText}</p>
								{/if}
							{/if}
						</section>
					{/if}

					<!-- The composition and laws (2026-11-13): between the reading and the
					     instructions they were written toward. -->
					{#if work.inputMode === 'single' && work.result !== null}
						<CompositionSection
							work={work.displayedHistoryItem ?? work.result}
							description={work.displayedHistoryItem?.source_text ?? work.displayedHistoryItem?.input ?? null}
							isJapanese={getLang() === 'ja'}
							offersDescriptionActions={work.displayedHistoryItem?.display_label !== 'DDL'}
							descriptionLocked={!!work.displayedHistoryItem?.description_locked}
							heldBy={shownHeldBy}
							movedByHand={shownMovedByHand}
							onChangeForm={() => canvasPanelHandle?.runCurrentWorkAction('composition-form')}
								onChangeLayout={() => canvasPanelHandle?.runCurrentWorkAction('layout')}
							activeThing={thingLinks.active}
							onPointThing={(thing) => thingLinks.point(thing)}
							onRevealThing={revealThing}
							busy={grab.open}
						/>
					{/if}

					<!-- The complete DDL draft uses the same editor as the dialog. -->
					{#if work.ddl !== null && work.inputMode !== 'batch'}
						<section class="panel-section">
							<DdlViewer
								bind:this={ddlViewer}
								ddl={work.ddl}
								savedDdl={work.ddlGeneratedBaseline}
								onConfirmDiscard={confirmDiscardEdits}
								label={t().ddlLabel}
								newAction={work.inputMode === 'single' ? newDdlAction : undefined}
								lang={shownDdlLang}
								completionWork={currentCompletionWork}
                                {placements}
                                historyId={canvasHistoryId ?? undefined}
                                placementModel={work.tabModelRef('stage1')} modelLabel={work.stage1ModelLabel}
								repositionWild={recordedWild(statusHistoryItem?.draw_options ? statusHistoryItem : work.result)}
								onReposition={async(id,node)=>{await showNewLineageChild(id,node);outputTab='canvas';}}
								{apiFetch}
								workKey={placementWorkKey}
								onDdlChange={(ddl) => { if (canEditCurrentDdl && !rangeEditingLocked) work.ddl = ddl; }}
								onRangePreview={(preview) => { ddlRangePreview = preview; }}
								activeLines={work.ddl === thingWork?.ddl ? thingLinks.activeLines : []}
								onLineHover={thingLinks.units.length && work.ddl === thingWork?.ddl ? (line) => thingLinks.pointLine(line) : null}
								{pluginEntries}
								previewForWord={saijikiPreview}
								previewForPlugin={pluginPreview}
								onEdit={openCurrentDdlEditor}
								editDisabled={!canEditCurrentDdl || rangeEditingLocked}
								onPaint={() => { void work.replay({placementDraft:placements.draft}); }}
								paintDisabled={rangeEditingLocked}
								runStatus={work.reloading ? ddlRunStatus : null}
							/>
						</section>
					{/if}

					{#if work.imageBeforeReviewDdl !== null}
						<section class="panel-section">
							<details class="image-before-review">
								<summary>{t().imageBeforeReviewTitle}</summary>
								<p>{work.lineageDetached ? t().imageBeforeReviewHintNew : t().imageBeforeReviewHint}</p>
								<pre>{work.imageBeforeReviewDdl}</pre>
								<button class="ghost-btn" type="button"
									disabled={!canEditCurrentDdl || rangeEditingLocked || work.singleRunning || work.loading || work.pipelineBusy}
									onclick={() => { void work.replayImageBeforeReview(); }}>{work.lineageDetached ? t().imageBeforeReviewPaintNew : t().imageBeforeReviewPaint}</button>
							</details>
						</section>
					{/if}

					<!-- Which limits took effect. The image cannot explain why ink was
					     reduced; only this response can name the active settings. -->
					{#if work.limitNotesShown.length > 0 && work.inputMode === 'single'}
						<section class="panel-section limit-notes">
							<div class="limit-notes-title">{t().renderLimitNotesTitle}</div>
							{#each work.limitNotesShown as note}
								<p class="limit-note-line">{note}</p>
							{/each}
						</section>
					{/if}

					<!-- Statistics -->
					{#if work.result && work.elapsedTotalMs > 0}
						<section class="panel-section stats-section">
							<Tooltip placement="right" text={t().tooltipStatsToggle}>
								<button class="stats-toggle" aria-expanded={resultLogSettings.open} onclick={resultLogSettings.toggle}>
									<span class="stats-arrow" class:open={resultLogSettings.open}>▶</span>
									<span>{t().resultLogLabel}</span>
								</button>
							</Tooltip>
							{#if resultLogSettings.open}
								<div class="stats-detail">
									<div class="stats-grid">
										<!-- A number not known is not shown, and a row with none is left out. The
										     interpretation row is also left out when all it knows is 0: no
										     interpretation ran (2026-12-10). -->
										{#if (work.elapsedStage1Ms ?? 0) > 0 || (work.tokensInStage1 ?? 0) > 0 || (work.tokensOutStage1 ?? 0) > 0}
											<div class="stats-row">
												<span class="stats-key">{t().statsInterp}</span>
												<span class="stats-value">
													{#if work.elapsedStage1Ms != null}
														<span><span class="stats-metric-label">{t().statsElapsed}</span>{(work.elapsedStage1Ms / 1000).toFixed(1)}s</span>
													{/if}
													{#if work.tokensInStage1 != null || work.tokensOutStage1 != null}
														<span><span class="stats-metric-label">{t().statsTokens}</span>{tokenPair(work.tokensInStage1, work.tokensOutStage1)}</span>
													{/if}
												</span>
											</div>
										{/if}
										{#if work.interpretFallbackReason}
											<div class="stats-row">
												<span class="stats-key">{t().interpretFallbackBadge}</span>
												<span class="stats-value"><span>{t().interpretFallbackHint(work.interpretFallbackReason)}</span></span>
											</div>
										{/if}
										<!-- Three states, always shown: see CanvasPanel's drawer. -->
										<div class="stats-row">
											<span class="stats-key">{t().composeFallbackBadge}</span>
											<span class="stats-value"><span>{t().composeFallbackRecord(work.composeFallbackRecord)}{work.composeFallbackDrawnReason ? ` (${t().composeFallbackHint(work.composeFallbackDrawnReason)})` : ''}</span></span>
										</div>
										<!-- A time not known (a resent paint or a work from the history that kept none) is not shown. -->
										{#if work.elapsedStage2Ms != null || work.tokensInStage2 != null || work.tokensOutStage2 != null}
											<div class="stats-row">
												<span class="stats-key">{t().statsStruct}</span>
												<span class="stats-value">
													{#if work.elapsedStage2Ms != null}
														<span><span class="stats-metric-label">{t().statsElapsed}</span>{(work.elapsedStage2Ms / 1000).toFixed(1)}s</span>
													{/if}
													{#if work.tokensInStage2 != null || work.tokensOutStage2 != null}
														<span><span class="stats-metric-label">{t().statsTokens}</span>{tokenPair(work.tokensInStage2, work.tokensOutStage2)}</span>
													{/if}
												</span>
											</div>
										{/if}
										<div class="stats-row stats-total">
											<span class="stats-key">{t().statsTotal}</span>
											<span class="stats-value">
												<span><span class="stats-metric-label">{t().statsElapsed}</span>{(work.elapsedTotalMs / 1000).toFixed(1)}s</span>
												{#if work.tokensInStage1 != null || work.tokensOutStage1 != null || work.tokensInStage2 != null || work.tokensOutStage2 != null}
													<span><span class="stats-metric-label">{t().statsTokens}</span>{totalTokenPair(work.tokensInStage1, work.tokensOutStage1, work.tokensInStage2, work.tokensOutStage2)}</span>
												{/if}
											</span>
										</div>
									</div>
								</div>
							{/if}
						</section>
					{/if}

				</div><!-- /work-record-scroll -->
				{/if}
			</div><!-- /left-panel -->
			{/if}

			<button
				class="left-rail-toggle"
				onclick={() => (leftPanelCollapsed = !leftPanelCollapsed)}
				title={leftPanelCollapsed ? (getLang() === 'ja' ? '記述エリアを開く' : 'Open the description area') : (getLang() === 'ja' ? '記述エリアを畳む' : 'Collapse the description area')}
				aria-label={leftPanelCollapsed ? (getLang() === 'ja' ? '記述エリアを開く' : 'Open the description area') : (getLang() === 'ja' ? '記述エリアを畳む' : 'Collapse the description area')}
				aria-expanded={!leftPanelCollapsed}
			>{leftPanelCollapsed ? '›' : '‹'}</button>

			<CanvasPanel
				bind:this={canvasPanelHandle}
				onSaveNote={historyMutations.saveNote}
				{titleEdit}
				onSaveTitle={historyMutations.saveTitle}
				{singleUserMode}
				{savedWorkExportActions}
				{catalogName}
				{formatHistoryDate}
				{historyPreviewText}
				bind:outputTab
				exportCardOnly={!session.uiVisibility.work_tools}
				result={work.result}
				rangePreview={ddlRangePreview} {placements}
				{thingFrame}
				onPointCanvas={thingLinks.hasBoxes ? (point) => (point ? thingLinks.pointAt(point.x, point.y) : thingLinks.point(null)) : null}
				captionQuote={pointedThing?.quote ?? null}
				{grab}
				{grabBlockedReason}
				{grabLocked}
				onLeaveGrab={leaveGrab}
				{unsavedRefinementPreview}
				allowEmptyOutputTabs={work.showingDemo}
				{currentRenderedAt}
				navLatestDisabled={historyNavButtonsDisabled.latest}
				navNewerDisabled={historyNavButtonsDisabled.newer}
				navOlderDisabled={historyNavButtonsDisabled.older}
				navOldestDisabled={historyPageNavDisabled.oldest}
				interactionLocked={demoRunning}
				generationLocked={work.loading || work.reloading || refinementSession.gridBusy}
				{historyTotal}
				{navPos}
				canvasAspectWidth={displayCanvasAspect.ratioW}
				canvasAspectHeight={displayCanvasAspect.ratioH}
				viewport={canvasViewport}
				stage1PromptText={work.stage1UserPrompt || (work.showingDemo ? demo.generatedPrompt : work.inputMode === 'single' ? work.input : batch.input)}
				instructionText={work.currentInstructionText}
				ddl={work.ddl}
				{copies}
				{scoreJsonText}
				{scoreJsonLines}
				{scoreJsonSeparatorLine}
				{statusStage1Model}
				{statusStage2Model}
				{statusStage1ModelOnly}
				{statusStage2ModelOnly}
				refinementInitialModel={() => work.tabModelRef('stage1')}
				refinementModelLabel={statusModelName}
				onChooseRefinementModel={openRefinementModelSelection}
				visionModel={qualifiedModelRef(visionProvider, visionModel)}
				{okugakiModel}
				visionProviderGroups={availableVisionModelCatalog}
				{statusCatalogName}
				{statusCanvasName}
				{statusGeneration}
				stageLabel={work.stageLabel}
				{statusHistoryItem}
				{markHistoryItem}
				{statusHashLabel}
				onGotoNext={gotoNext}
				onGotoPrev={gotoPrev}
				onGotoLatest={gotoLatest}
				onGotoOldest={gotoOldest}
				onCopyPromptText={copyPromptText}
				onCopyStatusHash={copyStatusHash}
				onToggleStar={toggleHistoryStar}
				onToggleForRevision={toggleHistoryForRevision}
				onToggleForShare={async (item, event) => { await toggleHistoryForShare(item, event); }}
				onReplayCurrent={() => {
					if (replayableStatusHistoryItem) return replayHistoryItem(replayableStatusHistoryItem, outputTab);
				}}
				replayDisabled={!replayableStatusHistoryItem || rangeEditingLocked}
				currentHistoryId={canvasHistoryId}
				onDownloadCard={downloadCurrentCard}
				onCopyToClipboard={copyCurrentWorkToClipboard}
				bind:instructionCaptionVisible
				onInstructionCaptionVisibleChange={persistInstructionCaptionVisible}
				instructionCaptionWritingMode={captionSettings.writingMode}
				instructionCaptionPosition={captionSettings.position}
				onInstructionCaptionWritingModeChange={captionSettings.setWritingMode}
				{refinementSession}
				runTokensIn={work.activeRunTokensIn}
				runTokensOut={work.activeRunTokensOut}
				runAttempt={work.activeRunAttempt}
				runProgress={work.activeRunProgress}
				{modelInspection}
				onGenerateVariationCandidates={refinement.generateVariationCandidates}
				onGenerateColorCatalogCandidates={refinement.generateColorCatalogCandidates}
				onGenerateColorArrangementCandidates={refinement.generateColorArrangementCandidates}
				onGenerateGroundCandidates={refinement.generateGroundCandidates}
				onGenerateCompositionCandidates={refinement.generateCompositionCandidates}
				onGenerateToolCandidates={refinement.generateToolCandidates}
				onGenerateModelCandidates={generateModelCandidates}
				onLoadPlaceTarget={refinement.loadPlaceTarget}
				onGeneratePlaceCandidate={refinement.generatePlaceCandidate}
				onSaveSelectedVariationCandidates={refinement.saveSelectedVariationCandidates}
				lineageGraph={lineageState.graph}
				{libraryFocusRequest}
				{lineageBrowsingState}
				lineageLoading={lineageState.loading}
				lineageError={lineageState.error}
				isJapanese={getLang() === 'ja'}
				onOpenLineageNode={openLineageNode}
				onOpenLineageNodeInCanvas={openLineageNodeInCanvas}
				onToggleLineageStar={toggleLineageStar}
				onToggleLineageForRevision={toggleLineageForRevision}
				onDrawLineageDescription={drawLineageDescriptionEdit}
				onOpenLineageDdlEditor={openLineageDdlEditor}
				onResolveCurrentLineageNode={resolveCurrentLineageNode}
				onFocusLatestRefinementChild={focusLatestRefinementChild}
				onDrawLineageSketchGrain={drawLineageSketchGrain}
				onToggleSaijiki={() => (saijikiOpen = !saijikiOpen)}
				onCloseRefinement={refreshLineageAfterRefine}
				statusDdlOrigin={work.statusDdlOrigin}
				statusDescriptionLocked={work.descriptionLocked}
				statusHeldBy={shownHeldBy}
				statusTenkei={statusHistoryItem?.tenkei ?? null}
				{developerMode}
				refineWildValue={effectiveRefineWild}
				onSetRefineWild={setRefineWild}
				onSaveOkugakiModel={persistOkugakiModel}
				onSaveLineageNote={saveLineageNote}
				onAskTrashLineage={askTrash}
				onRequestConfirmation={requestConfirmation}
				onDetachLineage={detachLineage}
				onLoadLineageOverview={() => lineageState.loadOverview(currentLineageNodeId)}
				onLoadLineageBranch={lineageState.loadBranch}
				pngTemplates={exportTemplates}
				animationExportSettings={exportSettings.selectedAnimation}
				{apiFetch}
			/>
		</div><!-- /body -->

			{#if session.uiVisibility.history}
			<HistoryStrip
			{singleUserMode}
			{historyItems}
			{historyTotal}
			{historyCursor}
			{historyPage}
			{historyTotalPages}
			{historyNavSpan}
			onOpenManager={openHistoryManager}
			onNewerPage={gotoHistoryNewerPage}
			onOlderPage={gotoHistoryOlderPage}
			onLatestPage={gotoHistoryLatestPage}
			onOldestPage={gotoHistoryOldestPage}
			onJumpPage={jumpToHistoryPage}
			onLoadItem={openStripWork}
			onNewerWork={gotoNext}
			onOlderWork={gotoPrev}
			onToggleStar={toggleHistoryStar}
			interactionLocked={demoRunning}
			navLatestDisabled={historyPageNavDisabled.latest}
			navNewerPageDisabled={historyPageNavDisabled.newer}
			navOlderPageDisabled={historyPageNavDisabled.older}
			navOldestDisabled={historyPageNavDisabled.oldest}
			starredFilterClearedNotice={historyStarredFilterNotice}
			{historyStarredOnly}
			onSetStarredOnly={setHistoryStarredOnly}
			{historyForRevisionOnly}
			onSetForRevisionOnly={setHistoryForRevisionOnly}
			{historyForShareOnly}
			onSetForShareOnly={setHistoryForShareOnly}
			{historyModelFilter}
			onSetModelFilter={setHistoryModelFilter}
			{apiFetch}
			{historyIndexLabel}
			{historyModelStage1Short}
			{historyModelStage1Full}
			{historyModelStage2Full}
			{formatHistoryDate}
			{catalogName}
			isJapanese={getLang() === 'ja'}
			{developerMode}
			historyStripFields={session.historyStripFields}
			bind:search={history.search}
			searchBusy={history.fetchInFlight > 0}
			searchFailed={history.searchFailed}
			filtered={historyStripFiltered}
			onSearch={(value) => { void history.setSearch(value); }}
			onClearFilters={() => history.clearConditions()}
		/>
			{/if}
	</div><!-- /main-shell -->

</div><!-- /root -->

{#await import('$lib/components/SaijikiDrawer.svelte') then { default: SaijikiDrawer }}
	<SaijikiDrawer
		open={saijikiOpen}
		ddlLang={shownDdlLang}
		{pluginEntries}
		bind:activePreview={activeSaijikiPreview}
		onClose={() => (saijikiOpen = false)}
		previewForWord={saijikiPreview}
		previewForPlugin={pluginPreview}
		onInsertWord={insertDdlWordFromDrawer}
	/>
{/await}

{#if restoredDescription}
	<WorkEditDialog
		node={restoredDescription.node}
		mode="description"
		restored={restoredDescription}
		isJapanese={getLang() === 'ja'}
		stageLabel={work.stageLabel}
		refinementInitialModel={() => work.tabModelRef('stage1')}
		refinementModelLabel={statusModelName}
		onChooseRefinementModel={openRefinementModelSelection}
		tokensIn={work.activeRunTokensIn}
		tokensOut={work.activeRunTokensOut}
		attempt={work.activeRunAttempt}
		progress={work.activeRunProgress}
		onRequestConfirmation={requestConfirmation}
		onClose={() => (restoredDescription = null)}
		onDrawDescription={drawLineageDescriptionEdit}
		onDrawSketchGrain={drawLineageSketchGrain}
	/>
{/if}

{#if ddlDialogOpen}
	{#await import('$lib/components/DdlEditorDialog.svelte') then { default: DdlEditorDialog }}
		<DdlEditorDialog
			open={ddlDialogOpen}
			isJapanese={getLang() === 'ja'}
			mode={ddlDialogMode}
			restored={ddlDialogRestored}
			initialDdl={ddlDialogInitial}
			savedDdl={ddlDialogNode?.history?.ddl ?? null}
			discardDisabled={rangeEditingLocked}
			onConfirmDiscard={confirmDiscardEdits}
			onRequestConfirmation={requestConfirmation}
			completionWork={dialogCompletionWork} placements={dialogPlacements}
			{apiFetch}
			artworkUrl={ddlDialogNode?.history?.id ? `/api/history/${encodeURIComponent(ddlDialogNode.history.id)}/svg` : null}
			returnFocusTo={ddlDialogReturnFocus}
			drawing={ddlDialogDrawing}
			stage2ModelLabel={work.stage2ModelLabel}
			runTokensIn={work.activeRunTokensIn}
			runTokensOut={work.activeRunTokensOut}
			runAttempt={work.activeRunAttempt}
			runProgress={work.activeRunProgress}
			error={ddlDialogError}
			draftKey={ddlDialogDraftKey}
			bind:this={ddlDialogComponent}
			previewForWord={saijikiPreview}
			previewForPlugin={pluginPreview}
			{pluginEntries}
			onDraw={handleDdlDialogDraw}
			onClose={closeDdlDialog}
		/>
	{/await}
{/if}

<!-- ══ SETTINGS MODAL ══ -->
{#snippet demoContent()}
	<DemoPanel
		bind:settings={demo.settings}
		providerGroups={demoPromptModelCatalog}
		running={demoRunning}
		timedOut={demo.timedOut}
		liveMs={work.liveMs}
		runTokensIn={work.activeRunTokensIn}
		runTokensOut={work.activeRunTokensOut}
		runAttempt={work.activeRunAttempt}
		runProgress={work.activeRunProgress}
		waitingSeconds={demo.waitingSeconds}
		currentLiveMs={demo.currentLiveMs}
		currentElapsedMs={demo.currentElapsedMs}
		currentTokensIn={demo.currentTokensIn}
		currentTokensOut={demo.currentTokensOut}
		totalElapsedMs={demo.totalElapsedMs}
		totalTokensIn={demo.totalTokensIn}
		totalTokensOut={demo.totalTokensOut}
		demoRenderCount={demo.renderCount}
		generatedPrompt={demo.generatedPrompt}
		generatedDdlHighlighted={demoGeneratedDdlHighlighted}
		canSaveCurrent={demo.canSaveCurrent}
		savingCurrent={demo.savingCurrent}
		actionDisabled={modelCatalogStatus !== 'ready' || work.loading || work.reloading || refinementSession.gridBusy || batch.resuming}
		drawingStage1ModelLabel={work.stage1ModelLabel}
		drawingStage2ModelLabel={work.stage2ModelLabel}
		saveStatus={demo.saveStatus}
		error={demo.error}
		onSettingsChange={saveDemoSettings}
		onSaveCurrent={saveCurrentDemoToHistory}
		onStart={() => work.startRun('demo', () => { setDrawingModel(stage1Provider, stage1Model); void work.startDemo(); if (demo.running) settings.close(); })}
		onStop={work.stopDemo}
	>
		{#snippet inputSettings()}
			<div class="demo-drawing-conditions" inert={demoRunning}>
				<h3>{t().nextWorkConditions}</h3>
				<ModelCardPicker label={t().modelButton} selectedModel={qualifiedModelRef(stage1Provider, stage1Model)} providerGroups={availableModelCatalog}
					onSelect={setDrawingModel} />
				<label class="demo-catalog-field"><span>{t().colorCatalogButton}</span>
					<select value={work.tabCatalogSelection()} onchange={(event) => setSelectedCatalog(event.currentTarget.value)}>
						<option value={AUTO_CATALOG_ID}>{t().colorCatalogAuto}</option>
						{#each colorCatalogs as catalog (catalog.id)}<option value={catalog.id}>{catalog.name}</option>{/each}
					</select>
				</label>
				<div class="demo-compact-conditions">
					<SketchSelect value={work.sketchMode} isJapanese={getLang() === 'ja'} showValue onSelect={(mode) => (work.sketchMode = mode)} />
					<CanvasAspectPlugin selected={work.drawOptions.canvas_aspect} options={canvasAspectOptions} open={canvasAspectMenuOpen} showValue
						onToggle={() => (canvasAspectMenuOpen = !canvasAspectMenuOpen)} onSelect={selectCanvasAspect} />
				</div>
			</div>
		{/snippet}
	</DemoPanel>
{/snippet}
{#if examplePickerOpen}
	<ExamplePicker {examples}
		onChoose={(text) => work.startFromExample(text, () => (examplePickerOpen = false))}
		onEdit={() => { examplePickerOpen = false; settings.openSettings('examples'); }}
		onClose={() => (examplePickerOpen = false)} />
{/if}
{#if settings.opened}
	{#await import('$lib/components/SettingsModal.svelte') then { default: SettingsModal }}
		<SettingsModal
			topLayer={refinementModelSelection || ddlModelSelection}
			drawDefaults={pendingDrawDefaultsOwner === session.currentUser?.id && pendingDrawDefaults ? pendingDrawDefaults : work.drawDefaults}
			drawCatalogs={colorCatalogs}
			drawCanvases={canvasAspectOptions}
			onSaveDrawDefaults={saveDrawDefaults}
			onDrawDefaultsDraftChange={rememberDrawDefaultsDraft}
			chatgptAvailable={chatgptPlanAvailable && modelCatalogOwner === session.currentUser?.id}
			{demoContent}
			settings={settings}
			{singleUserMode}
			{stage1Provider}
			{stage1Model}
			{visionProvider}
			{visionModel}
			providerGroups={settings.mode === 'model' ? availableModelCatalog : settings.modelCatalog}
			drawingProviderGroups={availableModelCatalog}
			visionProviderGroups={availableVisionModelCatalog}
			allowVisionSelection={modelSelectionAllowVision}
			visionOnlySelection={modelSelectionVisionOnly}
			currentUser={session.currentUser}
			uiMode={session.uiMode}
			uiCustom={session.uiCustom}
			uiModeSaving={session.uiModeSaving}
			uiModeSaveError={session.uiModeSaveError}
			historyStripFields={session.historyStripFields}
			historyStripFieldsSaving={session.historyStripFieldsSaving}
			historyStripFieldsSaveError={session.historyStripFieldsSaveError}
			onToggleHistoryStripField={(field) => void session.updateHistoryStripFields(toggleHistoryStripField(session.historyStripFields, field))}
			onSetUiMode={(mode) => void session.updateUiMode(mode)}
			onSetUiCustomItem={(key, visible) => session.updateUiCustomItem(key, visible)}
			loginStatus={session.loginStatus}
			bind:loginUserName={session.loginUserName}
			bind:loginPassword={session.loginPassword}
			bind:pngAlphaWhite={exportSettings.pngAlphaWhite}
			bind:animationExportSettings={exportSettings.selectedAnimation}
			bind:cardExportSettings={exportSettings.card}
			{examples}
			{exportTemplates}
			{exportTemplateStatus}
			onChooseDownloadFolder={() => session.chooseDownloadFolder()}
			onClearDownloadFolder={() => session.clearDownloadFolder()}
			onSetStage1Provider={setStage1Provider}
			onSetStage1Model={setStage1Model}
			onSetStage2Provider={setStage2Provider}
			onSetStage2Model={setStage2Model}
			onSetVisionProvider={setVisionProvider}
			onSetVisionModel={setVisionModel}
			onLogin={() => session.login()}
			onLogout={() => void signOut()}
			onConfirmModelSelection={confirmModelSelection}
			onAddExportTemplate={addExportTemplate}
			onUpdateExportTemplate={updateExportTemplate}
			onRemoveExportTemplate={removeExportTemplate}
		/>
	{/await}
{/if}

{#if appInfoOpen}
	<div class="modal-backdrop app-info-backdrop" onclick={() => (appInfoOpen = false)} aria-hidden="true"></div>
	<div class="app-info-modal" role="dialog" aria-modal="true" aria-labelledby="app-info-title" inert={noticesOpen}>
		<div class="app-info-head">
			<div class="app-info-brand">
				<img class="app-info-icon" src="/favicon-192.png" alt="" aria-hidden="true" />
				<div id="app-info-title" class="app-info-title">{t().appInfoTitle}</div>
			</div>
			<button class="close-btn" onclick={() => (appInfoOpen = false)} aria-label={t().appInfoClose}><InkuIcon name="btn-close" /></button>
		</div>
		<div class="app-info-body">
			<dl class="app-info-meta">
				<div class="app-info-row">
					<dt>{t().appInfoVersionLabel}</dt>
					<dd>{APP_VERSION}</dd>
					<dt>{t().appInfoBuildLabel}</dt>
					<dd>{__BUILD_NUMBER__}</dd>
					<dt>{t().appInfoBuildDateLabel}</dt>
					<dd>{buildDateLabel ?? t().historyVersionNotRecorded}</dd>
				</div>
				<!-- Runtime version labels, in the requested display order. -->
				<div class="app-info-row">
					<!-- First on its line: a centred bubble would pass the panel's left edge. -->
					<dt><Tooltip placement="bottom-right" text={t().appInfoHintDdlSpec}><span>{t().provenanceLabelDdlSpec}</span></Tooltip></dt>
					<dd>{currentDdlVersion ?? t().historyVersionNotRecorded}</dd>
					<dt><Tooltip placement="bottom" text={t().appInfoHintDdlEngine}><span>{t().provenanceLabelTransformLayer}</span></Tooltip></dt>
					<dd>{currentDdlEngineVersion ?? t().historyVersionNotRecorded}</dd>
					<dt><Tooltip placement="bottom" text={t().appInfoHintScoreVersion}><span>{t().provenanceLabelScoreVersion}</span></Tooltip></dt>
					<dd>{currentScoreVersion ?? t().historyVersionNotRecorded}</dd>
					<dt><Tooltip placement="bottom" text={t().appInfoHintRenderEngine}><span>{t().provenanceLabelRenderEngine}</span></Tooltip></dt>
					<dd>{currentRenderEngineVersion ?? t().historyVersionNotRecorded}</dd>
					<dt><Tooltip placement="bottom" text={t().appInfoHintOnpuEngine}><span>{t().provenanceLabelOnpuEngine}</span></Tooltip></dt>
					<dd>{currentOnpuEngineVersion ?? t().historyVersionNotRecorded}</dd>
					<dt><Tooltip placement="bottom" text={t().appInfoHintBindingProtocol}><span>{t().provenanceLabelBindingProtocol}</span></Tooltip></dt>
					<dd>{bindingProtocolVersion ?? '—'}</dd>
				</div>
				<div>
					<dt>{t().appInfoHelpLabel}</dt>
					<dd><a href={helpUrl(getLang())} target="_blank" rel="noopener">{t().appInfoHelpLink}</a></dd>
				</div>
				<div>
					<dt>{t().appInfoRepositoryLabel}</dt>
					<dd><a href={REPOSITORY_URL} target="_blank" rel="noreferrer">{REPOSITORY_URL}</a></dd>
				</div>
			</dl>
			<section class="app-info-licenses">
				<h2>{t().appInfoLicenseTitle}</h2>
				<p>inku · MIT License</p>
				<button type="button" bind:this={noticesButton} onclick={openNotices}>{t().appInfoShowNotices}</button>
			</section>
			<section>
				<h2>{t().appInfoConceptTitle}</h2>
				<p>{t().appInfoConceptBody}</p>
			</section>
			<section>
				<h2>{t().appInfoVocabTitle}</h2>
				<p>{t().appInfoVocabIntro}</p>
				<table class="app-info-vocab">
					<thead>
						<tr>
							<th scope="col">{t().appInfoVocabColTerm}</th>
							<th scope="col">{t().appInfoVocabColMeaning}</th>
						</tr>
					</thead>
					<tbody>
						{#each t().appInfoVocabRows as row (row.term)}
							<tr>
								<th scope="row">{row.term}</th>
								<td>{row.meaning}</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</section>
			<section>
				<h2>{t().appInfoCreatorTitle}</h2>
				<div class="app-info-creator">{t().appInfoCreatorName}</div>
				<p>{t().appInfoCreatorBody}</p>
			</section>
		</div>
	</div>
{/if}

{#if appInfoOpen && noticesOpen}
	<ThirdPartyNoticesDialog state={noticeState} onClose={closeNotices}
		onSelect={(id) => { void noticeReader?.select(id); }}
		onReload={() => { void noticeReader?.load(); }}
		onRetryText={() => { if (noticeState.selectedId) void noticeReader?.select(noticeState.selectedId); }} />
{/if}

{#if session.profileOpen && session.currentUser}
		{#await import('$lib/components/ProfileModal.svelte') then { default: ProfileModal }}
			<ProfileModal
				username={session.currentUser.username}
				email={session.currentUser.email}
				generationCount={session.currentUser.image_generation_count}
				status={session.profileStatus}
			saving={session.profileSaving}
			bind:profileEmail={session.profileEmail}
			bind:profileCurrentPassword={session.profileCurrentPassword}
			bind:profileNewPassword={session.profileNewPassword}
			onClose={() => session.closeProfile()}
			onSave={() => session.saveProfile()}
		/>
		{/await}
{/if}

<!-- ══ CATALOG MODAL ══ -->
{#if catalogOpen}
	{#await import('$lib/components/ColorCatalogModal.svelte') then { default: ColorCatalogModal }}
		<ColorCatalogModal
			imageInput={work.inputMode === 'image'}
			catalogs={colorCatalogs}
			selectedCatalog={work.tabCatalogSelection()}
			onSelectCatalog={setSelectedCatalog}
			onCancel={cancelCatalogSelection}
			onConfirm={confirmCatalogSelection}
		/>
	{/await}
{/if}

<!-- ══ HISTORY MANAGER MODAL ══ -->
{#if libraryMounted && session.currentUser}
	{#key session.currentUser.id}
	{#await import('$lib/components/HistoryManager.svelte') then { default: HistoryManager }}
		<HistoryManager
			active={historyManager.open}
			workPackImportDisabled={work.loading || work.reloading || work.singleRunning || work.pipelineBusy || refinementSession.gridBusy || demoRunning || batchRunning || batch.resuming}
			{describeApiError}
			onWorkPackImported={historyManager.showImported}
			historyDisplayMode={historyManager.displayMode}
			onDisplayModeChange={historyManager.setDisplayMode}
			descriptionOrder={historyManager.descriptionOrder}
			onDescriptionOrderChange={historyManager.setDescriptionOrder}
			{singleUserMode}
			historyManagerLoadFailed={historyManager.loadFailed}
			onRetryLoad={historyManager.retry}
			selectionResetReason={historyManager.selectionResetReason}
			pngTemplates={exportTemplates}
			onDownloadSavedWorkSVG={savedWorkExportActions.onDownloadSVG}
			onDownloadSavedWorkPNG={savedWorkExportActions.onDownloadPNG}
			onDownloadSavedWorkCard={savedWorkExportActions.onDownloadCard}
			onDownloadSavedWorkDdl={savedWorkExportActions.onDownloadDdl}
			onDownloadSavedWorkAnimation={savedWorkExportActions.onDownloadAnimation}
			onDownloadSavedWorkContactSheet={savedWorkExportActions.onDownloadContactSheet}
			onValidateSavedWorkExport={savedWorkExportActions.onValidateSnapshot}
			bind:historyManagerTab={historyManager.tab}
			bind:historySearch={historyManager.search}
			historyManagerView={historyManager.view}
			historyManagerPage={historyManager.page}
			historyManagerLoading={historyManager.loading}
			historyManagerTotalPages={historyManager.totalPages}
			historyManagerStartOffset={historyManager.startOffset}
			historyManagerPageSize={historyManager.pageSize}
			historyManagerOffset={historyManager.offset}
			historyManagerShownTo={historyManager.shownTo}
			managedHistoryItems={historyManager.items}
			managedHistoryTotal={historyManager.total}
			{trashTotal}
			selectedHistoryIds={historyManager.selectedIds}
			animationExportSettings={exportSettings.selectedAnimation}
			historyManagerStarredOnly={historyManager.starredOnly}
			historyManagerForRevisionOnly={historyManager.forRevisionOnly}
			historyManagerForShareOnly={historyManager.forShareOnly}
			historyManagerModelFilter={historyManager.modelFilter}
			historyManagerInstructionLang={historyManager.instructionLang}
			onClose={() => (historyManager.open = false)}
			onSetView={historyManager.setView}
			removedIds={libraryRemovedIds}
			onSetPage={historyManager.setPage}
			onSetLatestPage={historyManager.setLatestPage}
			historyManagerAnchored={historyManager.startOffset > 0}
			focusRequest={historyManager.focusRequest}
			onSetFirstPage={() => historyManager.setPage(historyManager.totalPages - 1)}
			onSetPageSize={historyManager.setPageSize}
			onSetStarredOnly={historyManager.setStarredOnly}
			onSetForRevisionOnly={historyManager.setForRevisionOnly}
			onSetForShareOnly={historyManager.setForShareOnly}
			onSetModelFilter={historyManager.setModelFilter}
			onSetInstructionLang={historyManager.setInstructionLang}
			onClearFilters={historyManager.clearFilters}
			onToggleForRevision={toggleHistoryForRevision}
			onSelectAll={selectAllManagedHistory}
			onClearSelection={historyManager.clearSelection}
			onAskTrash={askTrash}
			onRestore={restoreFromTrash}
			onAskPermanentDelete={askPermanentDelete}
			onToggleSelection={toggleHistorySelection}
			onOpenArtwork={(item) => void openLibraryWork(item, 'canvas')}
			onOpenLineage={(item) => void openLibraryWork(item, 'lineage')}
			onRefine={(item) => void openLibraryWork(item, 'refine')}
			onToggleStar={toggleHistoryStar}
			onSaveNote={historyMutations.saveNote}
			historyModelFull={statusModelName}
			{formatHistoryDate}
			{catalogName}
			{historyPreviewText}
			shortModel={modelDisplayName}
			{apiFetch}
			currentHistoryId={canvasHistoryId}
			currentLineageRootId={statusHistoryItem?.lineage_root_node_id ?? null}
			isJapanese={getLang() === 'ja'}
			onShareItem={singleUserMode ? null : (item) => (shareTarget = item)}
			{aclShareStatus}
			{groupShareStatus}
		/>
	{/await}
	{/key}
{/if}

{#if !singleUserMode && shareTarget?.id}
	{#await import('$lib/components/ShareModal.svelte') then { default: ShareModal }}
		<ShareModal
			itemId={shareTarget.id}
			itemLabel={shareTarget.source_text ?? shareTarget.input ?? shareTarget.id}
			users={settings.userAdministration.users.map((u) => ({ id: u.id, name: u.username }))}
			groups={settings.userAdministration.groups.map((g) => ({ id: g.id, name: g.name }))}
			isJapanese={getLang() === 'ja'}
			groupShared={shareTarget.for_share === true}
			shareGroupId={shareTarget.share_group_id}
			onToggleGroupShare={async () => {
				if (!shareTarget) return null;
				const target = shareTarget;
				const updated = await toggleHistoryForShare(target);
				if (!updated) return null;
				// The route answers with the marks only; the work keeps its other fields.
				if (shareTarget?.id === target.id) shareTarget = { ...shareTarget, ...updated };
				if (updated.id) groupShareStatus = { ...groupShareStatus, [updated.id]: updated.for_share === true };
				return updated.for_share === true;
			}}
			onClose={() => (shareTarget = null)}
			onChanged={(hasShares) => {
				if (shareTarget?.id) aclShareStatus = { ...aclShareStatus, [shareTarget.id]: hasShares };
			}}
		/>
	{/await}
{/if}

{#if work.replayComparison}
	{#await import('$lib/components/ReplayComparisonModal.svelte') then { default: ReplayComparisonModal }}
		<ReplayComparisonModal
			originalSvg={work.replayComparison.originalSvg}
			replayedSvg={work.replayComparison.replayedSvg}
			recordedVersion={work.replayComparison.recordedVersion}
			currentVersion={work.replayComparison.currentVersion}
			versionMessage={work.replayComparison.versionMessage}
			provisionalSeed={work.replayComparison.provisionalSeed}
			canSave={Boolean(session.authToken && work.replayComparison.originalItem.id && work.replayComparison.originalItem.lineage_node_id && work.replayComparison.renderHash && work.replayComparison.svgSha256)}
			saving={work.replayComparison.saving}
			saved={Boolean(work.replayComparison.savedItem)}
			saveError={work.replayComparison.saveError}
			onSaveChild={saveReplayAsChild}
			onClose={closeReplayComparison}
		/>
	{/await}
{/if}

{#if confirmAction}
	<ConfirmDialog
		action={confirmAction}
		onCancel={cancelConfirmation}
		onRun={runConfirmation}
		onSecondary={runSecondaryConfirmation}
	/>
{/if}
{/if}

<style>
	.demo-running-banner { display: grid; gap: 8px; padding: 10px 0; border-bottom: 1px solid var(--border); }
	.demo-running-banner > button { justify-self: start; }
	.demo-drawing-conditions { display: grid; gap: 12px; min-width: 0; }
	.demo-drawing-conditions h3 { margin: 0; font-size: var(--ui-font-size-14); font-weight: 600; }
	.demo-catalog-field { display: grid; gap: 6px; font-size: var(--ui-font-size-12); color: var(--fg2); }
	.demo-catalog-field select { width: 100%; min-width: 0; min-height: 38px; padding: 8px; border: 1px solid var(--border); border-radius: 6px; background: var(--bg); color: var(--fg); font: inherit; font-size: var(--ui-font-size-14); }
	.demo-compact-conditions { position: relative; display: flex; flex-wrap: wrap; gap: 8px; }
	.demo-compact-conditions :global(.sketch-plugin), .demo-compact-conditions :global(.canvas-aspect-plugin) { position: static; }
	.demo-compact-conditions :global(.sketch-menu), .demo-compact-conditions :global(.aspect-menu) { width: min(310px, 100%); }
	/* ── Application color contract ────────────────────────────
	   Theme-dependent tokens have the same names in both explicit theme
	   blocks. Shared cross-component surfaces consume semantic tokens here;
	   component-specific theme branches remain local when no shared semantic
	   exists. */
	:global(:root) {
		/* Destructive fills stay saturated in both themes; --danger is text. */
		--danger-bg: #c0392b;
		--danger-fg: #ffffff;
		--r: 4px;
		--r-lg: 8px;
		/* Small control dimensions are theme-independent. */
		--btn-sm-font-size: var(--ui-font-size-12);
		--btn-sm-padding: 4px 10px;
		--btn-sm-radius: var(--r);
		/* Amber DDL controls intentionally keep one palette in both themes. */
		--ddl-btn-bg: #fff7e8;
		--ddl-btn-border: #d8b36a;
		--ddl-btn-fg: #6c4a10;
		--ddl-btn-bg-hover: #ffefd0;
		--ddl-btn-border-hover: #bd8f34;
		--ddl-btn-fg-hover: #4f360b;
		--ddl-btn-shadow: 0 1px 3px rgba(108, 74, 16, 0.12);
		/* Thumbnail plates sit on artwork paper, not application chrome. */
		--thumb-plate-bg: rgba(255, 255, 255, 0.86);
		--thumb-plate-fg: rgba(40, 36, 30, 0.42);
		--thumb-plate-border: rgba(0, 0, 0, 0.12);
		--thumb-plate-fg-read: rgba(40, 36, 30, 0.72);
		/* Preview paper stays light in either app theme, so its ink does too. */
		--paper-surface-bg: #fffdf8;
		--paper-surface-fg: #1a1917;
		--paper-surface-muted: #5a5751;
		--paper-surface-subtle: #6d6860;
	}

	:global(:root),
	:global(html[data-theme='light']) {
		color-scheme: light;
		--bg: #f5f3ef;
		--bg2: #eceae4;
		--bg3: #e2dfd8;
		--fg: #1a1917;
		--fg2: #5a5751;
		--fg3: #9a9690;
		--panel: #ffffff;
		--panel2: #faf9f6;
		--canvas-paper: #fffdf8;
		--tooltip-bg: #ffffff;
		--tooltip-fg: #1a1917;
		--tooltip-muted: #5a5751;
		--tooltip-border: #c4c0b8;
		--tooltip-shadow: 0 8px 24px rgba(26, 25, 23, 0.18);
		--floating-control-bg: rgba(255, 255, 255, 0.9);
		--floating-control-hover: #ffffff;
		--floating-control-disabled-bg: rgba(255, 255, 255, 0.72);
		--floating-control-fg: #1a1917;
		--floating-control-muted: #6d6860;
		--action-bg: #1a1917;
		--action-hover: #33302b;
		--action-fg: #ffffff;
		--action-disabled-bg: #807a70;
		--action-disabled-fg: #f7f3eb;
		--accent: #2a4a72;
		/* --accent flips from dark navy to light blue, so its label flips too. */
		--accent-fg: #ffffff;
		--accent-light: #e8eef5;
		--border: #d4d0c8;
		--border2: #c4c0b8;
		--danger: #a2342a;
		/* An unavailable namespaced word is amber, not error red. */
		--ddl-token-unknown-fg: #8a5a12;
		--ddl-token-unknown-bg: rgba(191, 136, 32, 0.12);
		--ddl-token-unknown-border: rgba(191, 136, 32, 0.42);
		/* Lineage path and starred-button colors. */
		--star-path: #d97a1f;
		--star-fg: #d59b21;
		--star-bg: #fff6ce;
		--star-border: rgba(213, 155, 33, 0.45);
	}

	/* The exhibition stands in a dark room in either theme, so its window takes
	   the same values (Museum.svelte carries the class). */
	:global(.exhibit-dark),
	:global(html[data-theme='dark']) {
		color-scheme: dark;
		--bg: #171716;
		--bg2: #20201f;
		--bg3: #2b2926;
		--fg: #eee9df;
		--fg2: #c8c0b3;
		--fg3: #90877a;
		--panel: #242321;
		--panel2: #1d1c1b;
		--canvas-paper: #f5f1e9;
		--tooltip-bg: #0c0c0b;
		--tooltip-fg: #ffffff;
		--tooltip-muted: #cbd5e1;
		--tooltip-border: #64748b;
		--tooltip-shadow: 0 8px 24px rgba(0, 0, 0, 0.32);
		--floating-control-bg: rgba(45, 43, 39, 0.96);
		--floating-control-hover: #38342f;
		--floating-control-disabled-bg: rgba(58, 54, 49, 0.92);
		--floating-control-fg: #eee9df;
		--floating-control-muted: #b8afa1;
		--action-bg: #6f92bd;
		--action-hover: #83a5ce;
		--action-fg: #11151a;
		--action-disabled-bg: #4c5258;
		--action-disabled-fg: #d2d7dc;
		--accent: #9ab7dc;
		--accent-fg: #11151a;
		--accent-light: #253246;
		--border: #38342f;
		--border2: #514b43;
		--danger: #ff9a86;
		--ddl-token-unknown-fg: #f0c368;
		--ddl-token-unknown-bg: rgba(191, 136, 32, 0.26);
		--ddl-token-unknown-border: rgba(240, 195, 104, 0.48);
		--star-path: #f0a44f;
		--star-fg: #ffd166;
		--star-bg: rgba(213, 155, 33, 0.18);
		--star-border: rgba(255, 209, 102, 0.55);
	}

	/* Shared controls are global because Svelte scopes component styles. */
	:global(.ghost-btn) {
		padding: var(--btn-sm-padding);
		border: 1px solid var(--border2);
		border-radius: var(--btn-sm-radius);
		background: var(--panel);
		color: var(--fg2);
		font-family: inherit;
		font-size: var(--btn-sm-font-size);
		cursor: pointer;
	}
	/* A ghost button that carries an icon beside its word (the author, 2026-12-06). */
	:global(.ghost-btn.has-icon) { display: inline-flex; align-items: center; justify-content: center; gap: 5px; }
	:global(.ghost-btn:hover:not(:disabled)) { background: var(--bg2); }
	:global(.ghost-btn:disabled) { opacity: 0.55; cursor: not-allowed; }
	/* The × at the corner of a dialog or a drawer, the same everywhere. The ones that float
	   over a picture (the lineage map, the presentation) are round and have their own. */
	:global(.close-btn) {
		flex: 0 0 auto;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 30px;
		height: 30px;
		padding: 0;
		border: 0;
		border-radius: var(--r);
		background: transparent;
		color: var(--fg2);
		cursor: pointer;
	}
	:global(.close-btn:hover:not(:disabled)) { background: var(--bg2); color: var(--fg); }
	:global(.close-btn:disabled) { opacity: 0.55; cursor: not-allowed; }
	:global(.ghost-btn.ghost-active) {
		background: var(--action-bg);
		color: var(--action-fg);
		border-color: var(--action-bg);
	}
	:global(.saijiki-chip.plugin-chip) {
		color: var(--accent);
		border-color: var(--accent);
		background: var(--accent-light);
	}

	/* UI modes change visibility only. The underlying features and saved work stay intact. */
	.ui-hide-input-modes :global(.panel-tabs),
	.ui-hide-drawing-settings :global(.section-head),
	.ui-hide-drawing-settings :global(.current-selection),
	.ui-hide-drawing-settings :global(.conditions-heading),
	.ui-hide-drawing-settings :global(.conditions-head),
	.ui-hide-drawing-settings :global(.condition-rows),
	.ui-hide-ddl-tools .ddl-new-action,
	.ui-hide-ddl-tools :global(.ddl-viewer),
	.ui-hide-detail-status .thinking-details,
	.ui-hide-detail-status .stats-section,
	.ui-hide-detail-status :global(.render-meta-strip),
	.ui-hide-detail-status :global(.canvas-hash-btn),
	.ui-hide-detail-status :global(.canvas-provenance-btn),
	.ui-hide-work-tools :global(.right-tabs),
	/* The work's action menu left the tabs' row for the canvas's top right. */
	.ui-hide-work-tools :global(.canvas-work-actions),
	.ui-hide-work-tools :global(.comp-actions),
	/* The canvas corner rows are named button by button rather than as whole
	   rows. Two of the controls now standing there answer to detail_status and
	   not to work_tools, and a rule on the row would take them with it in any
	   custom mode that keeps one group and drops the other. */
	.ui-hide-work-tools :global(.canvas-caption-btn),
	.ui-hide-work-tools :global(.canvas-caption-writing-mode),
	.ui-hide-work-tools :global(.canvas-presentation-btn),
	.ui-hide-work-tools :global(.zoom-controls),
	.ui-hide-work-tools :global(.canvas-star-btn),
	.ui-hide-work-tools :global(.canvas-revision-btn),
	.ui-hide-work-tools :global(.canvas-share-btn),
	.ui-hide-work-tools :global(.canvas-grab-btn),
	.ui-hide-work-tools :global(.canvas-replay-btn),
	.ui-hide-work-tools :global(.canvas-saijiki-btn),
	/* Listen (Onpu) is a work tool: a simple UI does not show it. */
	.ui-hide-work-tools :global(.canvas-listen-btn),
	.ui-hide-work-tools :global(.canvas-listen-seam-btn),
	.ui-hide-work-tools :global(.canvas-listen-position),
	/* .canvas-export is deliberately absent. Hiding it took the share card with
	   SVG and PNG when the three merged into one door, and the card is not a
	   work tool -- it is how a work leaves for someone else. The button stays
	   and calls the card directly instead; CanvasPanel decides that from
	   exportCardOnly, so the rule here and the behaviour there must agree. */
	.ui-hide-history :global(.nav-left),
	.ui-hide-history :global(.nav-right) {
		display: none;
	}
	:global(html[data-tooltips='off'] .tooltip-bubble) {
		display: none;
	}

	/* DDL token palette (v1.98): one definition for every surface that renders
	   highlighted DDL — interpretation view, batch observer, demo observer,
	   DDL editor dialog. Previously each component carried its own copy and
	   only some had dark-theme values. */
	:global(.ddl-token) { border-radius: 2px; font-weight: inherit; }
	:global(.ddl-token-shape) { color: #2c5fb8; background: rgba(44, 95, 184, 0.08); }
	:global(.ddl-token-touch) { color: #7a5b2f; background: rgba(122, 91, 47, 0.10); }
	:global(.ddl-token-line) { color: #53606b; background: rgba(83, 96, 107, 0.10); }
	:global(.ddl-token-color) { color: #b12a6b; background: rgba(177, 42, 107, 0.09); }
	:global(.ddl-token-motion) { color: #197a74; background: rgba(25, 122, 116, 0.10); }
	:global(.ddl-token-place) { color: #6b4cb3; background: rgba(107, 76, 179, 0.09); }
	:global(.ddl-token-action) { color: #9a4a1d; background: rgba(154, 74, 29, 0.10); }
	:global(.ddl-token-angle) { color: #3d6f2c; background: rgba(61, 111, 44, 0.10); }
	:global(.ddl-token-ratio) { color: #9a3d3d; background: rgba(154, 61, 61, 0.09); }
	:global(.ddl-token-plugin) { color: #9f4b3b; background: rgba(185, 88, 69, 0.10); }
	/* A namespaced name this server does not hold. It takes its colour from the
	   :root pair so the editor's strip below the text can say the same thing in
	   the same amber, in both themes. */
	:global(.ddl-token-unknown) {
		color: var(--ddl-token-unknown-fg);
		background: var(--ddl-token-unknown-bg);
		text-decoration: underline wavy var(--ddl-token-unknown-border);
		text-underline-offset: 3px;
	}
	:global(.ddl-token-word) { color: #2c3e91; background: rgba(44, 62, 145, 0.08); }
	:global(.ddl-token-emotion) { color: #9b7a66; font-style: inherit; }
	/* A title line (DDL 27) names the chunk below it and draws nothing: a
	   heading, with no word inside coloured. */
	:global(.ddl-title) { color: #3d4650; font-weight: 600; }
	:global(html[data-theme='dark'] .ddl-title) { color: #d6dde4; }
	:global(html[data-theme='dark'] .ddl-token-shape) { color: #9cc4ff; background: rgba(92, 143, 220, 0.26); }
	:global(html[data-theme='dark'] .ddl-token-touch) { color: #e2bf82; background: rgba(188, 139, 62, 0.24); }
	:global(html[data-theme='dark'] .ddl-token-line) { color: #c4ccd5; background: rgba(147, 160, 176, 0.22); }
	:global(html[data-theme='dark'] .ddl-token-color) { color: #ff91c7; background: rgba(215, 80, 149, 0.24); }
	:global(html[data-theme='dark'] .ddl-token-motion) { color: #7ce1d4; background: rgba(50, 157, 147, 0.24); }
	:global(html[data-theme='dark'] .ddl-token-place) { color: #c2a9ff; background: rgba(133, 99, 214, 0.26); }
	:global(html[data-theme='dark'] .ddl-token-action) { color: #f0aa73; background: rgba(197, 105, 45, 0.24); }
	:global(html[data-theme='dark'] .ddl-token-angle) { color: #a7d88e; background: rgba(89, 142, 65, 0.25); }
	:global(html[data-theme='dark'] .ddl-token-ratio) { color: #f0a0a0; background: rgba(196, 78, 78, 0.24); }
	:global(html[data-theme='dark'] .ddl-token-plugin) { color: #f0a58f; background: rgba(185, 88, 69, 0.26); }
	:global(html[data-theme='dark'] .ddl-token-word) { color: #b8c7ff; background: rgba(92, 111, 205, 0.26); }
	:global(html[data-theme='dark'] .ddl-token-emotion) { color: #d8b8a6; }

	:global(*, *::before, *::after) { box-sizing: border-box; margin: 0; padding: 0; }
	:global(button:focus-visible), :global(summary:focus-visible), :global(a:focus-visible), :global([tabindex="0"]:focus-visible) {
		outline: 2px solid var(--accent);
		outline-offset: 3px;
	}
	/* Menu items touch each other: inside, so that the ring does not cover the next words. */
	:global([role^="menuitem"]:focus-visible) { outline-offset: -2px; }

	:global(html), :global(body) {
		height: 100%;
		font-family: -apple-system, 'Hiragino Kaku Gothic ProN', 'Yu Gothic', 'Meiryo', sans-serif;
		font-size: var(--ui-font-size-13);
		background: var(--bg);
		color: var(--fg);
	}

	:global(::-webkit-scrollbar) { width: 6px; height: 6px; }
	:global(::-webkit-scrollbar-track) { background: transparent; }
	:global(::-webkit-scrollbar-thumb) { background: var(--border2); border-radius: 3px; }

	/* ── Root layout ────────────────────────────────────────── */
	.root {
		display: flex;
		flex-direction: row;
		height: 100vh;
		overflow: hidden;
		background: var(--bg);
		color: var(--fg);
	}

	/* ── Body ───────────────────────────────────────────────── */
	.main-shell {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		overflow: hidden;
	}
	.main-shell.library-away { visibility: hidden; }

	.body {
		display: flex;
		flex: 1;
		overflow: hidden;
		position: relative;
	}

	/* ── Left panel ─────────────────────────────────────────── */
	.left-panel {
		width: calc(440px * var(--ui-text-scale, 1));
		flex-shrink: 0;
		display: flex;
		flex-direction: column;
		overflow: hidden;
		background: var(--bg);
		color: var(--fg);
	}

	.left-rail-toggle {
		flex: 0 0 auto;
		align-self: stretch;
		width: 18px;
		padding: 0;
		border: none;
		border-right: 1px solid var(--border);
		background: var(--bg2);
		color: var(--fg3);
		font-family: inherit;
		font-size: var(--ui-font-size-13);
		line-height: 1;
		cursor: pointer;
		display: flex;
		align-items: center;
		justify-content: center;
	}
	.left-rail-toggle:hover { background: var(--panel); color: var(--fg); }

	@media (max-width: 1180px) {
		.left-panel { width: min(calc(400px * var(--ui-text-scale, 1)), 42vw); }
	}

	.panel-scroll {
		flex: 0 1 auto;
		min-height: 0;
		overflow-y: auto;
		overflow-x: hidden;
		padding: 14px 16px;
		display: flex;
		flex-direction: column;
		gap: 14px;
	}
	.panel-scroll.empty-record { flex: 1 1 auto; }
	.description-scroll { overflow-x: hidden; }
	.input-tabs-target { flex: 0 0 auto; padding: 0 22px 0 16px; }
	.description-action-target { flex: 0 0 auto; padding: 0 22px 10px 16px; }
	.work-record-scroll { flex: 1 1 140px; min-height: 140px; overflow-y: auto; overflow-x: hidden; padding: 14px 16px; border-top: 1px solid var(--border); display: flex; flex-direction: column; gap: 14px; }
	.panel-scroll, .work-record-scroll { scrollbar-gutter: stable; }
	@media (max-width: 1180px) {
		.panel-scroll, .work-record-scroll, .description-action-target { padding-inline: 12px; }
		.input-tabs-target, .description-action-target { padding-left: 12px; padding-right: 18px; }
	}

	.panel-section { display: flex; flex-direction: column; gap: 6px; }
	.ddl-empty-label { display: inline-flex; align-items: center; gap: 5px; }
	.ddl-empty-head { display: flex; align-items: center; justify-content: space-between; padding: 8px 16px; border-top: 1px solid var(--border); color: var(--fg2); font-size: var(--ui-font-size-12); }
	.image-before-review summary { cursor: pointer; color: var(--fg2); font-size: var(--ui-font-size-12); }
	.image-before-review p { color: var(--fg3); font-size: var(--ui-font-size-12); line-height: 1.6; }
	.image-before-review pre {
		white-space: pre-wrap; overflow-wrap: anywhere;
		font-family: inherit; font-size: var(--ui-font-size-14); line-height: 1.78; color: var(--fg);
	}
	.displayed-work-heading {
		margin: 4px 0 0;
		color: var(--fg);
		font-size: var(--ui-font-size-12);
		font-weight: 600;
	}

	/* thinking */
	.thinking-details {
		font-size: var(--ui-font-size-12); background: #f3efe6;
		border-left: 3px solid #c9a08a; border-radius: 0 3px 3px 0; padding: 6px 10px;
	}
	.thinking-details summary { cursor: pointer; color: #8a6f5a; font-style: italic; }
	.thinking-details pre {
		white-space: pre-wrap; word-break: break-word; color: #6b5340;
		font-family: inherit; line-height: 1.6; margin-top: 6px;
		max-height: 180px; overflow-y: auto; font-size: var(--ui-font-size-12);
	}

	/* Stats */
	.stats-toggle {
		display: flex; align-items: center; gap: 5px;
		width: 100%; padding: 6px 0;
		border: none; background: none;
		color: var(--fg2); font-size: var(--ui-font-size-12); cursor: pointer;
		text-align: left; font-family: inherit;
	}
	.stats-arrow {
		display: inline-block; font-size: var(--ui-font-size-9);
		transition: transform 0.15s;
	}
	.stats-arrow.open { transform: rotate(90deg); }
	.stats-detail {
		background: var(--bg2); border-radius: var(--r); border-left: 2px solid var(--border2);
		padding: 8px 10px; font-size: var(--ui-font-size-12); color: var(--fg2); line-height: 1.5;
		overflow: hidden;
	}
	.stats-grid {
		display: grid;
		gap: 5px;
	}
	.stats-row {
		display: grid;
		grid-template-columns: minmax(108px, 0.75fr) minmax(0, 1.25fr);
		gap: 8px;
		align-items: start;
		min-width: 0;
	}
	.stats-key { color: var(--fg3); min-width: 0; overflow-wrap: anywhere; }
	.stats-value {
		display: grid;
		grid-template-columns: minmax(86px, 1fr) minmax(100px, 1.1fr);
		gap: 6px 10px;
		min-width: 0;
		font-variant-numeric: tabular-nums;
	}
	.stats-value > span {
		min-width: 0;
		white-space: nowrap;
	}
	.stats-metric-label {
		display: inline-block;
		min-width: 3.9em;
		margin-right: 5px;
		color: var(--fg3);
		font-variant-numeric: normal;
	}
	.stats-total { font-weight: 500; }
	@media (max-width: 520px) {
		.stats-row { grid-template-columns: minmax(0, 1fr); }
		.stats-value { grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); }
	}

	/* App info */
	.app-info-backdrop {
		position: fixed;
		inset: 0;
		z-index: 700;
		background: rgba(0,0,0,0.25);
		backdrop-filter: blur(2px);
	}
	.app-info-modal {
		position: fixed;
		top: 50%;
		left: 50%;
		z-index: 701;
		width: min(780px, calc(100vw - 32px));
		max-height: min(720px, calc(100vh - 32px));
		transform: translate(-50%, -50%);
		display: flex;
		flex-direction: column;
		background: var(--panel2);
		border: 1px solid var(--border);
		border-radius: var(--r-lg);
		box-shadow: 0 18px 56px rgba(0,0,0,0.24);
		overflow: hidden;
	}
	.app-info-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		padding: 14px 16px;
		border-bottom: 1px solid var(--border);
	}
	.app-info-brand {
		display: flex;
		align-items: center;
		gap: 10px;
		min-width: 0;
	}
	.app-info-icon {
		width: 32px;
		height: 32px;
		object-fit: contain;
		flex: 0 0 auto;
	}
	.app-info-title {
		font-size: var(--ui-font-size-24);
		font-weight: 300;
		letter-spacing: 0;
	}
	.app-info-body {
		display: flex;
		flex-direction: column;
		gap: 18px;
		overflow-y: auto;
		padding: 18px 18px 20px;
		color: var(--fg2);
		font-size: var(--ui-font-size-13);
		line-height: 1.8;
	}
	.app-info-body h2 {
		margin: 0 0 6px;
		color: var(--fg);
		font-size: var(--ui-font-size-12);
		font-weight: 500;
		letter-spacing: 0.04em;
	}
	.app-info-body p {
		margin: 0;
		white-space: pre-line;
	}
	.app-info-licenses button {
		margin-top: 8px;
		font-family: inherit;
		font-size: var(--btn-sm-font-size);
		padding: var(--btn-sm-padding);
		border-radius: var(--btn-sm-radius);
		border: 1px solid var(--border);
		background: transparent;
		color: var(--accent);
		cursor: pointer;
	}
	.app-info-licenses button:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}
	.app-info-creator {
		margin-bottom: 4px;
		color: var(--fg);
		font-size: var(--ui-font-size-14);
		font-weight: 500;
	}
	.app-info-meta {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr);
		gap: 6px 14px;
		margin: 0;
		padding-top: 2px;
		font-size: var(--ui-font-size-12);
		line-height: 1.6;
	}
	.app-info-meta div {
		display: contents;
	}
	/* A row that carries several label/value pairs on one line, rather than one
	   pair per grid row. It spans both columns and wraps on a narrow window. */
	.app-info-meta .app-info-row {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: 2px 14px;
		grid-column: 1 / -1;
	}
	.app-info-meta .app-info-row dd {
		margin-right: 4px;
	}
	.app-info-meta dt {
		color: var(--fg3);
	}
	.app-info-meta dd {
		min-width: 0;
		margin: 0;
		color: var(--fg);
		word-break: break-word;
	}
	.app-info-meta a {
		color: var(--accent);
		text-decoration: none;
	}
	.app-info-meta a:hover {
		text-decoration: underline;
	}
	.app-info-vocab {
		width: 100%;
		border-collapse: collapse;
		font-size: var(--ui-font-size-12);
		line-height: 1.6;
	}
	.app-info-vocab th,
	.app-info-vocab td {
		padding: 5px 10px 5px 0;
		text-align: left;
		vertical-align: top;
		border-bottom: 1px solid var(--border);
	}
	.app-info-vocab thead th {
		color: var(--fg3);
		font-weight: 500;
		white-space: nowrap;
	}
	.app-info-vocab tbody th {
		color: var(--fg);
		font-weight: 500;
		white-space: nowrap;
		padding-right: 16px;
	}
	.app-info-vocab tbody td {
		color: var(--fg2);
		min-width: 0;
	}
	.app-info-vocab tbody tr:last-child th,
	.app-info-vocab tbody tr:last-child td {
		border-bottom: none;
	}

	/* Sketching (Stage 0.5). Reads as prose, not as code: the instructions below it
	   are monospace because they are a score, this is the author's own language. */
	.sketch-section { display: grid; gap: 6px; }
	.sketch-head { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
	.sketch-title { font-size: var(--ui-font-size-12); color: var(--fg2); }
	/* Matches the expanded-DDL toggle: the two folds in this panel are one
	   control repeated, so they read and behave the same. */
	.sketch-toggle {
		display: flex;
		align-items: center;
		gap: 5px;
		padding: 6px 0;
		border: 0;
		background: none;
		color: var(--fg3);
		font-family: inherit;
		cursor: pointer;
		text-align: left;
	}
	.sketch-arrow {
		display: inline-block;
		font-size: var(--ui-font-size-8);
		transition: transform 0.15s ease;
	}
	.sketch-arrow.open { transform: rotate(90deg); }
	.sketch-grain { font-size: var(--ui-font-size-12); color: var(--fg3); margin-left: auto; }
	.sketch-body {
		padding: 8px 10px;
		border: 1px solid var(--border);
		background: color-mix(in srgb, var(--bg2) 68%, transparent);
		font-size: var(--ui-font-size-14);
		line-height: 1.7;
		color: var(--fg2);
		white-space: pre-wrap;
		margin: 0;
	}
	.sketch-note { margin: 0; font-size: var(--ui-font-size-12); line-height: 1.6; color: var(--fg3); }

	/* A limit taking effect is not a warning: nothing went wrong, a setting was
	   honoured. So it reads in the ordinary border, not the amber one. */
	.limit-notes {
		border: 1px solid var(--border);
		background: color-mix(in srgb, var(--bg2) 68%, transparent);
	}
	.limit-notes-title {
		color: var(--fg2);
		font-size: var(--ui-font-size-11);
		font-weight: 500;
		margin-bottom: 4px;
	}
	.limit-note-line {
		color: var(--fg2);
		font-size: var(--ui-font-size-11);
		line-height: 1.5;
		word-break: break-word;
	}

	/* ── Animations ─────────────────────────────────────────── */
	@keyframes inkupulse {
		0%, 100% { opacity: 1; transform: scale(1); }
		50%       { opacity: 0.4; transform: scale(0.7); }
	}
	@keyframes birdWalk {
		0% { transform: translate(-28px, 0) scaleX(1); }
		9% { transform: translate(-14px, -1px) scaleX(1); }
		18% { transform: translate(-14px, 0) scaleX(1); }
		28% { transform: translate(12px, -1px) scaleX(1); }
		36% { transform: translate(12px, 0) scaleX(1); }
		44% { transform: translate(5px, 0) scaleX(1); }
		48% { transform: translate(2px, 0) scaleX(1); }
		52% { transform: translate(0, 0) scaleX(-1); }
		62% { transform: translate(-18px, -1px) scaleX(-1); }
		72% { transform: translate(-18px, 0) scaleX(-1); }
		82% { transform: translate(10px, -1px) scaleX(-1); }
		90% { transform: translate(10px, 0) scaleX(-1); }
		96% { transform: translate(-6px, 0) scaleX(-1); }
		100% { transform: translate(-28px, 0) scaleX(1); }
	}
	@keyframes birdSideView {
		0%, 40%, 56%, 94%, 100% { opacity: 1; transform: scaleX(1); }
		46%, 50%, 98% { opacity: 0; transform: scaleX(0.72); }
	}
	@keyframes birdFrontView {
		0%, 42%, 56%, 96%, 100% { opacity: 0; transform: scaleX(0.86); }
		47%, 50%, 53%, 98% { opacity: 1; transform: scaleX(1); }
	}
	@keyframes birdThreeQuarterView {
		0%, 39%, 57%, 93%, 100% { opacity: 0; transform: rotate(0deg); }
		43%, 55%, 95%, 99% { opacity: 0.92; transform: rotate(3deg); }
	}
	@keyframes birdWing {
		0%, 18%, 38%, 55%, 72%, 100% { transform: rotate(0deg) scaleY(1); }
		22%, 24%, 26% { transform: rotate(-28deg) scaleY(0.75); }
		29% { transform: rotate(8deg) scaleY(1.08); }
		78%, 80% { transform: rotate(-18deg) scaleY(0.82); }
		82% { transform: rotate(6deg) scaleY(1.06); }
	}
	@keyframes birdPeck {
		0%, 42%, 58%, 100% { transform: rotate(0deg) translateY(0); }
		46%, 50%, 54% { transform: rotate(-16deg) translateY(5px); }
		48%, 52%, 56% { transform: rotate(5deg) translateY(0); }
	}
	@keyframes birdPreen {
		0%, 62%, 78%, 100% { transform: rotate(0deg); }
		66%, 70%, 74% { transform: rotate(9deg) translateX(1px); }
		68%, 72% { transform: rotate(-5deg) translateX(-1px); }
	}
	@keyframes birdHead {
		0%, 42%, 58%, 62%, 100% { transform: rotate(0deg); }
		46%, 50%, 54% { transform: rotate(-22deg) translate(-1px, 4px); }
		66%, 70%, 74% { transform: rotate(18deg) translate(5px, 2px); }
	}
	@keyframes birdStepA {
		0%, 100% { transform: rotate(0deg); }
		45% { transform: rotate(14deg) translateX(1px); }
	}
	@keyframes birdStepB {
		0%, 100% { transform: rotate(0deg); }
		45% { transform: rotate(-14deg) translateX(-1px); }
	}
</style>
