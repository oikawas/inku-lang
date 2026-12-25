<script lang="ts">
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import RefinementAdjustView from './RefinementAdjustView.svelte';
	import RefinementPlaceView from './RefinementPlaceView.svelte';
	import { offersPlaces } from './place';
	import RefinementColorCatalogView from './RefinementColorCatalogView.svelte';
	import RefinementGroundView from './RefinementGroundView.svelte';
	import RefinementToolView from './RefinementToolView.svelte';
	import RefinementModelCompareView from './RefinementModelCompareView.svelte';
	import RefinementCompositionView from './RefinementCompositionView.svelte';
	import './refinement-workspace.css';
	import { t } from '$lib/i18n/index.svelte';
	import type { CompositionSummary } from '$lib/features/composition-record/record';
	import { heldWords, type HeldBy } from '$lib/features/history/hand-moves';
	import type { createModelInspection } from '$lib/features/model-inspection/state.svelte';
	import type {
		RefinementSession,
		RefinementView,
		RefineKind
	} from '$lib/features/canvas/refinement-session.svelte';

	type ModelInspection = ReturnType<typeof createModelInspection>;
	type Props = {
		view: RefinementView;
		modalOpen: boolean;
		isJapanese: boolean;
		resultAvailable: boolean;
		artworkUrl: string | null;
		canvasAspectWidth: number;
		canvasAspectHeight: number;
		refinementSession: RefinementSession;
		modelInspection: ModelInspection;
		statusDescriptionLocked: boolean;
		statusHeldBy: HeldBy;
		compositionForm: string | null;
		compositionFormSwitch: boolean;
		/** The target's composition, beside the options that read the description again (2026-11-13). */
		targetComposition: CompositionSummary | null;
		statusStage1Model: string;
		statusStage2Model: string;
		refinementInitialModel: () => string;
		refinementModelLabel: (model: string) => string;
		onChooseRefinementModel: (model: string, accept: (model: string) => void) => void;
		/** The model comparison's stroke limit switch. */
		refineWildValue: boolean;
		/** The catalog the work uses, named in the color change dialog. */
		catalogName: string;
		onClose: () => void;
		onGenerateVariationCandidates: (kind: RefineKind, count: 1 | 4) => void | Promise<void>;
		onGenerateColorCatalogCandidates: () => void | Promise<void>;
		onGenerateColorArrangementCandidates: () => void | Promise<void>;
		onGenerateGroundCandidates: () => void | Promise<void>;
		onGenerateCompositionCandidates: (change: import('./composition-form').CompositionRequest, count: 1 | 4, model: string) => void | Promise<void>;
		onGenerateToolCandidates: () => void | Promise<void>;
		onGenerateModelCandidates: () => void | Promise<void>;
		/** The displayed work's chunks for "Change the layout" (step 3). */
		onLoadPlaceTarget: () => Promise<void>;
		onGeneratePlaceCandidate: (chunk: string, at: string, label: string) => Promise<string | null>;
		onSaveAndClose: () => void | Promise<void>;
		onDiscardAndClose: () => void | Promise<void>;
		onSetRefineWild: (value: boolean | null) => void;
	};

	let {
		view,
		modalOpen = false,
		isJapanese,
		resultAvailable,
		artworkUrl,
		canvasAspectWidth,
		canvasAspectHeight,
		refinementSession,
		modelInspection,
		statusDescriptionLocked,
		statusHeldBy,
		compositionForm,
		compositionFormSwitch,
		targetComposition,
		statusStage1Model,
		statusStage2Model,
		refinementInitialModel,
		refinementModelLabel,
		onChooseRefinementModel,
		refineWildValue,
		catalogName,
		onClose,
		onGenerateVariationCandidates,
		onGenerateColorCatalogCandidates,
		onGenerateColorArrangementCandidates,
		onGenerateGroundCandidates,
		onGenerateCompositionCandidates,
		onGenerateToolCandidates,
		onGenerateModelCandidates,
		onLoadPlaceTarget,
		onGeneratePlaceCandidate,
		onSaveAndClose,
		onDiscardAndClose,
		onSetRefineWild
	}: Props = $props();

	// A work whose instructions have chunks a place can take shows the places
	// (step 3); the others keep the near/chance choice. Read once per opening;
	// the session owns what was read.
	$effect(() => {
		if (view === 'layout') void onLoadPlaceTarget();
	});
	const placeTarget = $derived(refinementSession.placeTarget ?? null);

	const dialogTitle = $derived(
		view === 'composition-form' ? t().workActionComposition : view === 'layout'
				? t().canvasVaryComposition
				: view === 'color-arrangement'
					? t().workActionColorArrangement
				: view === 'ground'
					? t().workActionGround
				: view === 'tool'
					? t().workActionTool
					: view === 'color'
					? t().canvasVaryColor
					: t().workActionModels
	);
