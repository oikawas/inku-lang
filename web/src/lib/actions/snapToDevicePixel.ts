// Pulls an element onto the screen's pixel grid after layout (the author,
// 2026-12-06). The status line's icons are drawn so that 16 CSS px map onto
// whole device pixels, but where a row puts them has a fraction (line height,
// the em lift, the width of the words before them). This measures the fraction
// and shifts the element by less than one device pixel with `translate`, which
// leaves the flex flow alone. One shared set of observers serves every element.

/** The shift that puts a coordinate v (CSS px) on a device pixel: round(v * dpr) / dpr - v. */
export function snapOffset(v: number, dpr: number): number {
	if (!Number.isFinite(v) || !Number.isFinite(dpr) || dpr <= 0) return 0;
	const shift = Math.round(v * dpr) / dpr - v;
	return Math.round(shift * 1e6) / 1e6;
}

// The status line keeps its own small container (its row and that row's children).
const CONTAINER_SELECTOR = '.render-meta-fields, .render-meta-strip';

type Walker = { parentElement: Walker | null; children: ArrayLike<Walker> };

/**
 * What to watch so that a change above an element re-measures it (the author,
 * 2026-12-06): the element's ancestors up to and including the nearest one that
 * scrolls, and the children of each of them. A box above the element that grows
 * (a textarea, an opened details) is a child of one of those ancestors, so its
 * resize reaches the observer; the scrolling element's own children include the
 * panel's scrolling content. Without a scrolling ancestor it stops at the root.
 */
export function collectWatchTargets<T extends Walker>(start: T, isScroller: (el: T) => boolean): T[] {
	const out: T[] = [];
	let node = start.parentElement as T | null;
	while (node) {
		out.push(node);
		for (const child of Array.from(node.children) as T[]) out.push(child);
		if (isScroller(node)) break;
		node = node.parentElement as T | null;
	}
	return out;
}

function isScrollingBox(el: Element): boolean {
	const overflowY = getComputedStyle(el).overflowY;
	return overflowY === 'auto' || overflowY === 'scroll' || overflowY === 'overlay';
}

type Placed = { x: number; y: number };
const placed = new Map<SVGElement, Placed>();
let watched = new WeakSet<Element>();
let walked = new WeakSet<Element>();
let ro: ResizeObserver | null = null;
let frame = 0;
let dprQuery: MediaQueryList | null = null;

function schedule(): void {
	if (frame || typeof requestAnimationFrame !== 'function') return;
	frame = requestAnimationFrame(() => {
		frame = 0;
		measure();
	});
}

function measure(): void {
	const dpr = window.devicePixelRatio || 1;
	// Read every position first, then write, so the writes do not move the reads.
	const next: [SVGElement, Placed][] = [];
	for (const [el, current] of placed) {
		const rect = el.getBoundingClientRect();
		next.push([el, { x: snapOffset(rect.left - current.x, dpr), y: snapOffset(rect.top - current.y, dpr) }]);
		if (ro) {
			const box = el.closest(CONTAINER_SELECTOR);
			// The status line's own container, as before; any other place walks up to the scrolling box.
			const targets = box ? [box, ...Array.from(box.children)] : walked.has(el) ? [] : collectWatchTargets<Element>(el, isScrollingBox);
			walked.add(el);
			for (const target of targets) {
				if (!watched.has(target)) {
					watched.add(target);
					ro.observe(target);
				}
			}
		}
	}
	for (const [el, shift] of next) {
		placed.set(el, shift);
		el.style.translate = shift.x === 0 && shift.y === 0 ? '' : `${shift.x}px ${shift.y}px`;
	}
}

function watchDpr(): void {
	dprQuery?.removeEventListener('change', onDprChange);
	dprQuery = window.matchMedia(`(resolution: ${window.devicePixelRatio || 1}dppx)`);
	dprQuery.addEventListener('change', onDprChange);
}

function onDprChange(): void {
	watchDpr();
	schedule();
}

function start(): void {
	ro = typeof ResizeObserver === 'function' ? new ResizeObserver(schedule) : null;
	window.addEventListener('resize', schedule);
	watchDpr();
	void document.fonts?.ready.then(schedule);
}

function stop(): void {
	ro?.disconnect();
	ro = null;
	watched = new WeakSet<Element>();
	walked = new WeakSet<Element>();
	window.removeEventListener('resize', schedule);
	dprQuery?.removeEventListener('change', onDprChange);
	dprQuery = null;
	if (frame) cancelAnimationFrame(frame);
	frame = 0;
}

export function snapToDevicePixel(node: SVGElement) {
	if (typeof window === 'undefined') return {};
	if (placed.size === 0) start();
	placed.set(node, { x: 0, y: 0 });
	schedule();
	return {
		destroy() {
			placed.delete(node);
			node.style.translate = '';
			if (placed.size === 0) stop();
		}
	};
}
