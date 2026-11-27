<script lang="ts">
	/**
	 * The single "drawing in progress" indicator.
	 *
	 * Every running operation (single draw, batch, demo, DDL editor, lineage
	 * edit, variations, model comparison, AI refinement) renders this
	 * component, so the mascot, the model line, the elapsed/token line and the
	 * stop button keep one shape and one set of dimensions.
	 *
	 * `variant="bar"` is a standalone block inside a panel. `variant="inline"`
	 * sits at the right end of an existing button row (dialog footers, the
	 * comparison panel heads) and therefore carries no frame of its own.
	 */
	import IncuMascot from './IncuMascot.svelte';
	import YuragiMascot from './YuragiMascot.svelte';
	import StopButton from './StopButton.svelte';
	import { getLang, t } from '$lib/i18n/index.svelte';
	import { getMascot } from '$lib/mascot.svelte';
	import { providerAttemptText, type ProviderAttemptCount } from '$lib/paintStream';
	import type { PaintProgressEvent } from '$lib/paintStream';
	import { currentWork, finishedText, tokenCount, type LawNamer } from '$lib/runProgress';
	import { colorLawName, lawName } from '$lib/features/composition-record/composition-names';

	type Props = {
		label: string;
		variant?: 'bar' | 'inline';
		/** Interpretation-stage model. Shown together with `stage2Model`. */
		stage1Model?: string | null;
		/** Rendering-stage model. */
		stage2Model?: string | null;
		/** Single model name, used instead of the stage pair (comparison runs). */
		model?: string | null;
		elapsedMs?: number | null;
		/** Concurrent-job progress. Shown in the meta line when total > 1. */
		progressDone?: number | null;
		progressTotal?: number | null;
		/** The model call being waited on, when the run reports one. */
		attempt?: ProviderAttemptCount | null;
		progress?: PaintProgressEvent | null;
		tokensIn?: number | null;
		tokensOut?: number | null;
		stopLabel?: string;
		/** A short line under the stop button (batches say they can be resumed). */
		stopNote?: string | null;
		onStop?: (() => void) | null;
		children?: import('svelte').Snippet;
	};

	let {
		label,
		variant = 'bar',
		stage1Model = null,
		stage2Model = null,
		model = null,
		elapsedMs = null,
		progressDone = null,
		progressTotal = null,
		attempt = null,
		progress = null,
		tokensIn = null,
		tokensOut = null,
		stopLabel,
		stopNote = null,
		onStop = null,
		children
	}: Props = $props();

	// The finished stages name their main law by name (2026-11-13).
	const lawNamer = $derived.by((): LawNamer => {
		const isJapanese = getLang() === 'ja';
		return { law: (code) => lawName(code, isJapanese), colorLaw: (code) => colorLawName(code, isJapanese) };
	});

	const modelLine = $derived.by(() => {
		if (model) return model;
		if (stage1Model && stage2Model) {
			if (stage1Model === stage2Model) return stage1Model;
			return `${t().runStatusStage1} ${stage1Model} ／ ${t().runStatusStage2} ${stage2Model}`;
		}
		return stage1Model || stage2Model || '';
	});
	// The label is a single ellipsized line, so progress goes in the meta line
	// where it stays visible in narrow panels.
	const progressText = $derived(
		progressDone !== null && progressTotal !== null && progressTotal > 1
			? t().runStatusProgress(progressDone, progressTotal)
			: ''
	);
	const attemptText = $derived(providerAttemptText(attempt, t()));
	const elapsedText = $derived(
		elapsedMs === null ? '' : t().runStatusElapsed((elapsedMs / 1000).toFixed(1))
	);
	const tokenText = $derived(
		t().runStatusTokens(
			tokenCount(tokensIn),
			tokenCount(tokensOut)
		)
	);
</script>

