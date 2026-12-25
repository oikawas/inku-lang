<script lang="ts">
	import { placementWord } from '$lib/features/ddl-editor/placement-states';
    import type {Placements} from '$lib/features/ddl-editor/placements.svelte';
    import PlacementOverlay from './PlacementOverlay.svelte';
	import type { Snippet } from 'svelte';
	import type { CopyOutcome } from '$lib/copy-outcome.svelte';
	import { t } from '$lib/i18n/index.svelte';
	import { placeholderMotifTransform } from '$lib/canvas-placeholder';
	import { shareTargetOf } from '$lib/shareTarget';
	import type { CanvasViewport } from '$lib/features/canvas/viewport-state.svelte';
	import type { PaintResult } from '$lib/features/run/current-work';
	import type { RangePreview } from '$lib/composition-ranges';
	import type { ThingFrame } from '$lib/features/composition-record/things';
	import type { CanvasStatusHistoryItem } from './view-types';
	import Tooltip from '$lib/components/Tooltip.svelte';
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import CaptionText from '$lib/components/CaptionText.svelte';
	import SavedWorkExportMenu, { type SavedWorkExportMenuProps } from '$lib/components/SavedWorkExportMenu.svelte';
	import type { CaptionPosition } from '$lib/captionWritingMode';
	import { measureCaption, type CaptionRect } from '$lib/captionLayout';

	type Props = {
		/** Listen / Stop (Onpu), first on the right row; absent in a build without it. */
		listenControl?: Snippet;
		leadingCornerControls?: Snippet;
		/** The work's actions, over the canvas's top right above the fallback badges. */
		topRightControls?: Snippet;
		artworkContent?: Snippet;
		/** Things of the picture are being moved: what lies over it, and whether that is a whole picture by itself. */
		grabLayer?: Snippet;
		grabCovers?: boolean;
		grab?: { open: boolean; blockedReason: string | null; onToggle: () => void } | null;
		/** The picture of the work on the canvas has been read. */
		onArtworkShown?: () => void;
		zoomControls?: Pick<CanvasViewport, 'zoom' | 'setZoom' | 'fit'>;
		result: PaintResult | null;
		placements?: Placements;
        rangePreview?: RangePreview | null;
		/** The box of the thing pointed at, with its label (step 1c). */
		thingFrame?: ThingFrame | null;
		/** Reports the point under the pointer as fractions of the paper, or null when it leaves. */
		onPointCanvas?: ((point: { x: number; y: number } | null) => void) | null;
		/** The caption's words the pointed thing quotes. */
		captionHighlight?: { start: number; end: number } | null;
		onCaptionMeasure: (rect: CaptionRect | null) => void;
		fitOffset: { x: number; y: number; captionShift: number };
		artworkUrl: string | null;
		canvasContentEl: HTMLDivElement | null;
		canvasAspectWidth: number;
		canvasAspectHeight: number;
		canvasBaseWidth: number;
		canvasBaseHeight: number;
		viewport: CanvasViewport;
		unsavedRefinementPreview: boolean;
		interpretFallbackReason: string | null;
		composeFallbackDrawnReason: string | null;
		instructionCaptionVisible: boolean;
		canShowInstructionCaption: boolean;
		displayInstructionText: string;
		instructionCaptionPosition: CaptionPosition;
		canUseVerticalInstructionCaption: boolean;
		instructionCaptionVertical: boolean;
		statusHistoryItem: CanvasStatusHistoryItem | null;
		replayDisabled: boolean;
		allowEmptyOutputTabs: boolean;
		generationInfoOpen: boolean;
		generationInfoToggleEl: HTMLButtonElement | null;
		exportCardOnly: boolean;
		savedWorkExport?: SavedWorkExportMenuProps | null;
		cardExportBusy: boolean;
		clipboardBusy: boolean;
		/** The last copy's outcome, shown in the button's tooltip until it clears. */
		clipboardMessage: string | null;
		currentHistoryId: string | null;
		isJapanese: boolean;
		onToggleInstructionCaption: () => void;
		onToggleStar: (item: CanvasStatusHistoryItem | null | undefined, event?: Event) => void | Promise<void>;
		onToggleForRevision: (item: CanvasStatusHistoryItem | null | undefined, event?: Event) => void | Promise<void>;
		onToggleForShare?: ((item: CanvasStatusHistoryItem | null | undefined, event?: Event) => void | Promise<void>) | null;
		singleUserMode?: boolean;
		/** Copies the saved work's id (its UUID), the value a work is named by, and says how it went. */
		copies: CopyOutcome;
		onReplayCurrent: () => void | Promise<void>;
		onToggleGenerationInfo: () => void;
		onToggleSaijiki: () => void;
		onDownloadCard: () => void | Promise<void>;
		onCopyToClipboard: () => void | Promise<void>;
		onOpenPresentation: () => void;
	};

	let {
		listenControl,
		leadingCornerControls,
		topRightControls,
		artworkContent,
		grabLayer,
		grabCovers = false,
		grab = null,
		onArtworkShown,
		zoomControls,
		result,
		placements, rangePreview = null,
		thingFrame = null,
		onPointCanvas = null,
		captionHighlight = null,
		onCaptionMeasure,
		fitOffset,
		artworkUrl,
		canvasContentEl = $bindable(null),
		canvasAspectWidth,
		canvasAspectHeight,
		canvasBaseWidth,
		canvasBaseHeight,
		viewport,
		unsavedRefinementPreview,
		interpretFallbackReason,
		composeFallbackDrawnReason,
		instructionCaptionVisible,
		canShowInstructionCaption,
		displayInstructionText,
		instructionCaptionPosition,
		canUseVerticalInstructionCaption,
		instructionCaptionVertical,
		statusHistoryItem,
		replayDisabled,
		allowEmptyOutputTabs,
		generationInfoOpen,
		generationInfoToggleEl = $bindable(null),
		exportCardOnly,
		savedWorkExport = null,
		cardExportBusy,
		clipboardBusy,
		clipboardMessage,
		currentHistoryId,
		isJapanese,
		onToggleInstructionCaption,
		onToggleStar,
		onToggleForRevision,
		onToggleForShare = null,
		singleUserMode = false,
		copies,
		onReplayCurrent,
		onToggleGenerationInfo,
		onToggleSaijiki,
		onDownloadCard,
		onCopyToClipboard,
		onOpenPresentation
	}: Props = $props();

	const placeholderUnit = $derived(Math.max(0.001, Math.min(canvasAspectWidth, canvasAspectHeight)));
	const placeholderWidth = $derived(Math.round(1000 * canvasAspectWidth / placeholderUnit));
	const placeholderHeight = $derived(Math.round(1000 * canvasAspectHeight / placeholderUnit));
	// The motif is authored in one square and placed with one uniform scale. This
	// keeps circles and angles intact on every canvas proportion.
	const placeholderTransform = $derived(placeholderMotifTransform(placeholderWidth, placeholderHeight));
	/** Things are moved: what cannot be used meanwhile is out of the picture's way, and comes back after. */
	const moving = $derived(!!grab?.open);
	const shareTarget = $derived(shareTargetOf(statusHistoryItem));
	const activeZoom = $derived(zoomControls ?? viewport);
	const fittingCaption = $derived(instructionCaptionVisible && canShowInstructionCaption && viewport.zoom === 1);
	let leftControlsHeight = $state(0);
	let rightControlsHeight = $state(0);
	// Both rows sit 14px from the bottom; retain the existing 10px gap above
	// the taller row, including any extra lines produced by wrapping.
	const captionBottom = $derived(Math.max(58, 24 + Math.max(leftControlsHeight, rightControlsHeight)));

	// The `#` button copies the work's UUID, not its render hash: two saved works
	// can share one rh3, and a stored rh3 is rewritten when its scheme changes.
	// An unsaved refinement preview has no id to copy.
	const copyableWorkId = $derived(unsavedRefinementPreview ? null : currentHistoryId);
	async function copyWorkId(): Promise<void> {
		if (copyableWorkId) await copies.copy(copyableWorkId, copyableWorkId);
	}
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
	bind:this={canvasContentEl}
	class="canvas-content"
	class:can-pan={!artworkContent && viewport.canPan}
	class:dragging={!artworkContent && viewport.dragging}
	onpointerdown={(event) => {
		if (artworkContent) return;
		if (event.target instanceof Element && event.target.closest('.instruction-caption.vertical')) {
			event.stopPropagation();
			return;
		}
		viewport.startDrag(event, true);
	}}
	onpointermove={(event) => { if (!artworkContent) viewport.moveDrag(event); }}
	onpointerup={(event) => { if (!artworkContent) viewport.endDrag(event); }}
	onpointercancel={(event) => { if (!artworkContent) viewport.endDrag(event); }}
