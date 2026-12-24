<script lang="ts">
	import type { CopyOutcome } from '$lib/copy-outcome.svelte';
	import { t } from '$lib/i18n/index.svelte';
	import type { PromptStage, SentSystemPrompt, SystemPromptsState } from '$lib/features/canvas/system-prompts';
	import { highlightJsonLine, shownScoreJsonLineCount } from '$lib/features/canvas/score-json';
	import { scoreJsonSettings } from '$lib/features/canvas/score-json-settings.svelte';

	type CopyKind = 'sketch' | 'stage1' | 'composition' | 'laws' | 'colors' | 'reading' | 'stage2' | 'score';
	type Props = {
		outputTab: 'prompts' | 'score';
		/** The pane that scrolls in whichever tab is showing. The drawer that
		    holds this reads it to put the reader back where they closed it. */
		scrollEl?: HTMLElement | null;
		stage1PromptText: string;
		/** The system prompts this work sent, as its execution kept them. */
		systemPrompts?: SystemPromptsState;
		/** A work written from a picture: its three requests are shown even when unrecorded. */
		imageWork?: boolean;
		/** A work whose description chose its color catalog: the choice is shown even when unrecorded. */
		catalogChosen?: boolean;
		ddl: string | null;
		copies: CopyOutcome;
		scoreJsonText: string;
		scoreJsonLines: string[];
		scoreJsonSeparatorLine: number | null;
		onCopyPromptText: (kind: CopyKind, text: string | null | undefined) => void | Promise<void>;
	};

	let {
		outputTab,
		scrollEl = $bindable(null),
		stage1PromptText,
		systemPrompts = { state: 'not_recorded' },
		imageWork = false,
		catalogChosen = false,
		ddl,
		copies,
		scoreJsonText,
		scoreJsonLines,
		scoreJsonSeparatorLine,
		onCopyPromptText,
	}: Props = $props();

	// Only the lines shown are colored and built (11-28 review E4). "Show all"
	// holds for the JSON it was pressed on; another work starts at the limit.
	let shownAllFor = $state<string | null>(null);
	const scoreJsonShownCount = $derived(
		shownScoreJsonLineCount(scoreJsonLines.length, scoreJsonSettings.lineLimit, shownAllFor === scoreJsonText)
	);
	const scoreJsonHighlightedLines = $derived(scoreJsonLines.slice(0, scoreJsonShownCount).map(highlightJsonLine));
	const scoreJsonHiddenCount = $derived(scoreJsonLines.length - scoreJsonShownCount);

	let sketchSystemExpanded = $state(false);
	let titleSystemExpanded = $state(false);
	const titleSystem = $derived(systemPrompts.state === 'recorded' ? systemPrompts.title : null);
	let stage1SystemExpanded = $state(false);
	let compositionSystemExpanded = $state(false);
	let lawsSystemExpanded = $state(false);
	let colorsSystemExpanded = $state(false);
	let stage2SystemExpanded = $state(false);
	const sketchSystem = $derived(systemPrompts.state === 'recorded' ? systemPrompts.sketch : null);
	const stage1System = $derived(systemPrompts.state === 'recorded' ? systemPrompts.stage1 : null);
	const compositionSystem = $derived(systemPrompts.state === 'recorded' ? systemPrompts.composition : null);
	const lawsSystem = $derived(systemPrompts.state === 'recorded' ? systemPrompts.laws : null);
	const colorsSystem = $derived(systemPrompts.state === 'recorded' ? systemPrompts.colors : null);
	let placementExpanded = $state(false);
	const placementSystem = $derived(systemPrompts.state === 'recorded' ? systemPrompts.placement : null);
	const stage2System = $derived(systemPrompts.state === 'recorded' ? systemPrompts.stage2 : null);
	// Read and draw's three requests (SPEC 12.6.7), shown only for a work that sent any.
	let readingSystemExpanded = $state(false);
	let descriptionDdlSystemExpanded = $state(false);
	let descriptionReviewSystemExpanded = $state(false);
	const readingSystem = $derived(systemPrompts.state === 'recorded' ? systemPrompts.reading : null);
	// The composition and laws, between the reading and the writing (2026-10-26).
	let descriptionCompositionSystemExpanded = $state(false);
	const descriptionCompositionSystem = $derived(systemPrompts.state === 'recorded' ? systemPrompts.description_composition : null);
	const descriptionDdlSystem = $derived(systemPrompts.state === 'recorded' ? systemPrompts.description_ddl : null);
	const descriptionReviewSystem = $derived(systemPrompts.state === 'recorded' ? systemPrompts.description_review : null);
	const readAndDrawSent = $derived(!!(readingSystem || descriptionDdlSystem || descriptionReviewSystem));
	// The color catalog chosen from the description, and a work from a picture's
	// three requests (SPEC 12.6.6), recorded since 2026-10-26.
	let catalogSystemExpanded = $state(false);
	let catalogReadingSystemExpanded = $state(false);
	let imageCatalogSystemExpanded = $state(false);
	let imageDdlSystemExpanded = $state(false);
	let imageReviewSystemExpanded = $state(false);
	const catalogSystem = $derived(systemPrompts.state === 'recorded' ? systemPrompts.catalog : null);
	const catalogReadingSystem = $derived(systemPrompts.state === 'recorded' ? systemPrompts.catalog_reading : null);
	const imageCatalogSystem = $derived(systemPrompts.state === 'recorded' ? systemPrompts.image_catalog : null);
	const imageDdlSystem = $derived(systemPrompts.state === 'recorded' ? systemPrompts.image_ddl : null);
	const imageReviewSystem = $derived(systemPrompts.state === 'recorded' ? systemPrompts.image_review : null);
	const imageSent = $derived(imageWork || !!(imageCatalogSystem || imageDdlSystem || imageReviewSystem));
	// Said in place of a stage's system prompt when there is none to show: a
	// stage the execution kept called no model; one it did not keep was drawn
	// before its record began.
	const systemPromptNote = (stage: PromptStage) =>
		systemPrompts.state === 'loading'
			? t().promptLoading
			: systemPrompts.state === 'recorded'
				? systemPrompts.stages.includes(stage)
					? t().promptSystemNotSent
					: t().promptSystemNotRecorded
				: systemPrompts.state === 'not_recorded'
					? t().promptSystemNotRecorded
					: t().promptSystemUnavailable;
