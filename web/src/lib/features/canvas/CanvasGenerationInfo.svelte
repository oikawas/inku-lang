<script lang="ts">
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import OutputTabsContent from '$lib/components/OutputTabsContent.svelte';
	import Tooltip from '$lib/components/Tooltip.svelte';
	import { colorMapEntries, colorWordLabel, type ColorMap } from '$lib/colors';
	import { buildWithPlatform } from '$lib/renderBuild';
	import type { ComposeFallbackState } from '$lib/composeFallback';
	import { derivationText, derivationWhole } from '$lib/derivation';
	import type { HistoryMutations } from '$lib/features/history/mutations';
	import type { DrawerTab } from '$lib/drawerScroll';
	import { formatByteSize, groupDigits } from '$lib/formatNumber';
	import { hashDigest, hashRowLabel } from '$lib/hashIdentity';
	import type { CopyOutcome } from '$lib/copy-outcome.svelte';
	import { t } from '$lib/i18n/index.svelte';
	import { noun } from '$lib/i18n/en';
	import { normalizeSketchGrain, normalizeSketchState, sketchGrainLabel, sketchStateNote } from '$lib/sketch';
	// Laws by name, their codes after them (2026-11-13: the codes stay only here, in the details).
	import { colorLawNameWithCode, lawNameWithCode } from '$lib/features/composition-record/composition-names';
	import {
		compositionColorsChangeLabel, compositionColorsChanges, compositionColorsStateNote,
		compositionFormLabel, compositionKindLabel, compositionMeasureLabel, compositionMeasureSummary, compositionRoleLabel,
		compositionStateNote, drawRouteLabel, droppedReadingLines, figureWhoLabel, readingStateNote, reviewStateNote, stopReason, type DescriptionDdlRecord, type WrittenDdlStop
	} from '$lib/draw-route';
	import type { SvgWeight } from '$lib/svgWeight';
	import { loadSystemPrompts, type SystemPromptsState } from './system-prompts';
	import { generationInfoSettings } from './generation-info-settings.svelte';
	import { outputLimitRows, tokenStageLabel, tokenStageRows, type ProviderUsage } from './generation-info-tokens';
	import { offerName, offerReason, offerStage, type PluginOfferRecord } from './plugin-offers';
	import { catalogReadingDetails, catalogReadingForWork, type CatalogReading } from './catalog-reading';
	import { scoreVersionDisplay } from './score-version';
	import { catalogFallbackRecord, drawOptionRows, type RecordedDrawOptions } from '$lib/features/draw-options';

	export type GenerationInfoWork = {
		draw_options?: RecordedDrawOptions | null;
		score?: { version?: string | null } | null;
		plugin_offers?: PluginOfferRecord[] | null;
		image_ddl?: Record<string, unknown> | null;
		/** The read-and-draw record; present only on a work drawn that way. */
		description_ddl?: DescriptionDdlRecord | null;
		catalog_reading?: CatalogReading | null;
		image_provenance?: string | null;
		note?: string | null;
		starred?: boolean;
		shared?: boolean;
		description_hash?: string | null;
		render_hash?: string | null;
		render_platform?: string | null;
		render_build_number?: string | null;
		render_engine_version?: string | null;
		ddl_version?: string | null;
		ddl_engine_version?: string | null;
		render_seed?: number | string | null;
		render_wild?: boolean | null;
		seed_text?: string | null;
		focus?: string | null;
		composition_seed?: number | string | null;
		variation_amplitude?: string | null;
		variation_seed?: number | string | null;
		pipeline_variation_id?: string | null;
		pipeline_revision?: string | null;
		render_color_map?: ColorMap | null;
		render_canvas_aspect_ratio?: number | null;
		derivation_kind?: string | null;
		batch_run_id?: string | null;
		batch_line_number?: number | null;
		instruction_lang_requested?: string | null;
		instruction_lang_resolved?: string | null;
		ui_lang?: string | null;
		sketch_grain?: string | null;
		sketch_state?: string | null;
		derivation_metadata?: Record<string, unknown>;
		elapsed_ms?: number | null;
		elapsed_total_ms?: number | null;
		tokens_in?: number | null;
		tokens_out?: number | null;
		tokens_in_stage1?: number | null;
		tokens_out_stage1?: number | null;
		tokens_in_stage2?: number | null;
		tokens_out_stage2?: number | null;
		/** How the color catalog was asked for; `auto` read it from the description. */
		catalog_mode?: string | null;
		/** The tokens by stage; absent on a work drawn before the record (2026-10-26). */
		provider_usage?: ProviderUsage | null;
	};

	type Props = {
		open: boolean;
		aboveOverview?: boolean;
		tab: DrawerTab;
		drawerEl?: HTMLElement | null;
		detailsScrollEl?: HTMLElement | null;
		tabsScrollEl?: HTMLElement | null;
		result: GenerationInfoWork | null;
		statusHistoryItem: GenerationInfoWork | null;
		workId: string | null;
		interactionLocked: boolean;
		isJapanese: boolean;
		developerMode: boolean;
		statusTenkei: string | null;
		statusGeneration: number | null;
		statusStage1Model: string;
		statusStage2Model: string;
		statusCatalogName: string;
		statusCanvasName: string;
		currentRenderedAt: string | null;
		interpretFallbackReason: string | null;
		composeFallbackRecord: ComposeFallbackState;
		composeFallbackDrawnReason: string | null;
		detailSvgWeight: SvgWeight | null;
		detailSvgBytes: number | null;
		statusHashLabel: string;
		stage1PromptText: string;
		ddl: string | null;
		copies: CopyOutcome;
		scoreJsonText: string;
		scoreJsonLines: string[];
		scoreJsonSeparatorLine: number | null;
		onClose: () => void;
		onSaveNote: HistoryMutations['saveNote'];
		onCopyStatusHash: () => void | Promise<void>;
		onCopyPromptText: (kind: 'sketch' | 'stage1' | 'composition' | 'laws' | 'colors' | 'reading' | 'stage2' | 'score', text: string | null | undefined) => void | Promise<void>;
	};

	let {
		open,
		aboveOverview = false,
		tab = $bindable('details'),
		drawerEl = $bindable(null),
		detailsScrollEl = $bindable(null),
		tabsScrollEl = $bindable(null),
		result,
		statusHistoryItem,
		workId,
		interactionLocked,
		isJapanese,
		developerMode,
		statusTenkei,
		statusGeneration,
		statusStage1Model,
		statusStage2Model,
		statusCatalogName,
		statusCanvasName,
		currentRenderedAt,
		interpretFallbackReason,
		composeFallbackRecord,
		composeFallbackDrawnReason,
		detailSvgWeight,
		detailSvgBytes,
		statusHashLabel,
		stage1PromptText,
		ddl,
		copies,
		scoreJsonText,
		scoreJsonLines,
		scoreJsonSeparatorLine,
		onClose,
		onSaveNote,
		onCopyStatusHash,
		onCopyPromptText
	}: Props = $props();

	async function copyWorkId(): Promise<void> {
		if (workId) await copies.copy(workId, workId);
	}

	// The system prompts are the ones this work sent, read from its execution
	// when the tab is first shown for it. A later revision of the same
	// variation (an approved patch) may have sent another Stage 2.
	const systemPromptsVariationId = $derived(statusHistoryItem?.pipeline_variation_id ?? result?.pipeline_variation_id ?? null);
	const systemPromptsRevision = $derived(statusHistoryItem?.pipeline_revision ?? result?.pipeline_revision ?? null);
	let systemPrompts = $state<SystemPromptsState>({ state: 'loading' });
	let systemPromptsKey: string | null = null;
	$effect(() => {
		if (!open || tab !== 'prompts') return;
		const variationId = systemPromptsVariationId;
		const key = `${variationId ?? ''}@${systemPromptsRevision ?? ''}`;
		if (key === systemPromptsKey) return;
		systemPromptsKey = key;
		systemPrompts = { state: 'loading' };
		void loadSystemPrompts(variationId).then((loaded) => {
			if (systemPromptsKey === key) systemPrompts = loaded;
		});
	});

	const detailRenderSeed = $derived(statusHistoryItem?.render_seed ?? result?.render_seed ?? null);
	// The same recorded choices as the strip, named as the strip names them.
	const optionRows = $derived(drawOptionRows(statusHistoryItem?.draw_options ?? result?.draw_options, t(),
		{ names: { catalog: () => statusCatalogName, canvas: () => statusCanvasName } }));
	const optionText = (key: string) => optionRows.find((row) => row.key === key)?.text ?? t().drawOptionsUnavailable;
	const detailVarySeed = $derived(statusHistoryItem?.composition_seed ?? result?.composition_seed ?? null);
	// The stored form is `<scheme>:<digest>`. The scheme is named in the row's
	// label and the digest stands alone in the cell, so the value shown is the
	// value copied. See $lib/hashIdentity.
	const storedDescriptionHash = $derived(statusHistoryItem?.description_hash ?? result?.description_hash ?? '');
	const storedRenderHash = $derived(statusHistoryItem?.render_hash ?? result?.render_hash ?? '');
	const detailDescriptionHash = $derived(hashDigest(storedDescriptionHash));
	const detailRenderHash = $derived(hashDigest(storedRenderHash));
	const detailDescriptionHashLabel = $derived(hashRowLabel('description hash', storedDescriptionHash));
	const detailRenderHashLabel = $derived(hashRowLabel('render hash', storedRenderHash));
	const detailEngineVersion = $derived(statusHistoryItem?.render_engine_version ?? result?.render_engine_version ?? '');
	const detailDdlVersion = $derived(statusHistoryItem?.ddl_version ?? result?.ddl_version ?? '');
	const detailDdlEngineVersion = $derived(statusHistoryItem?.ddl_engine_version ?? result?.ddl_engine_version ?? '');
	const detailScoreVersion = $derived(scoreVersionDisplay(statusHistoryItem ? statusHistoryItem.score : result?.score, t().historyVersionNotRecorded));
	// The number is read with the device that drew the work (2026-12-07).
	const detailBuild = $derived(buildWithPlatform(statusHistoryItem?.render_platform ?? result?.render_platform,
		statusHistoryItem?.render_build_number ?? result?.render_build_number));
	const detailImageRecord = $derived(statusHistoryItem?.image_ddl ?? result?.image_ddl ?? null);
	// An automatic choice that fell back says why after the catalog's name, in
	// place of the strip's mode (the author's sample, 2026-12-07, I-730).
	const catalogFallback = $derived(catalogFallbackRecord(statusHistoryItem?.draw_options ?? result?.draw_options, !!detailImageRecord, t(),
		() => statusCatalogName));
	const detailImageProvenance = $derived(statusHistoryItem?.image_provenance ?? result?.image_provenance ?? '');
	// Read and draw (SPEC 12.6.7): the reading, what its anchor check dropped,
	// each answer the run read, and whether the drawing was seen.
	const detailReadRecord = $derived(statusHistoryItem?.description_ddl ?? result?.description_ddl ?? null);
	const catalogReading = $derived(catalogReadingForWork(statusHistoryItem, result));
	const catalogReadingInfo = $derived(catalogReading ? catalogReadingDetails(catalogReading, isJapanese) : null);
	const detailPluginOffers = $derived(statusHistoryItem?.plugin_offers ?? result?.plugin_offers ?? null);
	const detailReadDropped = $derived(droppedReadingLines(detailReadRecord, isJapanese));
	// The composition and laws (2026-10-26): what was decided, how the last
	// measure came out, and which thing each sentence draws.
	const detailComposition = $derived(detailReadRecord?.composition ?? null);
	const detailCompositionMeasure = $derived(compositionMeasureSummary(detailComposition, isJapanese));
	// The colors chosen after the review (2026-10-26), on a run that reached them.
	const detailCompositionColors = $derived(detailComposition?.colors ?? null);
	const detailCompositionColorsChanges = $derived(compositionColorsChanges(detailCompositionColors));
	const detailCompositionSentences = $derived(
		(Array.isArray(detailComposition?.known) ? detailComposition.known : []) as { thing?: number; text?: string }[]
	);
	const inParens = (text: string) => isJapanese ? `（${text}）` : ` (${text})`;
	const detailCompositionThing = (thing: unknown) => {
		const found = detailComposition?.answer?.things?.find((item) => item.thing === thing);
		return found ? `${thing}${inParens(found.what ?? '')}` : String(thing ?? '');
	};
	const readRoundLabel = (stage: unknown) => stage === 'review_description_ddl'
		? (isJapanese ? '見比べ' : 'Review')
		: (isJapanese ? '書く' : 'Writing');
	const detailDerivationMetadata = $derived(statusHistoryItem?.derivation_metadata ?? result?.derivation_metadata ?? {});
	// Who wrote a fixed thesis (step 4c), from the saved metadata; unknown, nothing is added.
	const thesisBy = $derived.by(() => {
		const source = [statusHistoryItem?.derivation_metadata, result?.derivation_metadata]
			.map((metadata) => metadata?.thesis_source).find((value) => value === 'author' || value === 'proposed');
		return source === 'proposed' ? t().compositionThesisProposed : source === 'author' ? t().compositionThesisAuthorWrote : null;
	});
	const detailResolvedLang = $derived(statusHistoryItem?.instruction_lang_resolved ?? result?.instruction_lang_resolved ?? '');
	const detailStage1Lang = $derived(typeof detailDerivationMetadata.stage1_language === 'string' ? detailDerivationMetadata.stage1_language : detailResolvedLang);
	const detailStage2Lang = $derived(typeof detailDerivationMetadata.stage2_language === 'string' ? detailDerivationMetadata.stage2_language : detailResolvedLang);
	const displayLanguageName = (lang: string) => lang === 'ja' ? (isJapanese ? '日本語' : 'Japanese') : lang === 'en' ? 'English' : lang || '-';
	// A saved work stores 0 when its sender sent no time (a work saved through the
	// API, for one): no run takes 0 ms, so 0 reads as "not recorded", not 0.0s.
	const detailElapsedMs = $derived(statusHistoryItem?.elapsed_ms ?? result?.elapsed_total_ms ?? null);
	const detailTokensIn = $derived(statusHistoryItem?.tokens_in ?? ((result?.tokens_in_stage1 ?? 0) + (result?.tokens_in_stage2 ?? 0) || null));
	const detailTokensOut = $derived(statusHistoryItem?.tokens_out ?? ((result?.tokens_out_stage1 ?? 0) + (result?.tokens_out_stage2 ?? 0) || null));
	// The stages' rows follow the total only when the account chose the detail.
	const detailTokenStages = $derived(
		generationInfoSettings.tokenDetail ? tokenStageRows(statusHistoryItem?.provider_usage ?? result?.provider_usage) : []
	);
	// Answers cut at the output limit, shown whatever the token detail (2026-11-27).
	const detailOutputLimits = $derived(outputLimitRows(statusHistoryItem?.provider_usage ?? result?.provider_usage));
	const tokenCount = (value: number | null) => (value == null ? '-' : groupDigits(value));
	const detailRequestedLang = $derived(statusHistoryItem?.instruction_lang_requested ?? result?.instruction_lang_requested ?? '');
	const detailUiLang = $derived(statusHistoryItem?.ui_lang ?? result?.ui_lang ?? '');
	const detailFocus = $derived(statusHistoryItem?.focus ?? result?.focus ?? '');
	const detailSeedText = $derived(statusHistoryItem?.seed_text ?? result?.seed_text ?? '');
	// Null predates the Wild field and is different from an explicit Off.
	const recordedWild = $derived((statusHistoryItem?.draw_options ?? result?.draw_options)?.wild ?? null);
	const detailWild = $derived(recordedWild == null ? null : recordedWild === 'on');
	const detailVariationAmplitude = $derived(statusHistoryItem?.variation_amplitude ?? result?.variation_amplitude ?? '');
	const detailVariationSeed = $derived(statusHistoryItem?.variation_seed ?? result?.variation_seed ?? null);
	// Sketch from life (Stage 0.5) records both what the layer did (fine, coarse,
	// fallback, off, or not applicable) and the requested grain. The prose the
	// layer wrote is deliberately absent here because the describe panel already
	// gives it enough room. A missing state belongs to work drawn before the field
	// existed and is not Off, so absence keeps its own sentence.
	const detailSketchState = $derived(normalizeSketchState(statusHistoryItem?.sketch_state ?? result?.sketch_state));
	const detailSketchGrain = $derived(
		detailSketchState === 'fine' || detailSketchState === 'coarse'
			? detailSketchState
			: normalizeSketchGrain(statusHistoryItem?.sketch_grain ?? result?.sketch_grain)
	);
	// Plain fine and coarse runs need no note because the grain row says enough.
	const detailSketchNote = $derived(sketchStateNote(detailSketchState, isJapanese));
	// An empty canvas has no work to report; it is not a pre-field historical work.
	const hasSketchDetails = $derived(!!(statusHistoryItem ?? result));
	// The colors this work was actually drawn in are authoritative here. The
	// catalog names the table, while this is the row the work retained; an empty
	// list means no map was recorded, not that nine defaults were used.
	const detailColorMap = $derived(colorMapEntries(statusHistoryItem?.render_color_map ?? result?.render_color_map));
	const detailCanvasRatio = $derived(statusHistoryItem?.render_canvas_aspect_ratio ?? result?.render_canvas_aspect_ratio ?? null);
	const detailDerivationKind = $derived(statusHistoryItem?.derivation_kind ?? result?.derivation_kind ?? null);
	const detailBatchRunId = $derived(statusHistoryItem?.batch_run_id ?? '');
	const detailBatchLine = $derived(statusHistoryItem?.batch_line_number ?? null);
	// An unsaved preview must not display or edit its parent's comment.
	const detailNote = $derived(workId ? (statusHistoryItem?.note ?? result?.note ?? '') : '');
	const canEditNote = $derived(!!workId && !(statusHistoryItem?.shared ?? result?.shared));
	let noteDrafts = $state<Record<string, string>>({});
	let noteSavingId = $state<string | null>(null);
	let noteSaveFailedId = $state<string | null>(null);
	const noteText = $derived(workId ? (noteDrafts[workId] ?? detailNote) : '');
	const noteChanged = $derived(noteText.trim() !== detailNote.trim());

	async function saveNote(): Promise<void> {
		const id = workId;
		if (!id || !canEditNote || interactionLocked || noteSavingId || !noteChanged) return;
		const item = { id, starred: !!(statusHistoryItem?.starred ?? result?.starred) };
		noteSavingId = id;
		noteSaveFailedId = null;
		try {
			await onSaveNote(item, noteText);
			// Keep drafts for other works when navigation changes during a save.
			delete noteDrafts[id];
		} catch {
			noteSaveFailedId = id;
		} finally {
			noteSavingId = null;
		}
	}
	const variationAmplitudeLabel = (amplitude: string) =>
		amplitude === 'small' ? t().retiredVariationSmall
		: amplitude === 'medium' ? t().retiredVariationMedium
		: amplitude === 'large' ? t().retiredVariationLarge
		: amplitude;
	// Comments have their own section, independent of the work's provenance.
	const hasOriginDetails = $derived(
		statusGeneration != null || detailDerivationKind != null || !!detailBatchRunId
	);
