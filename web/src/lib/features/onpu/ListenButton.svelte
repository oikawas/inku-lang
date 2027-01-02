<script lang="ts">
	// Listen, pause and resume on the canvas's right corner row.
	// The player lives as long as this button does.
	import { onDestroy, getContext, onMount } from 'svelte';
	import { base } from '$app/paths';
	import { t } from '$lib/i18n/index.svelte';
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import Tooltip from '$lib/components/Tooltip.svelte';
	import { pageApiFetch } from '$lib/transport/page-api-fetch';
	import { ONPU_WEB_BUILD } from './build.generated';
	import { formatOnpuPosition, OnpuPlayer, type AudioContextLike, type OnpuSnapshot, type WorkerLike } from './player';

	type Props = {
		/** The saved work on screen; null for an unsaved candidate or nothing drawn. */
		workId: string | null;
		/** Why Listen cannot start now (shown in its tooltip); null when it can. */
		blockedReason: string | null;
		developerMode: boolean;
	};

	let { workId, blockedReason, developerMode }: Props = $props();

	const assets = `${base}/${ONPU_WEB_BUILD.directory}`;
	const player = new OnpuPlayer({
		createContext: (options) => new AudioContext(options) as unknown as AudioContextLike,
		createWorker: () => new Worker(`${assets}/onpu-worker.js`) as unknown as WorkerLike,
		fetchOnpu: (id, signal) => pageApiFetch(`/api/history/${encodeURIComponent(id)}/onpu`, { signal }),
		// A path from the root: the Worker resolves it against its own script URL.
		wasmUrl: `${assets}/inku_onpu.wasm`,
		expected: ONPU_WEB_BUILD,
		setTimer: (action, ms) => setTimeout(action, ms),
		clearTimer: (handle) => clearTimeout(handle as ReturnType<typeof setTimeout>)
	});

	const sound = getContext<{ player?: OnpuPlayer }>('canvas-sound');
	onMount(() => {
		if (sound) sound.player = player;
		return () => { if (sound?.player === player) sound.player = undefined; };
	});
	let snapshot = $state<OnpuSnapshot>(player.snapshot);
	let loopFraction = $state<number | null>(null);
	const unsubscribe = player.subscribe((next) => (snapshot = next));

	// Another work on screen, or a candidate that is not saved: stop (Q7).
	$effect(() => {
		player.follow(workId);
	});

	const loading = $derived(snapshot.status === 'loading');
	const playing = $derived(snapshot.status === 'playing');
	const paused = $derived(snapshot.status === 'paused');
	const canSeek = $derived(developerMode && (playing || paused));

	// The rim follows the audio clock while the sound plays, in steps of a tenth of
	// a pixel. Only the developer's figures need every frame.
	const RIM_STEPS = 1000;
	$effect(() => {
		if (!playing && !paused && snapshot.status !== 'stopping') {
			loopFraction = null;
			return;
		}
		let frame = 0;
		const step = () => {
			const position = player.position();
			loopFraction = position === null || developerMode ? position : Math.round(position * RIM_STEPS) / RIM_STEPS;
			frame = requestAnimationFrame(step);
		};
		step();
		return () => cancelAnimationFrame(frame);
	});

	onDestroy(() => {
		unsubscribe();
		player.dispose();
	});

	function problemText(problem: OnpuSnapshot['problem']): string {
		switch (problem) {
			case 'unavailable': return t().onpuUnavailable;
			case 'busy': return t().onpuBusy;
			case 'reload': return t().onpuReloadPage;
			case 'audio': return t().onpuAudioUnavailable;
			default: return t().onpuLoadFailed;
		}
	}

	const showsError = $derived(snapshot.status === 'error' && snapshot.workId === workId);
	const buttonLabel = $derived(loading ? t().canvasListenStop
		: playing ? t().canvasListenPause : paused ? t().canvasListenResume : t().canvasListen);
	const tooltip = $derived(
		loading ? t().tooltipCanvasListenStop
			: playing ? t().tooltipCanvasListenPause
				: blockedReason ?? (paused ? t().tooltipCanvasListenResume
					: showsError ? problemText(snapshot.problem) : t().tooltipCanvasListen)
	);
	// What the screen reader is told; polite, so it waits for a pause.
	const liveText = $derived.by(() => {
		if (showsError) return problemText(snapshot.problem);
		switch (snapshot.notice) {
			case 'loading': return t().onpuPreparing;
			case 'playing': return t().onpuPlaying;
			case 'paused': return t().onpuPaused;
			case 'resumed': return t().onpuResumed;
			case 'stopped': return t().onpuStopped;
			case 'interrupted': return t().onpuInterrupted;
			default: return '';
		}
	});

	const RIM = 2 * Math.PI * 16;

	function press(event: MouseEvent) {
		event.stopPropagation();
		if (loading) player.stop();
		else if (playing) player.pause();
		else if (workId && !blockedReason) {
			if (paused) player.resume();
			else player.play(workId);
		}
	}