>
				{#if artworkContent}
					{@render artworkContent()}
				{:else}
				<div class="canvas-pan" style="transform: translate3d({viewport.panX + fitOffset.x}px, {viewport.panY + fitOffset.y}px, 0) scale({viewport.actualZoom}); transform-origin: center center; transition: transform {viewport.dragging || fittingCaption ? '0s' : '0.15s'};">
					<div
						class="canvas-box"
						style="width: {canvasBaseWidth}px; height: {canvasBaseHeight}px;"
						role="presentation"
						onpointermove={(event) => {
							if (!onPointCanvas) return;
							// The box's rectangle already carries the zoom and the pan.
							const rect = event.currentTarget.getBoundingClientRect();
							if (rect.width > 0 && rect.height > 0) onPointCanvas({ x: (event.clientX - rect.left) / rect.width, y: (event.clientY - rect.top) / rect.height });
						}}
						onpointerleave={() => onPointCanvas?.(null)}
					>
						{#if result}
							{#if artworkUrl}
								<img class="canvas-art" src={artworkUrl} alt="" onload={() => onArtworkShown?.()} style:visibility={grabCovers ? 'hidden' : undefined} />
								{#if placements?.show && !grab?.open}<PlacementOverlay {placements} zoom={viewport.actualZoom}/>{/if}
                                {#if rangePreview}
									<div class="ddl-range-frame" class:invalid={rangePreview.invalid} aria-hidden="true"
										style="left: {rangePreview.bounds[0] * 100}%; top: {rangePreview.bounds[1] * 100}%; width: {(rangePreview.bounds[2] - rangePreview.bounds[0]) * 100}%; height: {(rangePreview.bounds[3] - rangePreview.bounds[1]) * 100}%;"></div>
								{/if}
								{#if thingFrame}
									<div class="thing-frame" aria-hidden="true"
										style="left: {thingFrame.box[0] * 100}%; top: {thingFrame.box[1] * 100}%; width: {(thingFrame.box[2] - thingFrame.box[0]) * 100}%; height: {(thingFrame.box[3] - thingFrame.box[1]) * 100}%;"><span class="thing-frame-label">{thingFrame.label}</span></div>
								{/if}
							{/if}
						{:else}
							<div class="canvas-placeholder-art" aria-label={t().canvasPlaceholder}>
								<svg viewBox="0 0 {placeholderWidth} {placeholderHeight}" role="img">
									<rect x="0" y="0" width={placeholderWidth} height={placeholderHeight} rx="6" fill="#fffdf8" />
									<!-- Mountain, water, moon: three strokes, authored inside the
									     1000-square PLACEHOLDER_MOTIF frame and placed by one uniform
									     scale, so the moon stays round and the ridge keeps its angles
									     at every canvas proportion. No coordinate here is written as a
									     fraction of the frame -- that is what turned the old triangle
									     into a needle at Pillar (1:5). -->
									<g opacity="0.72" transform={placeholderTransform}>
										<path d="M 110 645 L 320 360 L 505 545 L 640 445 L 890 645" fill="none" stroke="#cfc6b6" stroke-width="7" stroke-linecap="round" stroke-linejoin="round" />
										<path d="M 110 748 C 215 700 300 800 400 748 C 500 696 585 796 685 748 C 780 700 838 782 890 754" fill="none" stroke="#ded6c9" stroke-width="4" stroke-linecap="round" />
										<circle cx="690" cy="260" r="80" fill="none" stroke="#d8cfc0" stroke-width="6" />
									</g>
								</svg>
							</div>
						{/if}
						{@render grabLayer?.()}
					</div>
				</div>
				{/if}
{#if unsavedRefinementPreview}
	<div class="unsaved-refinement-badge" role="status">{t().unsavedRefinementPreviewLabel}</div>
{/if}
<!-- The top right: the work's actions, then the fallback badges under them.
     Pressing here never starts a pan of the drawing. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="canvas-top-right" onpointerdown={(event) => event.stopPropagation()}>
	{@render topRightControls?.()}
	{#if interpretFallbackReason || composeFallbackDrawnReason}
		<!-- Stacked, and one badge per layer: a work whose interpretation and whose
		     composition both fell has lost the words twice, and a single badge would
		     say it once. The wording names the layer for the same reason. -->
		<div class="fallback-badges" role="status">
			{#if interpretFallbackReason}
				<Tooltip placement="bottom-left" text={t().interpretFallbackHint(interpretFallbackReason)} wide>
					<span class="interpret-fallback-badge">{t().interpretFallbackBadge}</span>
				</Tooltip>
			{/if}
			{#if composeFallbackDrawnReason}
				<Tooltip placement="bottom-left" text={t().composeFallbackHint(composeFallbackDrawnReason)} wide>
					<span class="compose-fallback-badge">{t().composeFallbackBadge}</span>
				</Tooltip>
			{/if}
		</div>
	{/if}
</div>
				<!-- The marks a reader puts on the work in front of them: it is a
				     favourite, it wants another pass. They sit beside the caption
				     toggle rather than in a bar of their own, because all three are
				     about the drawing on screen and nothing else. -->
				<div class="canvas-corner-controls canvas-corner-left" bind:clientHeight={leftControlsHeight} onpointerdown={(event) => event.stopPropagation()}>
					{#if !moving}
						<Tooltip placement="top-right" text={!instructionCaptionVisible ? t().canvasCaptionShowHorizontal : !instructionCaptionVertical && canUseVerticalInstructionCaption ? t().canvasCaptionSwitchVertical : t().canvasCaptionHide}>
							<button
								type="button"
								class="canvas-icon-btn canvas-caption-btn"
								class:active={instructionCaptionVisible}
								disabled={!canShowInstructionCaption}
								aria-pressed={instructionCaptionVisible}
								aria-label={!instructionCaptionVisible ? t().canvasCaptionShowHorizontal : !instructionCaptionVertical && canUseVerticalInstructionCaption ? t().canvasCaptionSwitchVertical : t().canvasCaptionHide}
								onclick={(event) => {
									event.stopPropagation();
									onToggleInstructionCaption();
								}}
							>
								<InkuIcon name={instructionCaptionVisible && instructionCaptionVertical ? 'btn-caption-vertical' : 'btn-caption-horizontal'} />
							</button>
						</Tooltip>
						<Tooltip placement="top-right" text={statusHistoryItem?.starred ? t().starOn : t().starOff}>
							<button
								type="button"
								class="canvas-icon-btn canvas-star-btn"
								class:marked={!!statusHistoryItem?.starred}
								disabled={!statusHistoryItem?.id}
								aria-pressed={!!statusHistoryItem?.starred}
								aria-label={statusHistoryItem?.starred ? t().starOn : t().starOff}
								onclick={(event) => {
									event.stopPropagation();
									onToggleStar(statusHistoryItem, event);
								}}
							><InkuIcon name={statusHistoryItem?.starred ? 'btn-star-filled' : 'btn-star'} /></button>
						</Tooltip>
						<Tooltip placement="top-right" text={statusHistoryItem?.for_revision ? t().forRevisionOn : t().forRevisionOff}>
							<button
								type="button"
								class="canvas-icon-btn canvas-revision-btn"
								class:marked={!!statusHistoryItem?.for_revision}
								disabled={!statusHistoryItem?.id}
								aria-pressed={!!statusHistoryItem?.for_revision}
								aria-label={statusHistoryItem?.for_revision ? t().forRevisionOn : t().forRevisionOff}
								onclick={(event) => {
									event.stopPropagation();
									onToggleForRevision(statusHistoryItem, event);
								}}
							><InkuIcon name={statusHistoryItem?.for_revision ? 'btn-flag-filled' : 'btn-flag'} /></button>
						</Tooltip>
						{#if !singleUserMode && shareTarget.supported && onToggleForShare}
							<Tooltip placement="top-right" text={shareTarget.marked ? t().shareTargetOn : t().shareTargetOff}>
								<button
									type="button"
									class="canvas-icon-btn canvas-share-btn"
									class:marked={shareTarget.marked}
									disabled={!shareTarget.pressable}
									aria-pressed={shareTarget.marked}
									aria-label={shareTarget.marked ? t().shareTargetOn : t().shareTargetOff}
									onclick={(event) => {
										event.stopPropagation();
										onToggleForShare?.(statusHistoryItem, event);
									}}
								>
									<svg viewBox="0 0 24 24" aria-hidden="true">
										<circle cx="17.5" cy="6" r="2.6" />
										<circle cx="6.5" cy="12" r="2.6" />
										<circle cx="17.5" cy="18" r="2.6" />
										<path d="M9 10.7 15 7.3M9 13.3l6 3.4" />
									</svg>
								</button>
							</Tooltip>
						{/if}
						{#if placements && placements.rows.some(p => placementWord(p) || p.overlay?.shape === 'turn')}
							<Tooltip placement="top-right" text={placements.show ? t().placementHide : t().placementShow}>
								<button type="button" class="canvas-icon-btn canvas-placement-btn" class:active={placements.show}
									aria-pressed={placements.show} aria-label={placements.show ? t().placementHide : t().placementShow}
									onclick={(event) => { event.stopPropagation(); if (placements) placements.show = !placements.show; }}>
									<InkuIcon name="btn-placement" />
								</button>
							</Tooltip>
						{/if}
					{/if}
					{#if grab}
						<Tooltip placement="top-right" text={grab.blockedReason ?? t().grabMoveThing}>
							<button type="button" class="canvas-icon-btn canvas-grab-btn" class:active={grab.open}
								disabled={!!grab.blockedReason} aria-pressed={grab.open} aria-label={t().grabMoveThing}
								onclick={(event) => { event.stopPropagation(); grab?.onToggle(); }}>
								<InkuIcon name="btn-grab" />
							</button>
						</Tooltip>
					{/if}
				</div>
				<!-- What the bar under the canvas used to hold. It is here rather
				     than below the picture because every one of these acts on the
				     work being looked at; the fullscreen button stays last, at the
				     corner, so it keeps the position it has always had. -->
				<div class="canvas-corner-controls canvas-corner-right" class:moving bind:clientHeight={rightControlsHeight} onpointerdown={(event) => event.stopPropagation()}>
					{@render listenControl?.()}
					{@render leadingCornerControls?.()}
					{#if copyableWorkId}
						<Tooltip placement="top-left" text={copies.label(copyableWorkId, t().historyIdCopyTitle)}>
							<button
								type="button"
								class="canvas-icon-btn canvas-hash-btn"
								class:marked={copies.done === copyableWorkId}
								aria-label={t().historyIdCopyTitle}
								onclick={copyWorkId}
							>#</button>
						</Tooltip>
					{/if}
					{#if !moving}
						<Tooltip placement="top-left" text={t().historyReplayTitle}>
							<button
								type="button"
								class="canvas-icon-btn canvas-replay-btn"
								disabled={replayDisabled}
								aria-label={t().historyReplay}
								onclick={onReplayCurrent}
							>
								<svg viewBox="0 0 24 24" aria-hidden="true">
									<path d="M20 12a8 8 0 1 1-2.6-5.9" />
									<path d="M20 4v4h-4" />
								</svg>
							</button>
						</Tooltip>
					{/if}
					<Tooltip placement="top-left" text={isJapanese ? '選択中作品の生成情報を表示' : 'Show the provenance, prompts, and JSON of the chosen work'}>
						<button
							bind:this={generationInfoToggleEl}
							type="button"
							class="canvas-icon-btn canvas-provenance-btn"
							class:active={generationInfoOpen}
							disabled={!result && !allowEmptyOutputTabs}
							aria-expanded={generationInfoOpen}
							aria-label={isJapanese ? '生成情報' : 'Provenance'}
							onclick={onToggleGenerationInfo}
						>
							<svg viewBox="0 0 24 24" aria-hidden="true">
								<circle cx="12" cy="12" r="8.5" />
								<path d="M12 11v5.5M12 7.8v.4" />
							</svg>
						</button>
					</Tooltip>
					<Tooltip placement="top-left" text={t().tooltipSaijikiToggle}>
						<button
							type="button"
							class="canvas-icon-btn canvas-saijiki-btn"
							data-saijiki-toggle
							aria-label={t().saijikiToggleBtn}
							onclick={onToggleSaijiki}
						>
							<svg viewBox="0 0 24 24" aria-hidden="true">
								<path d="M5 5.5h5.5a1.5 1.5 0 0 1 1.5 1.5v11a1.2 1.2 0 0 0-1.2-1.2H5z" />
								<path d="M19 5.5h-5.5a1.5 1.5 0 0 0-1.5 1.5v11a1.2 1.2 0 0 1 1.2-1.2H19z" />
							</svg>
						</button>
					</Tooltip>
					{#if !moving}
						<!-- One door for the three ways a work leaves: SVG, PNG, and the
						     share card. They were three buttons side by side, which said
						     three things where the reader wanted one. -->
						<div class="canvas-export">
							{#if exportCardOnly}
								<!-- A simple UI keeps one way out, the share card (ruled
								     2026-08-16): the button calls it, and opens no menu. -->
								<Tooltip placement="top-left" text={t().historyCardExport}>
									<button
										type="button"
										class="canvas-icon-btn canvas-export-btn"
										disabled={!currentHistoryId || cardExportBusy}
										aria-label={t().historyCardExport}
										onclick={(e) => { e.stopPropagation(); onDownloadCard(); }}
									>
										<svg class="download-icon" viewBox="0 0 24 24" aria-hidden="true">
											<path d="M12 3v11m0 0 4-4m-4 4-4-4M5 18h14" />
										</svg>
									</button>
								</Tooltip>
							{:else if savedWorkExport}
								<!-- The one export menu. A picture that is not saved has none:
								     it is saved first, then exported from here. -->
								<SavedWorkExportMenu {...savedWorkExport} variant="canvas" />
							{:else}
								<!-- With nothing drawn there is nothing to save first. -->
								<Tooltip placement="top-left" text={result ? t().exportSaveFirst : t().exportLabel}>
									<button type="button" class="canvas-icon-btn canvas-export-btn" disabled aria-label={t().exportLabel}>
										<svg class="download-icon" viewBox="0 0 24 24" aria-hidden="true">
											<path d="M12 3v11m0 0 4-4m-4 4-4-4M5 18h14" />
										</svg>
									</button>
								</Tooltip>
							{/if}
						</div>
						<Tooltip placement="top-left" text={clipboardMessage ?? t().canvasCopyToClipboard} wide={!!clipboardMessage}>
							<button
								type="button"
								class="canvas-icon-btn canvas-clipboard-btn"
								disabled={!result || clipboardBusy}
								aria-label={t().canvasCopyToClipboard}
								onclick={(e) => { e.stopPropagation(); void onCopyToClipboard(); }}
							>
								<svg viewBox="0 0 24 24" aria-hidden="true">
									<rect x="8" y="3" width="8" height="4" rx="1" />
									<path d="M8 5H6a1 1 0 0 0-1 1v14a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V6a1 1 0 0 0-1-1h-2" />
								</svg>
							</button>
						</Tooltip>
						<Tooltip placement="top-left" text={t().tooltipCanvasPresentation}>
							<button
								type="button"
								class="canvas-icon-btn canvas-presentation-btn"
								disabled={!result}
								aria-label={t().canvasPresentationOpen}
								onclick={(event) => {
									event.stopPropagation();
									onOpenPresentation();
								}}
							>
								<svg viewBox="0 0 24 24" aria-hidden="true">
									<path d="M8.5 4.5h-4v4M15.5 4.5h4v4M8.5 19.5h-4v-4M15.5 19.5h4v-4" />
									<path d="M8 8 4.5 4.5M16 8l3.5-3.5M8 16l-3.5 3.5M16 16l3.5 3.5" />
								</svg>
							</button>
						</Tooltip>
					{/if}
				</div>
				{#if instructionCaptionVisible && canShowInstructionCaption && !moving}
					<div class="instruction-caption" class:vertical={instructionCaptionVertical} class:caption-right={instructionCaptionVertical && instructionCaptionPosition === 'right'} style:--caption-bottom="{captionBottom}px" aria-live="polite"
						style:translate={instructionCaptionVertical ? `${fitOffset.captionShift}px` : undefined}
						use:measureCaption={{ vertical: instructionCaptionVertical, right: instructionCaptionPosition === 'right', onMeasure: onCaptionMeasure, bottom: captionBottom }}><CaptionText text={displayInstructionText} vertical={instructionCaptionVertical} highlight={captionHighlight} /></div>
				{/if}
</div>
			<div class="zoom-controls" class:moving>
				<Tooltip text={t().tooltipCanvasZoomOut}>
					<button aria-label={t().tooltipCanvasZoomOut} onclick={() => activeZoom.setZoom(activeZoom.zoom - 0.25)}>−</button>
				</Tooltip>
				<span class="zoom-pct">{Math.round(activeZoom.zoom * 100)}%</span>
				<Tooltip text={t().tooltipCanvasZoomIn}>
					<button aria-label={t().tooltipCanvasZoomIn} onclick={() => activeZoom.setZoom(activeZoom.zoom + 0.25)}>+</button>
				</Tooltip>
				<Tooltip text={t().tooltipCanvasZoomReset}>
					<button class="zoom-reset" aria-label={t().tooltipCanvasZoomReset} onclick={() => activeZoom.fit()}>⊙</button>
				</Tooltip>
			</div>

<style>
	.ddl-range-frame { position: absolute; box-sizing: border-box; border: 2px dashed var(--accent); pointer-events: none; z-index: 1; }
	.ddl-range-frame.invalid { border-style: dotted; }
	/* The thing pointed at (step 1c): a solid frame, its number and name on top. */
	.thing-frame { position: absolute; box-sizing: border-box; border: 2px solid var(--accent); pointer-events: none; z-index: 1; }
	.thing-frame-label { position: absolute; left: -2px; bottom: 100%; padding: 1px 6px; background: var(--accent); color: var(--bg); font-size: var(--ui-font-size-11); line-height: 1.5; white-space: nowrap; }
	.unsaved-refinement-badge { position: absolute; top: 12px; left: 50%; transform: translateX(-50%); z-index: 5; padding: 5px 9px; border: 1px solid var(--border2); border-radius: 999px; background: color-mix(in srgb, var(--panel) 94%, transparent); color: var(--fg2); box-shadow: 0 2px 10px #0002; font-size: var(--ui-font-size-11); white-space: nowrap; }
	/* The stack owns the corner; each badge only paints itself, so a second one
	   sits under the first instead of on top of it. */
	/* Above the caption and the corner rows, so the action menu that opens
	   downward from here is never painted under either. */
	.canvas-top-right { position: absolute; top: 12px; right: 12px; z-index: 14; display: flex; flex-direction: column; align-items: flex-end; gap: 8px; }
	.fallback-badges { display: flex; flex-direction: column; align-items: flex-end; gap: 6px; }
	.interpret-fallback-badge, .compose-fallback-badge { padding: 5px 9px; border: 1px solid #c08a3e; border-radius: 999px; background: color-mix(in srgb, #f6e2bd 88%, transparent); color: #6b4410; box-shadow: 0 2px 10px #0002; font-size: var(--ui-font-size-11); white-space: nowrap; }
	:global(html[data-theme='dark']) .interpret-fallback-badge, :global(html[data-theme='dark']) .compose-fallback-badge { border-color: #d8a75c; background: color-mix(in srgb, #5a4318 88%, transparent); color: #f4dcb0; }
	.canvas-content {
		position: relative;
		width: 100%;
		height: 100%;
		display: flex;
		align-items: center;
		justify-content: center;
		overflow: hidden;
	}
	.canvas-content.can-pan { cursor: grab; touch-action: none; }
	.canvas-content.dragging { cursor: grabbing; }
	.canvas-pan {
		display: flex;
		align-items: center;
		justify-content: center;
		will-change: transform;
	}
	.canvas-box {
		position: relative;
		width: 400px;
		height: 400px;
		background: var(--panel);
		box-shadow: 0 8px 32px rgba(0,0,0,0.18);
		overflow: hidden;
		flex-shrink: 0;
	}
	.canvas-box :global(> svg) { width: 100%; height: 100%; display: block; }
	/* The drawing arrives as an image now; it fills the box the same way the
	   inline SVG did, so zoom and pan keep working off the boxes around it. */
	.canvas-box > .canvas-art { width: 100%; height: 100%; display: block; }
	.canvas-placeholder-art {
		width: 100%;
		height: 100%;
		min-height: 200px;
		display: flex;
		align-items: center;
		justify-content: center;
		color: var(--fg3);
		font-size: var(--ui-font-size-13);
		background: var(--canvas-paper);
	}
	.canvas-placeholder-art svg {
		width: 100%;
		height: 100%;
		display: block;
	}
	.canvas-corner-controls {
		position: absolute;
		bottom: 14px;
		/* Above the caption, which reaches into both corners of a narrow canvas. */
		z-index: 13;
		display: flex;
		flex-wrap: wrap;
		max-width: max(34px, calc(50% - 96px));
		align-items: center;
		gap: 6px;
	}
	.canvas-corner-left { left: 18px; }
	.canvas-placement-btn :global(.inku-icon), .canvas-grab-btn :global(.inku-icon), .canvas-caption-btn :global(.inku-icon) { width: 18px; height: 18px; }
	.canvas-corner-right { right: 18px; justify-content: flex-end; }
	.canvas-icon-btn {
		width: 34px;
		height: 34px;
		border: 1px solid var(--border2);
		border-radius: 999px;
		background: var(--floating-control-bg);
		color: var(--floating-control-fg);
		box-shadow: 0 1px 6px rgba(0,0,0,0.1);
		cursor: pointer;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		padding: 0;
	}
	.canvas-icon-btn:hover:not(:disabled):not(.active) {
		background: var(--floating-control-hover);
		border-color: rgba(77,95,134,0.45);
	}
	.canvas-icon-btn.active:not(:disabled) {
		background: color-mix(in srgb, var(--accent) 22%, var(--floating-control-bg));
		border-color: var(--accent);
		color: var(--accent);
	}
	.canvas-icon-btn:disabled {
		background: var(--floating-control-disabled-bg);
		color: var(--floating-control-muted);
		cursor: not-allowed;
	}
	.canvas-icon-btn svg {
		width: 18px;
		height: 18px;
		fill: none;
		stroke: currentColor;
		stroke-width: 1.9;
		stroke-linecap: round;
		stroke-linejoin: round;
	}
	/* A character and not an icon: the one the value itself starts with. */
	.canvas-hash-btn {
		font-family: inherit;
		font-weight: 600;
		font-size: var(--ui-font-size-15);
		line-height: 1;
	}
	/* `marked` is a flag standing on the work, not a pressed button: it has to
	   read as on while the pointer is somewhere else entirely. */
	.canvas-star-btn.marked {
		color: var(--star-fg);
		border-color: var(--star-border);
		background: var(--star-bg);
	}
	.canvas-revision-btn.marked {
		color: var(--danger);
		border-color: color-mix(in srgb, var(--danger) 48%, var(--border2));
		background: color-mix(in srgb, var(--danger) 12%, var(--floating-control-bg));
	}
	.canvas-hash-btn.marked {
		color: var(--accent);
		border-color: var(--accent);
		background: var(--accent-light);
	}
	.canvas-export-btn .download-icon { width: 18px; height: 18px; }
	.instruction-caption {
		position: absolute;
		left: 10%;
		right: 10%;
		bottom: var(--caption-bottom, 58px);
		z-index: 12;
		box-sizing: border-box;
		padding: 9px 14px;
		border-radius: 8px;
		background: rgba(17,17,17,0.78);
		color: #fffdf8;
		font-size: var(--ui-font-size-14);
		line-height: 1.55;
		text-align: left;
		box-shadow: 0 4px 18px rgba(0,0,0,0.22);
		max-height: 5.1em;
		overflow: hidden;
		white-space: pre-wrap;
	}
	@media (min-width: 721px) {
		.instruction-caption:not(.vertical) { inset-inline: 18px; margin-inline: auto; }
	}
	.instruction-caption.vertical {
		/* Reserve CanvasPanel's side-navigation space at every text scale. */
		--caption-nav-space: max(68px, calc(68px * var(--ui-text-scale, 1)));
		top: 58px;
		right: auto;
		bottom: var(--caption-bottom, 58px);
		left: var(--caption-nav-space);
		width: fit-content;
		max-width: min(40%, 13em, calc(50% - var(--caption-nav-space) - 24px));
		max-height: none;
		overflow: auto;
		white-space: pre-wrap;
		writing-mode: vertical-rl;
		text-orientation: mixed;
		text-align: start;
	}
	.instruction-caption.vertical.caption-right { right: var(--caption-nav-space); left: auto; }
	.zoom-controls {
		position: absolute;
		bottom: 14px;
		left: 50%;
		transform: translateX(-50%);
		z-index: 10;
		display: flex;
		align-items: center;
		gap: 0;
		background: var(--floating-control-bg);
		border: 1px solid var(--border2);
		border-radius: 20px;
		box-shadow: 0 1px 6px rgba(0,0,0,0.1);
		overflow: hidden;
	}
	.zoom-controls button {
		width: 32px;
		height: 28px;
		border: none;
		background: none;
		font-size: var(--ui-font-size-16);
		color: var(--floating-control-fg);
		cursor: pointer;
		display: flex;
		align-items: center;
		justify-content: center;
		font-family: inherit;
	}
	.zoom-controls button:hover { background: var(--floating-control-hover); }
	.zoom-pct {
		font-size: var(--ui-font-size-11);
		color: var(--floating-control-fg);
		font-weight: 500;
		font-variant-numeric: tabular-nums;
		min-width: 38px;
		text-align: center;
		user-select: none;
	}
	/* While things are moved, the few controls left go under the picture, or beside it, not over it. */
	@container canvas-area (max-width: 600px) {
		.zoom-controls.moving { left: 62px; transform: none; }
		.canvas-corner-right.moving { max-width: calc(100% - 226px); }
	}
	@container canvas-area (max-width: 435px) {
		.canvas-corner-right.moving { max-width: 34px; }
	}
	/* A low window with the list beside the picture. */
	@container canvas-area (max-width: 435px) and (max-height: 215px) {
		.canvas-corner-right.moving { right: 10px; max-width: 74px; }
		.zoom-controls.moving { bottom: 2px; }
	}
	.zoom-reset { border-left: 1px solid var(--border) !important; font-size: var(--ui-font-size-11) !important; color: var(--floating-control-muted) !important; }
	.download-icon {
		width: 14px;
		height: 14px;
		fill: none;
		stroke: currentColor;
		stroke-width: 2;
		stroke-linecap: round;
		stroke-linejoin: round;
		flex: 0 0 auto;
		display: block;
		transform: translateY(0.5px);
	}
	/* The export menu hangs off the corner controls, so it opens upward from a
	   button that sits at the bottom of the canvas. */
	.canvas-export { position: relative; display: inline-flex; }
	@media (max-width: 720px) {
		.instruction-caption {
			left: 10%;
			right: 10%;
			bottom: 58px;
			font-size: var(--ui-font-size-13);
		}
		.instruction-caption.vertical { top: 50px; right: auto; bottom: 56px; left: var(--caption-nav-space); max-width: min(46%, 12em, calc(50% - var(--caption-nav-space) - 24px)); }
		.instruction-caption.vertical.caption-right { right: var(--caption-nav-space); left: auto; }
	}
</style>
