// How far a tooltip bubble moves sideways so it stays inside the box that
// would clip it (the nearest scrolling or overflow-hidden ancestor, and the
// window). Pure so it can be tested without a DOM.

export type HorizontalSpan = { left: number; right: number };

/** The sideways shift, in px, that brings `bubble` inside `bounds` less
 * `margin` on each side. 0 when it already fits. When the bubble is wider than
 * the room, its left edge is kept in view, since the text starts there. */
export function tooltipShiftX(bubble: HorizontalSpan, bounds: HorizontalSpan, margin = 4): number {
	const min = bounds.left + margin;
	const max = bounds.right - margin;
	if (bubble.left < min) return min - bubble.left;
	if (bubble.right > max) return Math.max(max - bubble.right, min - bubble.left);
	return 0;
}

/** The horizontal span left visible by every clipping ancestor of `from` and
 * by the window. */
export function visibleSpan(from: Element): HorizontalSpan {
	let left = 0;
	let right = document.documentElement.clientWidth || window.innerWidth;
	for (let el = from.parentElement; el && el !== document.body; el = el.parentElement) {
		const style = getComputedStyle(el);
		const clips = style.overflowX !== 'visible' || /\b(paint|strict|content)\b/.test(style.contain);
		if (!clips) continue;
		const rect = el.getBoundingClientRect();
		const inner = rect.left + el.clientLeft;
		left = Math.max(left, inner);
		right = Math.min(right, inner + (el.clientWidth || rect.width));
	}
	return { left, right };
}