<div class="run-status" class:inline={variant === 'inline'} class:has-progress={!!progress} aria-live="polite">
	<div class="run-mascot">
		{#if getMascot() === 'yuragi'}<YuragiMascot />{:else}<IncuMascot />{/if}
	</div>
	<div class="run-info">
		{#if progress}
			{#if modelLine}<span class="run-model run-ellipsis">{modelLine}</span>{/if}
			{#each progress.run_progress.finished as item}
				{@const tokens = progress.stage_tokens[item.action]}
				<span class="run-stage">
					<span class="run-ellipsis">✓ {finishedText(item, t(), lawNamer)}</span>
					{#if tokens}<span class="run-stage-tokens">{t().runStatusStageTokens(tokenCount(tokens.input_tokens), tokenCount(tokens.output_tokens))}</span>{/if}
				</span>
			{/each}
			<span class="run-label">… {currentWork(progress.run_progress.current, label, attempt, t())}</span>
		{:else}
			<span class="run-label">{label}</span>
			{#if modelLine}<span class="run-model">{modelLine}</span>{/if}
		{/if}
		<span class="run-meta" class:run-meta-log={progress}>
			{#if progressText}<span class="run-progress">{progressText}</span>{/if}
			{#if attemptText}<span class:run-progress={(attempt?.attempt ?? 1) > 1}>{attemptText}</span>{/if}
			{#if elapsedText}<span>{elapsedText}</span>{/if}
			{#if progress?.received_bytes != null}<span>{t().runStatusReceived(String(Math.floor(progress.received_bytes / 1024)))}</span>{/if}
			{#if !progress}<span>{tokenText}</span>{/if}
		</span>
		{#if progress}
			<span class="run-detail run-total">
				{progress.total.unreported_sends ? t().runStatusPartialTokens(tokenCount(progress.total.input_tokens), tokenCount(progress.total.output_tokens)) : t().runStatusTotalTokens(tokenCount(progress.total.input_tokens), tokenCount(progress.total.output_tokens))}
			</span>
		{/if}
	</div>
	{#if children}<div class="run-extra">{@render children()}</div>{/if}
	{#if onStop && stopNote}
		<div class="run-stop">
			<StopButton onclick={onStop}>{stopLabel ?? t().stopBtn}</StopButton>
			<span class="run-stop-note">{stopNote}</span>
		</div>
	{:else if onStop}<StopButton onclick={onStop}>{stopLabel ?? t().stopBtn}</StopButton>{/if}
</div>

<style>
	.run-status {
		display: flex;
		align-items: center;
		gap: 10px;
		min-height: 46px;
		padding: 6px 8px;
		border: 1px solid var(--border2);
		border-radius: var(--r);
		background: var(--panel);
		min-width: 0;
	}
	.run-status.inline {
		flex: 0 0 auto;
		margin-left: auto;
		min-height: 0;
		padding: 0;
		border: 0;
		background: transparent;
	}
	.run-status.inline.has-progress { flex: 0 1 auto; }
	.run-mascot {
		flex: 0 0 auto;
		display: flex;
		align-items: center;
		justify-content: center;
	}
	.run-info {
		flex: 1 1 auto;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 2px;
	}
	.run-status.inline .run-info {
		flex: 0 0 auto;
		align-items: flex-end;
		text-align: right;
	}
	.run-status.inline.has-progress .run-info { flex: 1 1 auto; align-items: stretch; }
	.run-label {
		font-size: var(--ui-font-size-12);
		font-weight: 600;
		color: var(--fg);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.run-model {
		font-size: var(--ui-font-size-11);
		color: var(--fg3);
		line-height: 1.35;
		overflow-wrap: anywhere;
	}
	.run-meta {
		display: flex;
		gap: 8px;
		font-size: var(--ui-font-size-11);
		color: var(--fg3);
		font-variant-numeric: tabular-nums;
		flex-wrap: wrap;
	}
	.run-detail { font-size: var(--ui-font-size-11); color: var(--fg3); overflow-wrap: anywhere; }
	.run-ellipsis { min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
	.run-stage { display: flex; gap: 8px; min-width: 0; font-size: var(--ui-font-size-11); color: var(--fg3); }
	.run-stage-tokens { flex: 0 0 auto; margin-left: auto; white-space: nowrap; font-variant-numeric: tabular-nums; }
	.run-meta-log { flex-wrap: wrap; min-width: 0; }
	.run-meta-log > span { flex: 0 1 auto; min-width: 0; max-width: 100%; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
	.run-total { text-align: right; white-space: nowrap; font-variant-numeric: tabular-nums; }
	.run-status.inline .run-meta {
		justify-content: flex-end;
	}
	.run-progress {
		color: var(--fg2);
		font-weight: 600;
	}
	.run-extra {
		flex: 0 0 auto;
		display: flex;
		align-items: center;
	}
	.run-stop {
		flex: 0 0 auto;
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 3px;
	}
	.run-stop-note { font-size: var(--ui-font-size-10); color: var(--fg3); white-space: nowrap; }
	.run-status :global(.stop-btn) {
		flex: 0 0 auto;
		width: auto;
		min-width: 0;
		padding: 7px 14px;
		font-size: var(--ui-font-size-13);
		letter-spacing: 0.06em;
	}
</style>