</script>

<aside
	bind:this={drawerEl}
	class="generation-info"
	class:open
	class:above-overview={aboveOverview}
	aria-hidden={!open}
	aria-label={isJapanese ? '生成情報' : 'Provenance'}
>
	<header class="generation-info-head">
		<strong>{isJapanese ? '生成情報' : 'Provenance'}</strong>
		<button type="button" class="close-btn" onclick={onClose} aria-label={t().closeLabel}><InkuIcon name="btn-close" /></button>
	</header>
	<div class="generation-info-tabs" role="tablist">
		<button type="button" role="tab" aria-selected={tab === 'details'} class:active={tab === 'details'} onclick={() => (tab = 'details')}>{isJapanese ? '詳細' : 'Details'}</button>
		<button type="button" role="tab" aria-selected={tab === 'prompts'} class:active={tab === 'prompts'} onclick={() => (tab = 'prompts')}>{t().tabPrompts}</button>
		<button type="button" role="tab" aria-selected={tab === 'score'} class:active={tab === 'score'} onclick={() => (tab = 'score')}>{t().tabScore}</button>
	</div>
	<div class="generation-info-content">
		{#if tab === 'details'}
			{#snippet term(label: string, hint: string)}
				<dt><Tooltip placement="right" text={hint}><span>{label}</span></Tooltip></dt>
			{/snippet}
			<div class="generation-details" bind:this={detailsScrollEl}>
				{#if detailImageRecord}
					<section class="detail-group">
						<h4>{t().imageTab} · {t().imageProvenanceLabel}</h4>
						<p class="detail-note">{detailImageProvenance || '-'}</p>
						{#each (detailImageRecord.stops ?? []) as WrittenDdlStop[] as stop, index (index)}
							<p class="detail-note">{stop.stage === 'review_image_ddl' ? t().runStageImageReview : t().runStageImageWriting}{stop.asked_again ? (isJapanese ? '（聞き直し）' : ' (asked again)') : ''} · {isJapanese ? `答えなし（${stopReason(stop, true)}）` : `no answer (${stopReason(stop, false)})`}</p>
						{/each}
					</section>
				{/if}
				<section class="detail-group">
					<h4 id="generation-info-comment-heading">{t().historyPreviewCommentLabel}</h4>
					{#if canEditNote}
						<textarea
							aria-labelledby="generation-info-comment-heading"
							maxlength="240"
							rows="3"
							value={noteText}
							disabled={interactionLocked || noteSavingId !== null}
							oninput={(event) => {
								if (workId) noteDrafts[workId] = event.currentTarget.value;
								noteSaveFailedId = null;
							}}
						></textarea>
						<div class="detail-note-actions">
							{#if workId && noteSaveFailedId === workId}<span class="detail-note-error" role="alert">{t().historyPreviewCommentSaveFailed}</span>{/if}
							<button type="button" disabled={interactionLocked || noteSavingId !== null || !noteChanged} onclick={() => void saveNote()}>{workId && noteSavingId === workId ? t().historyPreviewCommentSaving : t().historyPreviewCommentSave}</button>
						</div>
					{:else}
						<p class="detail-note">{detailNote || (hasSketchDetails && !workId ? t().provenanceWorkNotSaved : '-')}</p>
					{/if}
				</section>
				{#if detailPluginOffers?.some((record) => record.offered.length > 0)}
					<section class="detail-group">
						<h4>{isJapanese ? '提示したプラグイン' : 'Offered plugins'}</h4>
						{#each detailPluginOffers as record, index (index)}
							<p class="detail-note">{offerStage(record.stage, isJapanese)}: {record.offered.length ? record.offered.map(item => `${offerName(item, isJapanese)}${inParens(offerReason(item.reason, isJapanese))}`).join(isJapanese ? '、' : ', ') : (isJapanese ? '提示なし' : 'None offered')}</p>
							{#if record.omitted.length}<p class="detail-note">{isJapanese ? '上限で落とした語' : 'Omitted by the limit'}: {record.omitted.map(item => offerName(item, isJapanese)).join(isJapanese ? '、' : ', ')}</p>{/if}
						{/each}
					</section>
				{/if}
				<!-- A read-and-draw work's sketch text is its reading, which its own section shows. -->
				{#if hasSketchDetails && !detailReadRecord}
					<section class="detail-group">
						<h4>{t().sketchLabel}</h4>
						<dl>
							{#if detailSketchGrain}
								{@render term(t().sketchGrainLabel, t().provenanceHintSketchGrain)}<dd>{sketchGrainLabel(detailSketchGrain, isJapanese)}</dd>
							{/if}
							{#if detailSketchNote}
								{@render term(t().provenanceLabelSketchRecord, t().provenanceHintSketchRecord)}<dd>{detailSketchNote}</dd>
							{/if}
						</dl>
					</section>
				{/if}
				{#if detailReadRecord}
					<section class="detail-group">
						<h4>{drawRouteLabel('read_and_draw', isJapanese)}</h4>
						<dl>
							{@render term(isJapanese ? '描き方' : 'Drawing', t().provenanceHintDrawRoute)}<dd>{drawRouteLabel('read_and_draw', isJapanese)}</dd>
							{@render term(isJapanese ? '読み' : 'Reading', t().provenanceHintReading)}<dd>{readingStateNote(detailReadRecord.reading_state, isJapanese)}</dd>
							{@render term(isJapanese ? '見比べ' : 'Review', t().provenanceHintReadReview)}<dd>{reviewStateNote(detailReadRecord, isJapanese)}</dd>
							{#if detailReadRecord.source_labels?.length}
								{@render term(isJapanese ? '札' : 'Labels', t().provenanceHintReadLabels)}<dd>{detailReadRecord.source_labels.join(' / ')}</dd>
							{/if}
						</dl>
						{#if detailReadRecord.reading_text}
							<pre class="detail-read-text">{detailReadRecord.reading_text}</pre>
						{/if}
						{#if detailReadDropped.length}
							<p class="detail-note">{isJapanese ? '記述と札に無いため落とした項目' : 'Dropped: not in the description or its labels'}</p>
							<ul class="detail-read-list">
								{#each detailReadDropped as line, index (index)}<li>{line}</li>{/each}
							</ul>
						{/if}
						{#if detailReadRecord.rounds?.length || detailReadRecord.stops?.length}
							<p class="detail-note">{isJapanese ? '回の記録' : 'Rounds'}</p>
							<ol class="detail-read-list">
								{#each detailReadRecord.rounds ?? [] as round, index (index)}
									<li>
										{readRoundLabel(round.stage)}{round.asked_again ? (isJapanese ? '（聞き直し）' : ' (asked again)') : ''}
										· {isJapanese ? `指示 ${round.instructions ?? 0}・直す行 ${round.problems ?? 0}` : `${round.instructions ?? 0} ${noun(round.instructions ?? 0, 'instruction')}, ${round.problems ?? 0} ${noun(round.problems ?? 0, 'line')} to fix`}
										{#if round.figures?.length}
											· {round.figures.map((figure) => `${figureWhoLabel(figure.who, isJapanese)}: ${figure.what ?? ''}`).join(isJapanese ? '、' : ', ')}
										{/if}
									</li>
								{/each}
								{#each detailReadRecord.stops ?? [] as stop, index (index)}
									<li>{readRoundLabel(stop.stage)}{stop.asked_again ? (isJapanese ? '（聞き直し）' : ' (asked again)') : ''} · {isJapanese ? `答えなし（${stopReason(stop, true)}）` : `no answer (${stopReason(stop, false)})`}</li>
								{/each}
							</ol>
						{/if}
						{#if detailReadRecord.before_review}
							<details class="detail-read-before">
								<summary>{isJapanese ? '見比べる前の指示書' : 'Instructions before the review'}</summary>
								<pre>{detailReadRecord.before_review}</pre>
							</details>
						{/if}
					</section>
				{/if}
				{#if detailComposition}
					<section class="detail-group">
						<h4>{isJapanese ? '構図と法則' : 'Composition and laws'}</h4>
						<dl>
							{@render term(isJapanese ? '状態' : 'State', t().provenanceHintComposition)}<dd>{compositionStateNote(detailComposition, isJapanese)}</dd>
							{#if detailComposition.answer}
								{@render term(isJapanese ? '命題' : 'Thesis', t().provenanceHintComposition)}<dd>{detailComposition.answer.thesis ?? '-'}{#if typeof detailComposition.requested_thesis === 'string' && thesisBy}{isJapanese ? `（${thesisBy}）` : ` (${thesisBy})`}{/if}</dd>
								{@render term(isJapanese ? '画の型' : 'Form', t().provenanceHintComposition)}<dd>{compositionFormLabel(detailComposition.answer.form, isJapanese) || '-'}{#if typeof detailComposition.requested_form === 'string'}{isJapanese ? `（${t().compositionAuthorChose}）` : ` (${t().compositionAuthorChose})`}{/if}</dd>
								{@render term(isJapanese ? '主の法則' : 'Main law', t().provenanceHintComposition)}<dd>{detailComposition.answer.main_law ? lawNameWithCode(detailComposition.answer.main_law, isJapanese) : '-'}{#if typeof detailComposition.requested_main_law === 'string'}{isJapanese ? `（${t().compositionAuthorChose}）` : ` (${t().compositionAuthorChose})`}{/if}</dd>
								{@render term(isJapanese ? '法則' : 'Laws', t().provenanceHintComposition)}<dd>{Object.keys(detailComposition.answer.laws ?? {}).map((code) => lawNameWithCode(code, isJapanese)).join(isJapanese ? '、' : ', ') || '-'}</dd>
							{/if}
							{#if detailCompositionMeasure.counts.length}
								{@render term(isJapanese ? '最後の測り' : 'Last measure', t().provenanceHintCompositionMeasure)}<dd>{detailCompositionMeasure.counts.map(([state, count]) => `${compositionMeasureLabel(state, isJapanese)} ${count}`).join(isJapanese ? '、' : ', ')}</dd>
							{/if}
						</dl>
						{#if detailComposition.answer?.reason}
							<p class="detail-note">{isJapanese ? '理由' : 'Reason'}: {detailComposition.answer.reason}</p>
						{/if}
						{#if detailComposition.answer?.things?.length}
							<p class="detail-note">{isJapanese ? '物' : 'Things'}</p>
							<ul class="detail-read-list">
								{#each detailComposition.answer.things as thing, index (index)}
									<li>{thing.thing} {thing.what ?? ''} · {compositionRoleLabel(thing.role, isJapanese)} · {compositionKindLabel(thing.kind, isJapanese)}{thing.quote ? ` · 「${thing.quote}」` : ''}</li>
								{/each}
							</ul>
						{/if}
						{#if detailComposition.targets?.length}
							<p class="detail-note">{isJapanese ? '法則が決めた目標' : 'Targets the laws set'}</p>
							<ul class="detail-read-list">
								{#each detailComposition.targets as target, index (index)}<li>{target}</li>{/each}
							</ul>
						{/if}
						{#if detailCompositionMeasure.misses.length}
							<p class="detail-note">{isJapanese ? '合わなかった組' : 'Pairs that did not fit'}</p>
							<ul class="detail-read-list">
								{#each detailCompositionMeasure.misses as miss, index (index)}
									<li>{miss.law ? lawNameWithCode(miss.law, isJapanese) : ''} · {isJapanese ? '物' : 'thing'} {detailCompositionThing(Number(miss.thing))} · {compositionMeasureLabel(miss.state, isJapanese)}</li>
								{/each}
							</ul>
						{/if}
						{#if detailComposition.cards?.length}
							<p class="detail-note">{isJapanese ? 'カード' : 'Cards'}</p>
							<ul class="detail-read-list">
								{#each detailComposition.cards as card, index (index)}
									<li>{card.law ? lawNameWithCode(card.law, isJapanese) : ''} · {card.built ? (isJapanese ? '作った' : 'built') : `${isJapanese ? '作らなかった' : 'not built'}${card.reason ? inParens(card.reason) : ''}`}{card.motif ? ` · ${card.motif}` : ''}</li>
								{/each}
							</ul>
						{/if}
						{#if detailCompositionColors}
							<p class="detail-note">{isJapanese ? '配色' : 'Colors'}</p>
							<dl>
								{@render term(isJapanese ? '状態' : 'State', t().provenanceHintCompositionColors)}<dd>{compositionColorsStateNote(detailCompositionColors, isJapanese)}</dd>
								{#if detailCompositionColors.main_law}
									{@render term(isJapanese ? '主の法則' : 'Main law', t().provenanceHintCompositionColors)}<dd>{colorLawNameWithCode(detailCompositionColors.main_law, isJapanese)}</dd>
								{/if}
								{#if detailCompositionColors.laws?.length}
									{@render term(isJapanese ? '法則' : 'Laws', t().provenanceHintCompositionColors)}<dd>{detailCompositionColors.laws.map((code) => colorLawNameWithCode(code, isJapanese)).join(isJapanese ? '、' : ', ')}</dd>
								{/if}
								{#if detailCompositionColors.ground}
									{@render term(isJapanese ? '地' : 'Ground', t().provenanceHintCompositionColors)}<dd>{colorWordLabel(detailCompositionColors.ground, isJapanese)}</dd>
								{/if}
								{#if detailCompositionColorsChanges.length}
									{@render term(isJapanese ? '変えた文' : 'Lines changed', t().provenanceHintCompositionColors)}<dd>{detailCompositionColorsChanges.map(([how, count]) => `${compositionColorsChangeLabel(how, isJapanese)} ${count}`).join(isJapanese ? '、' : ', ')}</dd>
								{/if}
							</dl>
							{#if detailCompositionColors.changes?.length}
								<details class="detail-read-before">
									<summary>{isJapanese ? '配色が変えた文' : 'The lines the colors changed'}</summary>
									<ul class="detail-read-list">
										{#each detailCompositionColors.changes as change, index (index)}
											<li>{change.before ? `${change.before} → ` : ''}{(change.after ?? []).join(' ')}</li>
										{/each}
									</ul>
								</details>
							{/if}
						{/if}
						{#if detailCompositionSentences.length}
							<details class="detail-read-before">
								<summary>{isJapanese ? '文ごとの物' : 'The thing each sentence draws'}</summary>
								<ol class="detail-read-list">
									{#each detailCompositionSentences as sentence, index (index)}
										<li>{isJapanese ? '物' : 'thing'} {detailCompositionThing(sentence.thing)}: {sentence.text ?? ''}</li>
									{/each}
								</ol>
							</details>
						{/if}
					</section>
				{/if}
				<section class="detail-group">
					<h4>{t().provenanceSectionInterpretation}</h4>
					<dl>
						{@render term(t().historyModelInterpretation, t().provenanceHintStage1Model)}<dd>{statusStage1Model}</dd>
						{@render term(isJapanese ? '指示書の言語' : 'Instructions language', t().provenanceHintStage1Lang)}<dd>{displayLanguageName(detailStage1Lang)}</dd>
						{@render term(t().provenanceLabelLangRequested, t().provenanceHintLangRequested)}<dd>{detailRequestedLang ? displayLanguageName(detailRequestedLang) : '-'}</dd>
						{#if interpretFallbackReason}
							{@render term(t().provenanceLabelInterpretFallback, t().provenanceHintInterpretFallback)}<dd>{interpretFallbackReason}</dd>
						{/if}
						<!-- Always shown in three states: an unrecorded value is itself a fact.
						     Hiding it would make older work look as though compose succeeded. -->
						{@render term(t().provenanceLabelComposeFallback, t().provenanceHintComposeFallback)}<dd>{t().composeFallbackRecord(composeFallbackRecord)}{composeFallbackDrawnReason ? ` (${composeFallbackDrawnReason})` : ''}</dd>
						<!-- The process words (P9, 2026-12-06): set only in Settings, so the
						     work's record is the one place they are seen. A picture has none. -->
						{#if !detailImageRecord}
							{#if optionRows.some((row) => row.key === 'placement')}
								{@render term(t().drawDefaultsPlacement, t().provenanceHintPlacement)}<dd data-draw-option="placement">{optionText('placement')}</dd>
							{/if}
							{@render term(t().drawDefaultsKotei, t().provenanceHintKotei)}<dd data-draw-option="kotei">{optionText('kotei')}</dd>
						{/if}
					</dl>
				</section>
				<section class="detail-group">
					<h4>{t().provenanceSectionPerformance}</h4>
					<dl>
						{@render term(t().historyModelCompletion, t().provenanceHintStage2Model)}<dd>{statusStage2Model}</dd>
						{@render term(isJapanese ? '補完の言語' : 'Completion language', t().provenanceHintStage2Lang)}<dd>{displayLanguageName(detailStage2Lang)}</dd>
						{#if detailFocus}{@render term(t().provenanceLabelFocus, t().provenanceHintFocus)}<dd>{detailFocus}</dd>{/if}
						{#if detailVariationAmplitude}
							{@render term(t().provenanceLabelVariation, t().provenanceHintVariation)}<dd>{variationAmplitudeLabel(detailVariationAmplitude)}</dd>
						{/if}
						{#if detailVariationSeed != null}
							{@render term(t().provenanceLabelVariationSeed, t().provenanceHintVariationSeed)}<dd>{detailVariationSeed}</dd>
						{/if}
						{@render term(isJapanese ? '配置 seed' : 'Composition seed', t().provenanceHintCompositionSeed)}<dd>{detailVarySeed ?? t().seedBaseLabel}</dd>
						{@render term(isJapanese ? '描画 seed' : 'Render seed', t().provenanceHintRenderSeed)}<dd>{detailRenderSeed ?? '-'}</dd>
						{@render term(t().provenanceLabelSeedText, t().provenanceHintSeedText)}<dd>{detailSeedText || '-'}</dd>
						{@render term(t().provenanceLabelWild, t().provenanceHintWild)}<dd>{detailWild == null ? t().historyVersionNotRecorded : detailWild ? t().provenanceWildOn : t().provenanceWildOff}</dd>
						<!-- Works drawn before the staffage axis was retired retain their level.
						     New work records none, so only past work in developer mode shows it. -->
						{#if developerMode && statusTenkei}
							<dt><span>{isJapanese ? '添景' : 'Staffage'}</span></dt><dd>{statusTenkei}</dd>
						{/if}
						{@render term(isJapanese ? '色カタログ' : 'Color catalog', t().provenanceHintCatalog)}<dd>{catalogFallback ?? optionText('catalog')}</dd>
						{#if catalogReadingInfo}
							<dt><span>{isJapanese ? '選び方' : 'Selection'}</span></dt><dd>{catalogReadingInfo.method}</dd>
							{#if catalogReadingInfo.text}<dt><span>{isJapanese ? '色の読み' : 'Color reading'}</span></dt><dd><pre class="detail-read-text">{catalogReadingInfo.text}</pre></dd>{/if}
							{#if catalogReadingInfo.dropped}<dt></dt><dd>{catalogReadingInfo.dropped}</dd>{/if}
						{/if}
						{#if detailColorMap.length > 0}
							{@render term(t().provenanceLabelColorMap, t().provenanceHintColorMap)}<dd class="detail-color-map">
								{#each detailColorMap as entry (entry.key)}
									<span class="color-map-entry" title={entry.code}>
										<span class="color-map-chip" style="background: {entry.code}"></span>{colorWordLabel(entry.key, isJapanese)}
									</span>
								{/each}
							</dd>
						{/if}
						{@render term(isJapanese ? 'キャンバス' : 'Canvas', t().provenanceHintCanvas)}<dd>{optionText('canvas_aspect')}</dd>
						{@render term(t().provenanceLabelCanvasRatio, t().provenanceHintCanvasRatio)}<dd>{detailCanvasRatio == null ? '-' : detailCanvasRatio.toFixed(3)}</dd>
						{@render term(isJapanese ? 'SVG サイズ' : 'SVG size', t().provenanceHintSvgSize)}<dd>{formatByteSize(detailSvgBytes)}</dd>
						{@render term(isJapanese ? 'SVG オブジェクト数' : 'SVG objects', t().provenanceHintSvgObjects)}<dd>{detailSvgWeight ? groupDigits(detailSvgWeight.objects) : '-'}</dd>
						{@render term(isJapanese ? 'SVG 点数' : 'SVG points', t().provenanceHintSvgPoints)}<dd>{detailSvgWeight ? groupDigits(detailSvgWeight.points) : '-'}</dd>
					</dl>
				</section>
				<section class="detail-group">
					<h4>{t().provenanceSectionIdentity}</h4>
					<dl>
						{@render term(t().provenanceLabelWorkId, t().provenanceHintWorkId)}<dd class="detail-copy-row"><code>{workId ?? (hasSketchDetails ? t().provenanceWorkNotSaved : '-')}</code><button type="button" disabled={!workId} onclick={copyWorkId} aria-label={`${t().provenanceLabelWorkId}: ${t().promptCopy}`}>{workId ? copies.label(workId, t().promptCopy) : t().promptCopy}</button></dd>
						{@render term(detailRenderHashLabel, t().provenanceHintRenderHash)}<dd class="detail-copy-row"><code>{detailRenderHash || '-'}</code><button type="button" disabled={!statusHashLabel} onclick={onCopyStatusHash}>{copies.label('hash', t().promptCopy)}</button></dd>
						{@render term(detailDescriptionHashLabel, t().provenanceHintDescriptionHash)}<dd><code>{detailDescriptionHash || '-'}</code></dd>
						{@render term(t().provenanceLabelDdlSpec, t().provenanceHintDdlSpec)}<dd>{detailDdlVersion || t().historyVersionNotRecorded}</dd>
						{@render term(t().provenanceLabelTransformLayer, t().provenanceHintTransformLayer)}<dd>{detailDdlEngineVersion || t().historyVersionNotRecorded}</dd>
						{@render term(t().provenanceLabelScoreVersion, t().provenanceHintScoreVersion)}<dd>{detailScoreVersion}</dd>
						{@render term(t().provenanceLabelRenderEngine, t().provenanceHintRenderEngine)}<dd>{detailEngineVersion || '-'}</dd>
						{@render term(t().appInfoBuildLabel, t().provenanceHintBuild)}<dd>{detailBuild || '-'}</dd>
					</dl>
				</section>
				{#if hasOriginDetails}
					<section class="detail-group">
						<h4>{t().provenanceSectionOrigin}</h4>
						<dl>
							{#if statusGeneration != null}
								{@render term(t().provenanceLabelGeneration, t().provenanceHintGeneration)}<dd>{statusGeneration}</dd>
							{/if}
							{@render term(t().provenanceLabelDerivation, t().provenanceHintDerivation)}<dd title={derivationWhole(detailDerivationKind, detailDerivationMetadata, isJapanese)}>{derivationText(detailDerivationKind, detailDerivationMetadata, isJapanese)}</dd>
							{#if detailBatchRunId}
								{@render term(t().provenanceLabelBatchRun, t().provenanceHintBatchRun)}<dd><code>{detailBatchRunId}</code></dd>
							{/if}
							{#if detailBatchLine != null}
								{@render term(t().provenanceLabelBatchLine, t().provenanceHintBatchLine)}<dd>{detailBatchLine}</dd>
							{/if}
						</dl>
					</section>
				{/if}
				<section class="detail-group">
					<h4>{t().provenanceSectionRun}</h4>
					<dl>
						{@render term(isJapanese ? '作成日' : 'Created', t().provenanceHintCreated)}<dd>{currentRenderedAt ?? '-'}</dd>
						{@render term(isJapanese ? '処理時間' : 'Elapsed', t().provenanceHintElapsed)}<dd>{detailElapsedMs == null ? '-' : detailElapsedMs <= 0 ? t().provenanceElapsedNotRecorded : (detailElapsedMs / 1000).toFixed(1) + 's'}</dd>
						{@render term(isJapanese ? 'トークン 入力 / 出力' : 'Tokens in / out', t().provenanceHintTokens)}<dd>{detailTokensIn == null ? '-' : groupDigits(detailTokensIn)} / {detailTokensOut == null ? '-' : groupDigits(detailTokensOut)}</dd>
						{#each detailTokenStages as row (row.stage)}
							<dt class="token-stage">{tokenStageLabel(row.stage, t())}</dt><dd>{tokenCount(row.usage.input_tokens)} / {tokenCount(row.usage.output_tokens)}<span class="token-sends">{inParens(t().provenanceTokenSends(row.usage.sends, row.usage.unreported_sends))}</span>{#if row.usage.thinking_sent?.length}<span class="token-sends"> · {t().provenanceThinkingSent}: </span><span class="token-thinking">{row.usage.thinking_sent.join(', ')}</span>{/if}</dd>
						{/each}
						{#if detailOutputLimits.length > 0}
							{@render term(t().provenanceLabelOutputLimit, t().provenanceHintOutputLimit)}<dd>{detailOutputLimits.map((row) => t().provenanceOutputLimit(tokenStageLabel(row.stage, t()), row.cuts, row.reduced)).join(isJapanese ? '。' : '; ')}</dd>
						{/if}
						{@render term(t().provenanceLabelUiLang, t().provenanceHintUiLang)}<dd>{detailUiLang ? displayLanguageName(detailUiLang) : '-'}</dd>
					</dl>
				</section>
			</div>
		{:else}
			<OutputTabsContent
				bind:scrollEl={tabsScrollEl}
				outputTab={tab}
				{stage1PromptText}
				{systemPrompts}
				imageWork={!!detailImageRecord}
				catalogChosen={!detailImageRecord && (statusHistoryItem?.catalog_mode ?? result?.catalog_mode) === 'auto'}
				{ddl}
				{copies}
				{scoreJsonText}
				{scoreJsonLines}
				{scoreJsonSeparatorLine}
				{onCopyPromptText}
			/>
		{/if}
	</div>
</aside>

<style>
	/* Open and close like the saijiki drawer: reveal from the right edge over the
	   same 0.25s and curve while the content stands still.

	   Saijiki animates a wrapper around a fixed 460px inner box. This drawer is
	   responsive -- min(760px, 100% - 72px) -- so an inner percentage resolves
	   against the wrapper while it is changing and leaves a gap. Clipping reveals
	   the responsive box itself without a second box or content reflow. */
	.generation-info {
		position: absolute;
		z-index: 90;
		top: 41px;
		right: 0;
		bottom: 49px;
		box-sizing: border-box;
		width: min(760px, calc(100% - 72px));
		display: flex;
		flex-direction: column;
		background: var(--bg);
		border-left: 1px solid var(--border2);
		box-shadow: -14px 0 34px rgba(0, 0, 0, .18);
		clip-path: inset(0 0 0 100%);
		pointer-events: none;
		transition: clip-path 0.25s cubic-bezier(0.4, 0, 0.2, 1);
	}
	.generation-info.open { clip-path: inset(0 0 0 0); pointer-events: all; }
	/* Over the lineage map the drawer starts below the map's close button: the
	   map is inset 14px and its round close button stands 12px into it, 34px
	   tall, so the button ends 60px from the top of the window; 12px more of
	   gap puts the drawer's top at 72px. The right panel starts at the window's
	   top, so this top is measured from there; anywhere else the drawer keeps
	   its 41px under the tab row. */
	.generation-info.above-overview { z-index: 1302; top: 72px; }
	.generation-info-head { height: 44px; flex: 0 0 auto; display: flex; align-items: center; justify-content: space-between; padding: 0 12px 0 16px; border-bottom: 1px solid var(--border); }
	.generation-info-head strong { font-size: var(--ui-font-size-13); font-weight: 600; }
	.generation-info-tabs { flex: 0 0 auto; display: flex; padding: 0 12px; border-bottom: 1px solid var(--border); }
	.generation-info-tabs button { padding: 9px 14px 8px; border: 0; border-bottom: 2px solid transparent; background: transparent; color: var(--fg2); font: inherit; font-size: var(--ui-font-size-12); cursor: pointer; }
	.generation-info-tabs button.active { border-bottom-color: var(--fg); color: var(--fg); font-weight: 600; }
	.generation-info-content { min-height: 0; flex: 1; display: flex; padding: 10px; overflow: hidden; }
	.generation-details { width: 100%; overflow: auto; padding: 8px 10px; }
	.detail-group + .detail-group { margin-top: 16px; padding-top: 12px; border-top: 1px solid var(--border); }
	.detail-group h4 { margin: 0 0 8px; color: var(--fg2); font-size: var(--ui-font-size-11); font-weight: 600; letter-spacing: .04em; }
	.generation-details dl { display: grid; grid-template-columns: minmax(120px, auto) minmax(0, 1fr); gap: 10px 16px; margin: 0; font-size: var(--ui-font-size-12); }
	.generation-details dt { min-width: 0; color: var(--fg3); }
	.generation-details dt :global(.tooltip-wrap) { max-width: 100%; }
	/* A stage's row sits under the work's total. */
	.generation-details dt.token-stage { padding-left: 1em; }
	.generation-details .token-sends { color: var(--fg3); }
	.generation-details .token-thinking { color: var(--fg); }
	.detail-note { margin: 0; white-space: pre-wrap; font-size: var(--ui-font-size-12); }
	.detail-read-text, .detail-read-before pre { margin: 6px 0 0; white-space: pre-wrap; font-size: var(--ui-font-size-12); }
	.detail-read-list { margin: 4px 0 0; padding-left: 1.4em; font-size: var(--ui-font-size-12); }
	.detail-read-before { margin-top: 6px; font-size: var(--ui-font-size-12); }
	.detail-group textarea { display: block; box-sizing: border-box; width: 100%; min-height: 72px; resize: vertical; padding: 8px; border: 1px solid var(--border2); border-radius: var(--r); background: var(--panel); color: var(--fg); font: inherit; font-size: var(--ui-font-size-12); }
	.detail-note-actions { display: flex; align-items: center; justify-content: flex-end; gap: 8px; margin-top: 6px; }
	.detail-note-actions button { flex: 0 0 auto; padding: var(--btn-sm-padding); border: 1px solid var(--border2); border-radius: var(--btn-sm-radius); background: var(--panel); color: var(--fg); font: inherit; font-size: var(--btn-sm-font-size); cursor: pointer; }
	.detail-note-actions button:hover:not(:disabled) { background: var(--bg2); }
	.detail-note-actions button:disabled { opacity: .45; cursor: default; }
	.detail-note-error { color: var(--danger); font-size: var(--ui-font-size-12); }
	/* The recorded color words are displayed as chip-and-word pairs, so each chip
	   travels with its label instead of reading as an unrelated run of swatches. */
	.detail-color-map { display: flex; flex-wrap: wrap; gap: 4px 10px; }
	.color-map-entry { display: inline-flex; align-items: center; gap: 4px; }
	.color-map-chip { width: 11px; height: 11px; border-radius: 2px; border: 1px solid var(--border2); flex-shrink: 0; }
	.generation-details dd { min-width: 0; margin: 0; color: var(--fg); overflow-wrap: anywhere; }
	.generation-details code { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: var(--ui-font-size-11); }
	.detail-copy-row { display: flex; align-items: flex-start; gap: 8px; }
	.detail-copy-row code { min-width: 0; flex: 1; }
	.detail-copy-row button { flex: 0 0 auto; border: 1px solid var(--border2); border-radius: 5px; padding: 3px 7px; background: var(--panel); color: var(--fg2); font: inherit; font-size: var(--ui-font-size-10); cursor: pointer; }

	@media (max-width: 720px) {
		.generation-info { top: 68px; }
	}
</style>
