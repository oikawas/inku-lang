<script lang="ts">
	// Listen / Stop on the canvas's right corner row (music-core S5, PLAN §13.1).
	//
	// One button that turns into the other: a triangle to Listen, a square to
	// Stop, never the two side by side. Its thin rim shows where in the loop
	// the sound is. The player lives as long as this button does, so leaving
	// the canvas tab, closing the screen and signing out (which unmounts the
	// page) all stop the sound.
	import { onDestroy } from 'svelte';
	import { base } from '$app/paths';
	import { t } from '$lib/i18n/index.svelte';
	import Tooltip from '$lib/components/Tooltip.svelte';
	import { pageApiFetch } from '$lib/transport/page-api-fetch';
	import { ONPU_WEB_BUILD } from './build.generated';
	import { OnpuPlayer, type AudioContextLike, type OnpuSnapshot, type WorkerLike } from './player';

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

	let snapshot = $state<OnpuSnapshot>(player.snapshot);
	let loopFraction = $state<number | null>(null);
	const unsubscribe = player.subscribe((next) => (snapshot = next));

	// Another work on screen, or a candidate that is not saved: stop (Q7).
	$effect(() => {
		player.follow(workId);
	});

	const sounding = $derived(snapshot.status === 'loading' || snapshot.status === 'playing');

	// The rim follows the audio clock while the sound plays.
	$effect(() => {
		if (snapshot.status !== 'playing' && snapshot.status !== 'stopping') {
			loopFraction = null;
			return;
		}
		let frame = 0;
		const step = () => {
			loopFraction = player.position();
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
	const tooltip = $derived(
		sounding
			? t().tooltipCanvasListenStop
			: blockedReason ?? (showsError ? problemText(snapshot.problem) : t().tooltipCanvasListen)
	);
	// What the screen reader is told; polite, so it waits for a pause.
	const liveText = $derived(
		showsError
			? problemText(snapshot.problem)
			: snapshot.notice === 'loading'
				? t().onpuPreparing
				: snapshot.notice === 'playing'
					? t().onpuPlaying
					: snapshot.notice === 'stopped'
						? t().onpuStopped
						: snapshot.notice === 'interrupted'
							? t().onpuInterrupted
							: ''
	);

	const RIM = 2 * Math.PI * 16;

	function press(event: MouseEvent) {
		event.stopPropagation();
		if (sounding) player.stop();
		else if (workId && !blockedReason) player.play(workId);
	}
</script>

<Tooltip placement="top-left" text={tooltip}>
	<button
		type="button"
		class="canvas-listen-btn"
		class:active={sounding}
		class:failed={showsError}
		disabled={!sounding && (!workId || !!blockedReason)}
		aria-pressed={sounding}
		aria-label={sounding ? t().canvasListenStop : t().canvasListen}
		onclick={press}
	>
		{#if loopFraction !== null}
			<svg class="listen-rim" viewBox="0 0 34 34" aria-hidden="true">
				<circle cx="17" cy="17" r="16" stroke-dasharray="{RIM * loopFraction} {RIM}" />
			</svg>
		{/if}
		<svg class="listen-mark" viewBox="0 0 24 24" aria-hidden="true">
			{#if sounding}
				<rect x="7" y="7" width="10" height="10" rx="1.5" />
			{:else}
				<path d="M8.5 6.2v11.6L18 12z" />
			{/if}
		</svg>
	</button>
</Tooltip>
{#if developerMode && snapshot.status === 'playing'}
	<Tooltip placement="top-left" text={t().onpuSeekBeforeSeam}>
		<button
			type="button"
			class="canvas-listen-seam-btn"
			aria-label={t().onpuSeekBeforeSeam}
			onclick={(event) => {
				event.stopPropagation();
				player.skipToSeam();
			}}
		>−10s</button>
	</Tooltip>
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
	.canvas-listen-btn.failed .listen-mark {
		opacity: 0.6;
	}
	.listen-mark {
		width: 18px;
		height: 18px;
		fill: currentColor;
		stroke: none;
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
	.canvas-listen-seam-btn {
		font-family: inherit;
		font-size: var(--ui-font-size-11, 11px);
		font-weight: 600;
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
