<script lang="ts">
	// Over the saved picture while its things are moved: the pointer, the moved
	// picture, and the frame of the thing pointed at or held.
	import type { CanvasViewport } from '../canvas/viewport-state.svelte';
	import { isTextOrControl } from './keys';
	import { pieceOf, STILL, type GrabPoint, type GrabUnit, type GrabWay } from './moves';
	import type { GrabSession } from './session.svelte';

	let { session, viewport }: { session: GrabSession; viewport: CanvasViewport } = $props();

	/** How far from a thing the pointer still takes it, in pixels: the phones' finger, in points. */
	const REACH = 14;
	/** Less than this is a press, not a pull. */
	const SLOP = 3;

	let layer: HTMLDivElement;
	let space = $state(false);
	let panning = $state(false);
	let pressed: { id: number; at: GrabPoint; x: number; y: number; pulled: boolean } | null = null;

	function paper(event: PointerEvent): { at: GrabPoint; reach: number } {
		// The box's rectangle already carries the zoom and the pan.
		const rect = layer.getBoundingClientRect();
		return { at: { x: (event.clientX - rect.left) / rect.width, y: (event.clientY - rect.top) / rect.height }, reach: REACH / Math.min(rect.width, rect.height) };
	}

	function pan(event: PointerEvent): void {
		viewport.startDrag({ button: 0, clientX: event.clientX, clientY: event.clientY, pointerId: event.pointerId, currentTarget: layer, preventDefault: () => {} }, true);
		panning = viewport.dragging;
	}

	function down(event: PointerEvent): void {
		event.stopPropagation();
		if (event.button !== 0 || !event.isPrimary || pressed) return;
		if (space || (session.phase === 'on' && !session.canMove)) { pan(event); return; }
		const { at, reach } = paper(event);
		if (!session.down(at, reach, (still) => {
			if (still && viewport.canPan && latest) { pressed = null; pan(latest); }
			else session.notice = { kind: 'nothingHere' };
		})) return;
		event.preventDefault();
		latest = event;
		pressed = { id: event.pointerId, at, x: event.clientX, y: event.clientY, pulled: false };
		layer.setPointerCapture(event.pointerId);
	}

	let latest: PointerEvent | null = null;
	function move(event: PointerEvent): void {
		if (panning) { event.stopPropagation(); viewport.moveDrag(event); return; }
		const { at, reach } = paper(event);
		if (!pressed) { if (event.pointerType !== 'touch') session.hover(at, reach); return; }
		if (event.pointerId !== pressed.id) return;
		latest = event;
		pressed.pulled ||= Math.hypot(event.clientX - pressed.x, event.clientY - pressed.y) > SLOP;
		if (pressed.pulled) session.drag({ dx: at.x - pressed.at.x, dy: at.y - pressed.at.y });
	}

	function up(event: PointerEvent, cancelled = false): void {
		if (panning) { event.stopPropagation(); panning = false; viewport.endDrag(event); return; }
		if (event.pointerId !== pressed?.id) return;
		pressed = null;
		session.lift(cancelled);
	}

	const framed = $derived.by((): { box: readonly [number, number, number, number]; way: GrabWay; rest: boolean } | null => {
		const { held, pointed, chosen, total, dragging } = session;
		const box = (unit: GrabUnit) => (unit.together ?? unit.alone)!.box;
		if (dragging && held) return { box: pieceOf(held).box, way: total, rest: false };
		const other = pointed ?? (chosen?.id === held?.unit.id ? null : chosen);
		if (other?.alone && other.id !== held?.unit.id) return { box: box(other), way: STILL, rest: false };
		// Put down: only while the band asks what moves together with it.
		if (!held || (!pointed && !session.settling && !session.showsScope)) return null;
		return { box: pieceOf(held).box, way: total, rest: !pointed && !session.settling };
	});
	const shift = (way: GrabWay) => `translate(${way.dx * 100}%, ${way.dy * 100}%)`;
</script>

<svelte:window
	onkeydown={(event) => {
		if (event.code !== 'Space' || isTextOrControl(event.target)) return;
		event.preventDefault();
		space = true;
	}}
	onkeyup={(event) => { if (event.code === 'Space') space = false; }}
	onblur={() => (space = false)}
/>

<div
	bind:this={layer}
	class="grab-layer"
	class:over={!!session.pointed && !space}
	class:dragging={session.dragging || panning}
	class:pans={space && viewport.canPan}
	class:back={session.goingBack}
	style:--px="calc(1px / {viewport.actualZoom})"
	role="presentation"
	data-grab={session.phase}
	onpointerdown={down}
	onpointermove={move}
	onpointerup={(event) => up(event)}
	onpointercancel={(event) => up(event, true)}
	onlostpointercapture={(event) => up(event, true)}
	onpointerleave={() => { if (!pressed && !panning) session.hover(null); }}
	ondragstart={(event) => event.preventDefault()}
>
	{#if session.layers}
		{@const { below, held, above, drawnAt } = session.layers}
		{#if below}<img src={below.url} alt="" decoding="sync" draggable="false" />{/if}
		{#if held}
			<img class="moving" src={held.url} alt="" decoding="sync" draggable="false"
				style:transform={shift({ dx: session.total.dx - drawnAt.dx, dy: session.total.dy - drawnAt.dy })} />
		{/if}
		{#if above}<img src={above.url} alt="" decoding="sync" draggable="false" />{/if}
	{:else if session.whole}
		<img src={session.whole.url} alt="" decoding="sync" draggable="false" />
	{/if}
	{#if framed && !session.layers && session.phase === 'on'}
		{@const [left, top, right, bottom] = framed.box}
		<div class="grab-frame" class:rest={framed.rest} style:transform={shift(framed.way)}>
			<div style="left: {left * 100}%; top: {top * 100}%; width: {(right - left) * 100}%; height: {(bottom - top) * 100}%;"></div>
		</div>
	{/if}
</div>

<style>
	.grab-layer { position: absolute; inset: 0; z-index: 2; touch-action: none; user-select: none; -webkit-user-select: none; }
	.grab-layer.over, .grab-layer.pans { cursor: grab; }
	.grab-layer.dragging { cursor: grabbing; }
	img { position: absolute; inset: 0; width: 100%; height: 100%; display: block; pointer-events: none; }
	/* A layer of its own: without it the browser paints the whole drawing again at every step (measured 2026-12-25). */
	.moving {
		will-change: transform;
		filter: drop-shadow(0 0 var(--px) #fff) drop-shadow(0 0 calc(3 * var(--px)) var(--grab-glow));
	}
	/* The paper is light in either theme, so its marks are the same in both. */
	.grab-layer { --grab-glow: #2f6fd0; }
	.grab-frame { position: absolute; inset: 0; pointer-events: none; }
	.grab-frame > div {
		position: absolute;
		box-sizing: border-box;
		min-width: calc(6 * var(--px));
		min-height: calc(6 * var(--px));
		border: calc(2 * var(--px)) solid var(--grab-glow);
		border-radius: calc(8 * var(--px));
		box-shadow: 0 0 0 var(--px) #fffc, 0 0 calc(10 * var(--px)) var(--grab-glow);
	}
	/* The thing moved last, which the band's two choices act on. */
	.grab-frame.rest > div { border-width: var(--px); border-style: dashed; box-shadow: none; opacity: 0.75; }
	.back .moving { transition: transform 0.2s ease-out; }
	@media (prefers-reduced-motion: reduce) {
		.back .moving { transition: none; }
	}
</style>
