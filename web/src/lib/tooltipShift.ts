// Where a tooltip bubble goes: beside its control, inside the window. The bubble is
// drawn in the browser's top layer, so the window is the only thing that can cut it.
// Pure so it can be tested without a DOM.

export type Span = { start: number; end: number };
export type Box = { left: number; top: number; right: number; bottom: number };
export type Size = { width: number; height: number };
export type TooltipSide = 'top' | 'bottom' | 'left' | 'right';
export type TooltipPlacement = TooltipSide | 'bottom-left' | 'bottom-right' | 'top-left' | 'top-right';
export type PlacedTooltip = {
	left: number;
	top: number;
	/** The side of the control the bubble ended up on. */
	side: TooltipSide;
	/** Where the arrow stands along the bubble's edge, from its left or its top. */
	arrow: number;
};

/** The shift, in px, that brings `bubble` inside `bounds` less `margin` at each
 * end. 0 when it already fits. When the bubble is longer than the room, its start
 * is kept in view, since the text starts there. */
export function tooltipShift(bubble: Span, bounds: Span, margin = 4): number {
	const min = bounds.start + margin;
	const max = bounds.end - margin;
	if (bubble.start < min) return min - bubble.start;
	if (bubble.end > max) return Math.max(max - bubble.end, min - bubble.start);
	return 0;
}

const OPPOSITE: Record<TooltipSide, TooltipSide> = { top: 'bottom', bottom: 'top', left: 'right', right: 'left' };
/** Keeps the arrow on the straight part of the edge, clear of the rounded corner. */
const ARROW_INSET = 10;

/** `placement` says the side asked for and, after the dash, which way a bubble above
 * or below runs from its control. The side turns to the opposite one, and a bubble
 * beside its control to below or above it, when the window has no room there. */
export function placeTooltip(control: Box, bubble: Size, windowSize: Size, placement: TooltipPlacement, gap = 8, margin = 4): PlacedTooltip {
	const [asked, run] = placement.split('-') as [TooltipSide, 'left' | 'right' | undefined];
	const room: Record<TooltipSide, number> = {
		top: control.top - gap - margin - bubble.height,
		bottom: windowSize.height - control.bottom - gap - margin - bubble.height,
		left: control.left - gap - margin - bubble.width,
		right: windowSize.width - control.right - gap - margin - bubble.width,
	};
	const sides: TooltipSide[] = [asked, OPPOSITE[asked]];
	if (asked === 'left' || asked === 'right') sides.push('bottom', 'top');
	const side = sides.find((candidate) => room[candidate] >= 0)
		?? sides.reduce((best, candidate) => (room[candidate] > room[best] ? candidate : best));

	const middleX = (control.left + control.right) / 2;
	const middleY = (control.top + control.bottom) / 2;
	let left: number;
	let top: number;
	if (side === 'top' || side === 'bottom') {
		left = run === 'left' ? control.right - bubble.width : run === 'right' ? control.left : middleX - bubble.width / 2;
		top = side === 'top' ? control.top - gap - bubble.height : control.bottom + gap;
	} else {
		left = side === 'left' ? control.left - gap - bubble.width : control.right + gap;
		top = middleY - bubble.height / 2;
	}
	left = Math.round(left + tooltipShift({ start: left, end: left + bubble.width }, { start: 0, end: windowSize.width }, margin));
	top = Math.round(top + tooltipShift({ start: top, end: top + bubble.height }, { start: 0, end: windowSize.height }, margin));

	const along = side === 'top' || side === 'bottom' ? { at: middleX - left, length: bubble.width } : { at: middleY - top, length: bubble.height };
	return { left, top, side, arrow: Math.min(Math.max(along.at, ARROW_INSET), along.length - ARROW_INSET) };
}