</script>

<Tooltip placement="top-left" text={tooltip}>
	<button
		type="button"
		class="canvas-listen-btn"
		class:active={loading || playing}
		class:failed={showsError}
		disabled={!loading && !playing && (!workId || !!blockedReason)}
		aria-label={buttonLabel}
		onclick={press}
	>
		{#if loopFraction !== null}
			<svg class="listen-rim" viewBox="0 0 34 34" aria-hidden="true">
				<circle cx="17" cy="17" r="16" stroke-dasharray="{RIM * loopFraction} {RIM}" />
			</svg>
		{/if}
		<InkuIcon name={loading || playing ? 'btn-onpu-pause' : 'btn-onpu-play'} />
	</button>
</Tooltip>
{#if canSeek}
	<Tooltip placement="top-left" text={t().onpuSeekBeforeSeam}>
		<button
			type="button"
			class="canvas-listen-seam-btn"
			aria-label={t().onpuSeekBeforeSeam}
			onclick={(event) => {
				event.stopPropagation();
				player.skipToSeam();
			}}
		>
			<InkuIcon name="btn-onpu-last-10" />
		</button>
	</Tooltip>
	<Tooltip placement="top-left" text={t().onpuSeekForward}>
		<button
			type="button"
			class="canvas-listen-seam-btn"
			aria-label={t().onpuSeekForward}
			onclick={(event) => {
				event.stopPropagation();
				player.skipForward();
			}}
		>
			<InkuIcon name="btn-onpu-forward-10" />
		</button>
	</Tooltip>
	<span class="canvas-listen-position">{formatOnpuPosition(loopFraction ?? 0, snapshot.cycleLength)}</span>
{/if}
<span class="listen-live" role="status" aria-live="polite">{liveText}</span>

<style>
	/* The canvas's round floating controls (CanvasArtworkWorkspace's
	   .canvas-icon-btn, scoped there), drawn the same here. */
	.canvas-listen-btn,
	.canvas-listen-seam-btn {
		position: relative;
		width: 34px;
		height: 34px;
		border: 1px solid var(--border2);
		border-radius: 999px;
		background: var(--floating-control-bg);
		color: var(--floating-control-fg);
		box-shadow: 0 1px 6px rgba(0, 0, 0, 0.1);
		cursor: pointer;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		padding: 0;
	}
	.canvas-listen-position {
		padding: 3px 7px;
		border-radius: 999px;
		background: var(--floating-control-bg);
		color: var(--floating-control-fg);
		font-size: var(--ui-font-size-11, 11px);
		font-variant-numeric: tabular-nums;
		white-space: nowrap;
	}
	.canvas-listen-btn:hover:not(:disabled),
	.canvas-listen-btn.active,
	.canvas-listen-seam-btn:hover {
		background: var(--floating-control-hover);
		border-color: rgba(77, 95, 134, 0.45);
	}
	.canvas-listen-btn:disabled {
		background: var(--floating-control-disabled-bg);
		color: var(--floating-control-muted);
		cursor: not-allowed;
	}
	.canvas-listen-btn:focus-visible,
	.canvas-listen-seam-btn:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}
	.canvas-listen-btn.failed :global(.inku-icon) {
		opacity: 0.6;
	}
	.listen-rim {
		position: absolute;
		inset: -1px;
		width: 34px;
		height: 34px;
		transform: rotate(-90deg);
		fill: none;
		stroke: var(--accent);
		stroke-width: 1.6;
		pointer-events: none;
	}
	.listen-live {
		position: absolute;
		width: 1px;
		height: 1px;
		padding: 0;
		margin: -1px;
		overflow: hidden;
		clip: rect(0, 0, 0, 0);
		white-space: nowrap;
		border: 0;
	}
</style>