</script>

{#if modalOpen}
	<button type="button" class="refine-modal-backdrop" aria-label={isJapanese ? '比較ダイアログを閉じる' : 'Close comparison dialog'} onclick={onClose} onpointerdown={(event) => event.stopPropagation()}></button>
{/if}
<div class="refine-shell" class:menu-modal={modalOpen} role={modalOpen ? 'dialog' : undefined} aria-modal={modalOpen ? 'true' : undefined} aria-labelledby={modalOpen ? 'lineage-refine-dialog-title' : undefined} onpointerdown={(event) => event.stopPropagation()}>
	{#if modalOpen}
		<div class="refine-modal-header">
			<h2 id="lineage-refine-dialog-title">{dialogTitle}</h2>
			<!-- Running work and unsaved options keep the dialog open. -->
			{#if !refinementSession.closeBlocked}
				<button type="button" class="close-btn" aria-label={isJapanese ? '閉じる' : 'Close'} onclick={onClose}><InkuIcon name="btn-close" /></button>
			{/if}
		</div>
	{/if}
	{#if view === 'layout' && !placeTarget}
		<p class="refine-held-note">{t().placeLoading}</p>
	{:else if view === 'layout' && placeTarget && offersPlaces(placeTarget)}
		<RefinementPlaceView {isJapanese} {resultAvailable} {artworkUrl} {canvasAspectWidth} {canvasAspectHeight}
			{refinementSession} {targetComposition} target={placeTarget} {onGeneratePlaceCandidate}
			{onSaveAndClose} {onDiscardAndClose} />
	{:else if view === 'layout'}
		<RefinementAdjustView
			{isJapanese}
			{resultAvailable}
			{artworkUrl}
			{canvasAspectWidth}
			{canvasAspectHeight}
			{refinementSession}
			{statusStage1Model}
			{statusStage2Model}
			{onGenerateVariationCandidates}
			{onSaveAndClose}
			{onDiscardAndClose}
		/>
	{:else if view === 'color' || view === 'color-arrangement'}
		<RefinementColorCatalogView
			mode={view === 'color-arrangement' ? 'arrangement' : 'catalog'}
			{isJapanese}
			{resultAvailable}
			{artworkUrl}
			{canvasAspectWidth}
			{canvasAspectHeight}
			{refinementSession}
			{catalogName}
			{statusStage1Model}
			{statusStage2Model}
			onGenerateCandidates={view === 'color-arrangement' ? onGenerateColorArrangementCandidates : onGenerateColorCatalogCandidates}
			{onSaveAndClose}
			{onDiscardAndClose}
		/>
	{:else if view === 'ground'}
		<RefinementGroundView
			{isJapanese}
			{resultAvailable}
			{artworkUrl}
			{canvasAspectWidth}
			{canvasAspectHeight}
			{refinementSession}
			onGenerateCandidates={onGenerateGroundCandidates}
			{onSaveAndClose}
			{onDiscardAndClose}
		/>
	{:else if view === 'tool'}
		<RefinementToolView
			{isJapanese}
			{resultAvailable}
			{artworkUrl}
			{canvasAspectWidth}
			{canvasAspectHeight}
			{refinementSession}
			onGenerateCandidates={onGenerateToolCandidates}
			{onSaveAndClose}
			{onDiscardAndClose}
		/>
	{:else if statusDescriptionLocked}
		<!-- Comparing models reads the description again, which a work its DDL
		     holds is not drawn from. -->
		<p class="refine-held-note">{heldWords(t(), statusHeldBy).reason}</p>
	{:else if view === 'composition-form'}
		<RefinementCompositionView {isJapanese} {resultAvailable} {artworkUrl} {canvasAspectWidth} {canvasAspectHeight}
			{refinementSession} {compositionForm} {compositionFormSwitch} {targetComposition}
			{refinementInitialModel} {refinementModelLabel} {onChooseRefinementModel}
			onGenerateCandidates={onGenerateCompositionCandidates} {onSaveAndClose} {onDiscardAndClose} />
	{:else}
		<RefinementModelCompareView
			{isJapanese}
			{resultAvailable}
			{artworkUrl}
			{canvasAspectWidth}
			{canvasAspectHeight}
			{refinementSession}
			{modelInspection}
			{targetComposition}
			{refineWildValue}
			{onSetRefineWild}
			{onGenerateModelCandidates}
			{onSaveAndClose}
			{onDiscardAndClose}
		/>
	{/if}
</div>