</script>

<!-- The shared core's prompt digest, as the execution kept it: the provenance the
     retired per-work Stage 1/2 digests used to carry. -->
{#snippet promptDigest(sent: SentSystemPrompt)}
	{#if sent.prompt_digest}
		<p class="prompt-digest" title={t().promptDigestHint}>{t().promptDigestLabel}: <code>{sent.prompt_digest}</code></p>
	{/if}
{/snippet}

<!-- The sketch, the composition reading, the laws stage and the color stage: what each was given, then its system prompt. -->
{#snippet sentStage(
	kind: 'placement' | 'catalog_reading' | 'catalog' | 'title' | 'image_catalog' | 'image_ddl' | 'image_review' | 'sketch' | 'composition' | 'laws' | 'colors' | 'reading' | 'description_composition' | 'description_ddl' | 'description_review',
	inputLabel: string,
	systemLabel: string,
	sent: SentSystemPrompt | null,
	expanded: boolean,
	toggle: () => void
)}
	{#if sent?.message}
		<div class="prompt-head">
			<p class="prompt-label">{inputLabel}</p>
			{#if copies.failed === kind}<span class="prompt-copy-failed" role="status">{t().promptCopyFailed}</span>{/if}
			<button
				class="prompt-copy-btn"
				class:copied={copies.done === kind}
				type="button"
				title={copies.label(kind, t().promptCopy)}
				aria-label={copies.label(kind, t().promptCopy)}
				onclick={() => onCopyPromptText(kind as CopyKind, sent.message)}
			>
				<svg viewBox="0 0 24 24" aria-hidden="true">
					<rect x="9" y="9" width="10" height="10" rx="2"></rect>
					<path d="M5 15V7a2 2 0 0 1 2-2h8"></path>
				</svg>
			</button>
		</div>
		<textarea class="prompt-textarea prompt-user" class:sketch-user={kind === 'sketch'} readonly value={sent.message}></textarea>
	{/if}
	<div class="prompt-collapsible-head">
		<p class="prompt-label">{systemLabel}</p>
		{#if sent}
			<button class="ghost-btn" type="button" onclick={toggle}>{expanded ? t().promptCollapse : t().promptExpand}</button>
		{/if}
	</div>
	{#if sent}
		<div class="prompt-collapse" class:expanded>
			<textarea class="prompt-textarea prompt-system" readonly value={sent.system}></textarea>
			{#if !expanded}<div class="prompt-fade"></div>{/if}
		</div>
		{@render promptDigest(sent)}
	{:else}
		<p class="prompt-note">{systemPromptNote(kind)}</p>
	{/if}
{/snippet}

{#if outputTab === 'prompts'}
	<div class="prompt-section" bind:this={scrollEl}>
		{#if catalogReadingSystem || (catalogChosen && systemPrompts.state === 'recorded' && systemPrompts.stages.includes('catalog_reading'))}
			{@render sentStage('catalog_reading', t().promptCatalogReadingInput, t().promptCatalogReadingSystem, catalogReadingSystem, catalogReadingSystemExpanded, () => (catalogReadingSystemExpanded = !catalogReadingSystemExpanded))}
		{/if}
		{#if catalogChosen || catalogSystem}
			{@render sentStage('catalog', t().promptCatalogInput, t().promptCatalogSystem, catalogSystem, catalogSystemExpanded, () => (catalogSystemExpanded = !catalogSystemExpanded))}
		{/if}
		{#if imageSent}
			{@render sentStage('image_catalog', t().promptImageCatalogInput, t().promptImageCatalogSystem, imageCatalogSystem, imageCatalogSystemExpanded, () => (imageCatalogSystemExpanded = !imageCatalogSystemExpanded))}
			{@render sentStage('image_ddl', t().promptImageDdlInput, t().promptImageDdlSystem, imageDdlSystem, imageDdlSystemExpanded, () => (imageDdlSystemExpanded = !imageDdlSystemExpanded))}
			{@render sentStage('image_review', t().promptImageReviewInput, t().promptImageReviewSystem, imageReviewSystem, imageReviewSystemExpanded, () => (imageReviewSystemExpanded = !imageReviewSystemExpanded))}
		{/if}
		{#if placementSystem}
			{@render sentStage('placement', t().promptPlacementInput, t().promptPlacementSystem, placementSystem, placementExpanded, () => (placementExpanded = !placementExpanded))}
		{/if}
		{@render sentStage('title', t().promptTitleInput, t().promptTitleSystem, titleSystem, titleSystemExpanded, () => (titleSystemExpanded = !titleSystemExpanded))}
		{@render sentStage('sketch', t().promptSketchInput, t().promptSketchSystem, sketchSystem, sketchSystemExpanded, () => (sketchSystemExpanded = !sketchSystemExpanded))}
		{#if readAndDrawSent}
			{@render sentStage('reading', t().promptReadingInput, t().promptReadingSystem, readingSystem, readingSystemExpanded, () => (readingSystemExpanded = !readingSystemExpanded))}
			{#if descriptionCompositionSystem}
				{@render sentStage('description_composition', t().promptDescriptionCompositionInput, t().promptDescriptionCompositionSystem, descriptionCompositionSystem, descriptionCompositionSystemExpanded, () => (descriptionCompositionSystemExpanded = !descriptionCompositionSystemExpanded))}
			{/if}
			{@render sentStage('description_ddl', t().promptDescriptionDdlInput, t().promptDescriptionDdlSystem, descriptionDdlSystem, descriptionDdlSystemExpanded, () => (descriptionDdlSystemExpanded = !descriptionDdlSystemExpanded))}
			{@render sentStage('description_review', t().promptDescriptionReviewInput, t().promptDescriptionReviewSystem, descriptionReviewSystem, descriptionReviewSystemExpanded, () => (descriptionReviewSystemExpanded = !descriptionReviewSystemExpanded))}
		{/if}
		<div class="prompt-head">
			<p class="prompt-label">{t().promptStage1Input}</p>
			{#if copies.failed === 'stage1'}<span class="prompt-copy-failed" role="status">{t().promptCopyFailed}</span>{/if}
			<button
				class="prompt-copy-btn"
				class:copied={copies.done === 'stage1'}
				type="button"
				title={copies.label('stage1', t().promptCopy)}
				aria-label={copies.label('stage1', t().promptCopy)}
				onclick={() => onCopyPromptText('stage1', stage1PromptText)}
			>
				<svg viewBox="0 0 24 24" aria-hidden="true">
					<rect x="9" y="9" width="10" height="10" rx="2"></rect>
					<path d="M5 15V7a2 2 0 0 1 2-2h8"></path>
				</svg>
			</button>
		</div>
		<textarea class="prompt-textarea prompt-user stage1-user" readonly value={stage1PromptText}></textarea>
		<div class="prompt-collapsible-head">
			<p class="prompt-label">{t().promptStage1System}</p>
			{#if stage1System}
				<button class="ghost-btn" type="button" onclick={() => (stage1SystemExpanded = !stage1SystemExpanded)}>{stage1SystemExpanded ? t().promptCollapse : t().promptExpand}</button>
			{/if}
		</div>
		{#if stage1System}
			<div class="prompt-collapse" class:expanded={stage1SystemExpanded}>
				<textarea class="prompt-textarea prompt-system" readonly value={stage1System.system}></textarea>
				{#if !stage1SystemExpanded}<div class="prompt-fade"></div>{/if}
			</div>
			{@render promptDigest(stage1System)}
		{:else}
			<p class="prompt-note">{systemPromptNote('stage1')}</p>
		{/if}
		{@render sentStage('composition', t().promptCompositionInput, t().promptCompositionSystem, compositionSystem, compositionSystemExpanded, () => (compositionSystemExpanded = !compositionSystemExpanded))}
		{@render sentStage('laws', t().promptLawsInput, t().promptLawsSystem, lawsSystem, lawsSystemExpanded, () => (lawsSystemExpanded = !lawsSystemExpanded))}
		{@render sentStage('colors', t().promptColorsInput, t().promptColorsSystem, colorsSystem, colorsSystemExpanded, () => (colorsSystemExpanded = !colorsSystemExpanded))}
		{#if ddl}
			<div class="prompt-head">
				<p class="prompt-label">{t().promptStage2Input}</p>
				{#if copies.failed === 'stage2'}<span class="prompt-copy-failed" role="status">{t().promptCopyFailed}</span>{/if}
				<button
					class="prompt-copy-btn"
					class:copied={copies.done === 'stage2'}
					type="button"
					title={copies.label('stage2', t().promptCopy)}
					aria-label={copies.label('stage2', t().promptCopy)}
					onclick={() => onCopyPromptText('stage2', ddl)}
				>
					<svg viewBox="0 0 24 24" aria-hidden="true">
						<rect x="9" y="9" width="10" height="10" rx="2"></rect>
						<path d="M5 15V7a2 2 0 0 1 2-2h8"></path>
					</svg>
				</button>
			</div>
			<textarea class="prompt-textarea prompt-user" readonly value={ddl}></textarea>
		{/if}
		<div class="prompt-collapsible-head">
			<p class="prompt-label">{t().promptStage2System}</p>
			{#if stage2System}
				<button class="ghost-btn" type="button" onclick={() => (stage2SystemExpanded = !stage2SystemExpanded)}>{stage2SystemExpanded ? t().promptCollapse : t().promptExpand}</button>
			{/if}
		</div>
		{#if stage2System}
			<div class="prompt-collapse" class:expanded={stage2SystemExpanded}>
				<textarea class="prompt-textarea prompt-system stage2-system" readonly value={stage2System.system}></textarea>
				{#if !stage2SystemExpanded}<div class="prompt-fade"></div>{/if}
			</div>
			{@render promptDigest(stage2System)}
		{:else}
			<p class="prompt-note">{systemPromptNote('stage2')}</p>
		{/if}
	</div>
{/if}

{#if outputTab === 'score'}
	<div class="score-shell">
		<div class="score-toolbar">
			{#if copies.failed === 'score'}<span class="prompt-copy-failed" role="status">{t().promptCopyFailed}</span>{/if}
			<button
				class="prompt-copy-btn score-copy-btn"
				class:copied={copies.done === 'score'}
				type="button"
				title={copies.label('score', t().promptCopy)}
				aria-label={copies.label('score', t().promptCopy)}
				onclick={() => onCopyPromptText('score', scoreJsonText)}
			>
				<svg viewBox="0 0 24 24" aria-hidden="true">
					<rect x="9" y="9" width="10" height="10" rx="2"></rect>
					<path d="M5 15V7a2 2 0 0 1 2-2h8"></path>
				</svg>
			</button>
		</div>
		<div class="score-view" bind:this={scrollEl}>
			<div class="score-line-nums" aria-hidden="true">
				{#each scoreJsonHighlightedLines as _, i (i)}
					<div class="score-line-num" class:section-start={scoreJsonSeparatorLine === i}>{i + 1}</div>
				{/each}
			</div>
			<div class="score-pre">
				{#each scoreJsonHighlightedLines as line, i (i)}
					<span class="score-code-line" class:section-start={scoreJsonSeparatorLine === i}>{@html line || '&nbsp;'}</span>
				{/each}
				{#if scoreJsonHiddenCount > 0}
					<button type="button" class="score-show-rest" onclick={() => (shownAllFor = scoreJsonText)}>
						{t().scoreJsonShowRest(scoreJsonHiddenCount)}
					</button>
				{/if}
			</div>
		</div>
	</div>
{/if}

<style>
	.prompt-section {
		flex: 1;
		display: flex;
		flex-direction: column;
		gap: 4px;
		overflow-y: auto;
		padding: 12px;
		width: 100%;
		align-self: stretch;
		min-height: 0;
	}
	.prompt-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
		margin-top: 8px;
	}
	.prompt-head .prompt-label { margin: 0; }
	.prompt-label { margin: 8px 0 3px; font-size: var(--ui-font-size-11); font-weight: 600; color: var(--fg2); }
	.prompt-copy-btn {
		width: 24px;
		height: 24px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex: 0 0 auto;
		border: 1px solid transparent;
		border-radius: 4px;
		background: transparent;
		color: var(--fg3);
		cursor: pointer;
	}
	.prompt-copy-btn:hover {
		border-color: var(--border);
		background: var(--bg2);
		color: var(--fg);
	}
	.prompt-copy-failed { margin-left: auto; font-size: var(--ui-font-size-11); color: var(--danger, #9b3d32); }
	.prompt-copy-btn.copied {
		color: #2f6f45;
		background: rgba(47, 111, 69, 0.08);
	}
	:global(html[data-theme='dark']) .prompt-copy-btn.copied {
		color: #86d8a4;
		background: rgba(47, 111, 69, 0.28);
	}
	.prompt-copy-btn svg {
		width: 15px;
		height: 15px;
		fill: none;
		stroke: currentColor;
		stroke-width: 1.8;
		stroke-linecap: round;
		stroke-linejoin: round;
	}
	.prompt-textarea {
		width: 100%;
		background: var(--bg2);
		padding: 8px 10px;
		border-radius: var(--r);
		border: 1px solid var(--border);
		overflow: auto;
		white-space: pre-wrap;
		word-break: break-word;
		font-size: var(--ui-font-size-11);
		line-height: 1.5;
		margin: 0;
		font-family: inherit;
		color: var(--fg);
		resize: vertical;
	}
	.prompt-user { min-height: 120px; }
	.stage1-user,
	.sketch-user { min-height: 60px; height: 60px; }
	.prompt-collapsible-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		margin-top: 8px;
	}
	.prompt-collapsible-head .prompt-label { margin: 0; }
	.prompt-system { min-height: 120px; height: 220px; }
	.stage2-system { min-height: 60px; height: 110px; }
	.prompt-collapse {
		position: relative;
		max-height: 80px;
		overflow: hidden;
	}
	.prompt-collapse.expanded {
		max-height: none;
		overflow: visible;
	}
	.prompt-collapse:not(.expanded) .prompt-system {
		height: 120px;
		resize: none;
	}
	.prompt-collapse:not(.expanded) .stage2-system { min-height: 60px; height: 60px; }
	.prompt-fade {
		position: absolute;
		left: 0;
		right: 0;
		bottom: 0;
		height: 32px;
		background: linear-gradient(transparent, var(--bg));
		pointer-events: none;
	}
	.prompt-note { margin: 2px 0 0; font-size: var(--ui-font-size-11); color: var(--fg3); }
	.prompt-digest { margin: 4px 0 0; font-size: var(--ui-font-size-11); color: var(--fg3); overflow-wrap: anywhere; }
	.prompt-digest code { color: var(--fg2); }
	.score-shell {
		position: relative;
		width: 100%;
		height: 100%;
		min-height: 0;
		align-self: stretch;
		display: flex;
		flex-direction: column;
		background: var(--panel);
		border: 1px solid var(--border);
		border-radius: var(--r);
		overflow: hidden;
	}
	.score-toolbar {
		display: flex;
		justify-content: flex-end;
		padding: 6px 8px;
		border-bottom: 1px solid var(--border);
		background: var(--bg2);
	}
	.score-copy-btn {
		color: var(--fg2);
		background: var(--panel);
		border-color: var(--border);
	}
	.score-copy-btn.copied {
		color: #2f6f45;
		background: rgba(47, 111, 69, 0.10);
	}
	:global(html[data-theme='dark']) .score-copy-btn.copied {
		color: #86d8a4;
		background: rgba(47, 111, 69, 0.28);
	}
	.score-view {
		display: flex;
		width: 100%;
		flex: 1;
		min-height: 0;
		align-self: stretch;
		background: var(--panel);
		overflow: auto;
		font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, "Liberation Mono", monospace;
		font-size: var(--ui-font-size-12);
		line-height: 1.5;
	}
	.score-line-nums {
		flex-shrink: 0;
		min-width: 42px;
		min-height: 100%;
		height: max-content;
		padding: 12px 8px;
		border-right: 1px solid var(--border);
		background: var(--bg2);
		color: var(--fg3);
		text-align: right;
		user-select: none;
		font-variant-numeric: tabular-nums;
	}
	.score-line-num,
	.score-code-line {
		min-height: 18px;
	}
	.score-line-num.section-start,
	.score-code-line.section-start {
		border-top: 1px solid var(--border2);
		margin-top: 6px;
		padding-top: 6px;
	}
	.score-pre {
		background: var(--panel);
		padding: 12px;
		overflow: visible;
		font-size: inherit;
		line-height: inherit;
		white-space: nowrap;
		word-break: normal;
		width: 100%;
		min-height: 100%;
		height: max-content;
		margin: 0;
		font-family: inherit;
		align-self: flex-start;
		color: var(--fg);
	}
	.score-code-line {
		display: block;
		white-space: pre;
	}
	.score-show-rest {
		margin-top: 8px;
		padding: 4px 10px;
		border: 1px solid var(--border2);
		border-radius: 6px;
		background: var(--bg2);
		color: var(--fg);
		font: inherit;
		cursor: pointer;
	}
	.score-show-rest:hover {
		background: var(--panel);
	}
	.score-pre :global(.json-key) { color: #5b3f99; font-weight: 600; }
	.score-pre :global(.json-string) { color: #0f6b2f; }
	.score-pre :global(.json-number) { color: #075ca8; }
	.score-pre :global(.json-bool) { color: #9a3f05; font-weight: 600; }
	.score-pre :global(.json-null) { color: #5e6672; font-style: italic; }
	:global(html[data-theme='dark']) .score-pre :global(.json-key) { color: #d6c5ff; }
	:global(html[data-theme='dark']) .score-pre :global(.json-string) { color: #8ce99a; }
	:global(html[data-theme='dark']) .score-pre :global(.json-number) { color: #91caff; }
	:global(html[data-theme='dark']) .score-pre :global(.json-bool) { color: #ffc078; }
	:global(html[data-theme='dark']) .score-pre :global(.json-null) { color: #b8c0cc; }
	:global(html[data-theme='dark']) .score-copy-btn.copied {
		color: #8ce99a;
		background: rgba(140, 233, 154, 0.12);
	}
</style>
