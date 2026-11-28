<script lang="ts">
	import { t } from '$lib/i18n/index.svelte';
	import { fallbackSvgSrc, thumbnailConditions, thumbnailSrc } from '$lib/thumbnailSource';
	import { composeFallbackReason, hasFallbackMark } from '$lib/composeFallback';
	import { svgImage } from '$lib/svgImage';
	import { thumbnailSvgQueue } from '$lib/features/library/svg-queue';
	import type { HistoryItem as StoredHistoryItem } from '$lib/historyManagerState.svelte';
	// The fields this card reads, from the one HistoryItem (11-28 review F,
	// W2-09). interpret_fallback and compose_fallback are why Stage 1 and Stage 2
	// used their fallbacks; see lib/composeFallback.ts.
	type HistoryItem = Pick<StoredHistoryItem, 'id' | 'svg' | 'at' | 'render_hash' | 'interpret_fallback' | 'compose_fallback'>;

	type Size = 'strip' | 'manager' | 'mini';

	type Props = {
		item: HistoryItem;
		size?: Size;
	};

	let { item, size = 'strip' }: Props = $props();

	// A work has no thumbnail until one has been baked for it, and the one on
	// screen the moment it is drawn never does. Missing is answered with 404, so
	// the picture that is already in hand is what gets drawn instead.
	let thumbMissing = $state(false);
	const pngSrc = $derived(thumbMissing ? null : thumbnailSrc(item, thumbnailConditions()));
	// A listing does not carry the SVG, so a work with no thumbnail yet -- one
	// saved a moment ago -- fetches its stored drawing instead of staying blank.
	let fetchedSvg = $state('');
	let host = $state<HTMLElement | null>(null);
	let visible = $state(false);

	$effect(() => {
		item.id; item.render_hash;
		thumbMissing = false;
		fetchedSvg = '';
	});

	$effect(() => {
		if (!host) return;
		const observer = new IntersectionObserver((entries) => { visible = !!entries[0]?.isIntersecting; });
		observer.observe(host);
		return () => { observer.disconnect(); visible = false; };
	});

	$effect(() => {
		const src = thumbMissing && visible ? fallbackSvgSrc(item) : null;
		if (!src) return;
		const controller = new AbortController();
		void thumbnailSvgQueue.load(src, controller.signal).then((svg) => {
			if (!controller.signal.aborted) fetchedSvg = svg;
		}).catch(() => {});
		return () => controller.abort();
	});

	function onThumbMissing(): void {
		thumbMissing = true;
	}

	// One mark for both layers, worded so it names the one that fell. The
	// condition itself lives in $lib/composeFallback so this and the canvas
	// badge cannot drift into disagreeing about the same work.
	const fallbackMarkLabel = $derived(
		[
			item.interpret_fallback ? t().interpretFallbackBadge : null,
			composeFallbackReason(item.compose_fallback) ? t().composeFallbackBadge : null
		].filter(Boolean).join(' / ')
	);
</script>

<div bind:this={host} class="history-thumbnail" class:strip={size === 'strip'} class:manager={size === 'manager'} class:mini={size === 'mini'}>
	{#if hasFallbackMark(item)}
		<span class="thumb-fallback-mark" title={fallbackMarkLabel} aria-label={fallbackMarkLabel}></span>
	{/if}
	{#if pngSrc}
		<img src={pngSrc} alt="" loading="lazy" decoding="async" onerror={() => void onThumbMissing()} />
	{:else}
		<img use:svgImage={item.svg || fetchedSvg} alt="" decoding="async" />
	{/if}
</div>

<style>
	.thumb-fallback-mark {
		position: absolute;
		top: 3px;
		right: 3px;
		z-index: 2;
		width: 7px;
		height: 7px;
		border: 1px solid #6b4410;
		border-radius: 50%;
		background: #e0a850;
	}
	.history-thumbnail {
		position: relative;
		overflow: hidden;
		overflow: clip;
		clip-path: inset(0);
		contain: paint;
		background: var(--panel);
	}
	.history-thumbnail.strip {
		width: 82px;
		height: 58px;
	}
	.history-thumbnail.manager {
		width: 100%;
		aspect-ratio: 82 / 58;
		height: auto;
	}
	.history-thumbnail.mini {
		width: 48px;
		height: 36px;
		border: 1px solid var(--border);
	}
	/* `contain` preserves the artwork's aspect ratio for both PNG thumbnails and
	   Blob-backed SVG fallbacks. A work does not change shape between sources. */
	.history-thumbnail img {
		width: 100%;
		height: 100%;
		display: block;
		object-fit: contain;
	}
</style>
