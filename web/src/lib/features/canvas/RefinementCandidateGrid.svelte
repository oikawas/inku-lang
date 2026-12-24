<script module lang="ts">
	import type { CompositionSummary } from '$lib/features/composition-record/record';

	/** The work being refined, set beside a pressed option (2026-11-13). */
	export type RefinementTarget = {
		artworkUrl: string | null;
		aspectWidth: number;
		aspectHeight: number;
		/** Its composition record's summary; null where the refinement does not read the description again. */
		composition: CompositionSummary | null;
	};
</script>

<script lang="ts">
	import { t } from '$lib/i18n/index.svelte';
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import Tooltip from '$lib/components/Tooltip.svelte';
	import { svgImage } from '$lib/svgImage';
	import type { RefinementSession } from '$lib/features/canvas/refinement-session.svelte';
	import CompositionChips from '$lib/features/composition-record/CompositionChips.svelte';
	import { candidateComposition } from '$lib/features/composition-record/record';
	import { candidateSeedLine } from './candidate-seeds';
	import { recompositionLines } from './recomposition';

	type Props = {
		isJapanese: boolean;
		refinementSession: RefinementSession;
		/** Save the chosen options, then leave; the rest are dropped. */
		onSaveAndClose: () => void | Promise<void>;
		/** Drop every unsaved option, then leave. */
		onDiscardAndClose: () => void | Promise<void>;
		/** The widest the grid goes; the color change shows a dozen options. */
		maxColumns?: number;
		/** Empty grid text. Pass null when the status already explains the empty grid. */
		placeholder?: string | null;
		target?: RefinementTarget | null;
	};

	let { isJapanese, refinementSession, onSaveAndClose, onDiscardAndClose, maxColumns = 2, placeholder, target = null }: Props = $props();
	// The pressed option sits beside the target, the same size, instead of alone.
	const pressed = $derived(refinementSession.previewId
		? refinementSession.candidates.find((candidate) => candidate.id === refinementSession.previewId) ?? null
		: null);
	const comparing = $derived(!!pressed && !!target);
	// Only the refinements that read the description again name each option's
	// composition; the others keep the parent's record, so every card would
	// repeat the target's.
	const named = $derived(!!target?.composition);
	const unnamed: CompositionSummary = { state: 'none', thesis: null, form: null, mainLaw: null, reason: null };
	const pressedIndex = $derived(pressed ? refinementSession.candidates.indexOf(pressed) : -1);

	function step(by: -1 | 1): void {
		const next = refinementSession.candidates[pressedIndex + by];
		if (next) refinementSession.preview(next.id);
	}

	// The arrows go through the options while one is compared. The key stops
	// here, at the ends too, so the picture strip and the canvas behind stay put.
	function stepByKey(event: KeyboardEvent): void {
		if (!comparing || (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight')) return;
		if (event.altKey || event.ctrlKey || event.metaKey || event.isComposing) return;
		if (event.target instanceof Element && event.target.closest('input, textarea, select, dialog[open], [role="menu"], [data-settings-nested-dialog], .settings-modal')) return;
		event.preventDefault();
		event.stopPropagation();
		step(event.key === 'ArrowLeft' ? -1 : 1);
	}
	const summaryOf = (result: { description_ddl?: unknown }): CompositionSummary => named ? candidateComposition(result) : unnamed;
</script>

<svelte:window onkeydowncapture={stepByKey} />

	<div class="refine-workspace">
		<!-- Above the options: a dozen of them push anything below out of the dialog. -->
		{#if refinementSession.status}<div class="variation-grid-status">{refinementSession.status}</div>{/if}
		<section class="refine-action-section refine-candidates-section">
			{#if refinementSession.candidates.length > 0}
				<!-- Unsaved options keep the dialog open: these two are its only
				     ways out, so no unsaved work is left behind on another screen. -->
				<div class="refine-actions refine-save-actions">
					{#if refinementSession.previewId}
						<button class="refine-preview-back" type="button" onclick={() => refinementSession.preview(null)}>{t().refinePreviewBack}</button>
					{/if}
					<Tooltip placement="top-left" text={t().tooltipRefineDiscardAndClose}>
						<button class="refine-discard-btn" type="button" onclick={onDiscardAndClose} disabled={refinementSession.busy || refinementSession.gridBusy}>
							{t().refineDiscardAndClose}
						</button>
					</Tooltip>
					<Tooltip placement="top-left" text={t().tooltipVariationGridSaveSelected}>
						<button class="refine-save-btn" type="button" onclick={onSaveAndClose} disabled={refinementSession.busy || refinementSession.gridBusy || refinementSession.candidates.every((candidate) => !candidate.selected)}>
							{t().refineSaveAndClose}
						</button>
					</Tooltip>
				</div>
				{#if comparing && pressed && target}
					{@const option = summaryOf(pressed.result)}
					<!-- The target and the pressed option side by side, the same size, each with its record. -->
					<div class="compare-grid">
						<div class="compare-side">
							<div class="compare-side-head"><span class="comparison-label">{t().refineCompareTarget}</span></div>
							<div class="compare-art" style="aspect-ratio: {target.aspectWidth} / {target.aspectHeight}">{#if target.artworkUrl}<img src={target.artworkUrl} alt="" />{/if}</div>
							{#if target.composition}
								<CompositionChips summary={target.composition} {isJapanese} />
								{#if target.composition.thesis}<p class="compare-thesis">{target.composition.thesis}</p>{/if}
								{#if target.composition.reason}<p class="compare-reason">{target.composition.reason}</p>{/if}
							{/if}
						</div>
						<div class="compare-side">
							<div class="compare-side-head">
								<span class="comparison-label">{t().refineCompareOption(pressedIndex + 1)}</span>
								<button class="compare-step" type="button" disabled={pressedIndex <= 0} aria-label={t().refinePreviousOption} onclick={() => step(-1)}><InkuIcon name="nav-arrow-left" /></button>
								<button class="compare-step" type="button" disabled={pressedIndex >= refinementSession.candidates.length - 1} aria-label={t().refineNextOption} onclick={() => step(1)}><InkuIcon name="nav-arrow-right" /></button>
								<button class="compare-pick" class:selected={pressed.selected && !pressed.saved} type="button" aria-pressed={pressed.selected} disabled={pressed.saved || refinementSession.gridBusy} onclick={() => refinementSession.toggleCandidate(pressed.id)}>{pressed.saved ? t().refineOptionSaved : pressed.selected ? t().refineOptionPicked : t().refinePickOption}</button>
							</div>
							<button class="compare-art compare-option" style="aspect-ratio: {target.aspectWidth} / {target.aspectHeight}" type="button" aria-label={t().refinePreviewBack} onclick={() => refinementSession.preview(null)}>
								<img use:svgImage={pressed.result.svg} alt="" />
							</button>
							{#each [pressed.label, ...recompositionLines(pressed.result.recomposition, t()), ...(pressed.details ?? [])].filter(Boolean) as line}
								<span class="compare-detail">{line}</span>
							{/each}
							<CompositionChips summary={option} target={target.composition} {isJapanese} />
							{#if option.thesis}<p class="compare-thesis">{option.thesis}</p>{/if}
							{#if option.reason}<p class="compare-reason">{option.reason}</p>{/if}
						</div>
					</div>
				{:else}
					{@const shown = refinementSession.candidates.filter((candidate) => !refinementSession.previewId || candidate.id === refinementSession.previewId)}
					<div class="variation-grid" style="--variation-cols: {Math.max(1, Math.min(maxColumns, shown.length))};">
						{#each shown as candidate (candidate.id)}
							{@const summary = summaryOf(candidate.result)}
							{@const seeds = candidateSeedLine(candidate.result, refinementSession.candidates, t().seedBaseLabel)}
							<div class="variation-card-wrap">
								<!-- Pressed, it sits beside the target; a second press returns to all of them. -->
								<button class="variation-card" class:selected={candidate.selected} class:saved={candidate.saved} onclick={() => refinementSession.preview(refinementSession.previewId === candidate.id ? null : candidate.id)} type="button">
									<span class="variation-card-art"><img use:svgImage={candidate.result.svg} alt="" /></span>
									<span class="variation-card-meta">
										<span class="cand-head"><span class="cand-no">{candidate.label}</span><CompositionChips {summary} target={target?.composition ?? null} {isJapanese} /></span>
										{#if summary.thesis}<span class="cand-thesis">{summary.thesis}</span>{/if}
										{#each recompositionLines(candidate.result.recomposition, t()) as line}
											<span class="recomposition-detail">{line}</span>
										{/each}
										{#each candidate.details ?? [] as line}
											<span class="recomposition-detail">{line}</span>
										{/each}
										{#if seeds}<span>{seeds}</span>{/if}
									</span>
								</button>
							{#if refinementSession.gridIncludesReading}
								<div class="variation-ddl-popup">
									{#if summary.thesis}<div class="cand-popup-term">{t().compositionThesisLabel}</div><p class="cand-popup-text">{summary.thesis}</p>{/if}
									{#if summary.reason}<div class="cand-popup-term">{t().compositionReasonTerm}</div><p class="cand-popup-text">{summary.reason}</p>{/if}
									{#if summary.thesis || summary.reason}<div class="cand-popup-term">{t().compositionDdlTerm}</div>{/if}
									<pre class="cand-popup-ddl">{candidate.result.ddl}</pre>
								</div>
							{/if}
								<button
									class="variation-select"
									class:selected={candidate.selected}
									class:saved={candidate.saved}
								disabled={candidate.saved}
								title={candidate.saved ? t().refineOptionSaved : undefined}
								aria-label={candidate.saved ? t().refineOptionSaved : t().refinePickOptionNumber(refinementSession.candidates.indexOf(candidate) + 1)}
								aria-pressed={candidate.saved ? undefined : candidate.selected}
								onclick={() => refinementSession.toggleCandidate(candidate.id)}
								type="button"
								>{candidate.saved ? "✔" : candidate.selected ? "✓" : "+"}</button>
							</div>
						{/each}
					</div>
				{/if}
			{:else if placeholder !== null}
				<div class="variation-grid-placeholder">
					<span>{placeholder ?? t().refineCandidatePlaceholder}</span>
				</div>
			{/if}
		</section>
	</div>
