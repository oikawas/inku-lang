import { placeTooltip, type TooltipPlacement } from './tooltipShift';

/** How far the control may move under a shown bubble before the bubble lets go:
 * more than a control lifting under the pointer, less than one line of scrolling. */
const MOVED_PX = 4;
const PRESSABLE = 'button, a, input, select, textarea, summary, label, [role="button"]';

/**
 * Shows `bubble` over everything else while the pointer is on `control`, or the
 * keyboard's focus is in it. The bubble stays where it is in the document and only
 * its painting moves to the top layer (`popover="manual"`), so no ancestor cuts it,
 * a <dialog> it belongs to stays under it, and a rule on an ancestor still hides it.
 *
 * Pressing the control puts the bubble away: what the press opened is what the
 * author reads next. `textChanged` brings it back, since a copy button answers in
 * its own bubble.
 */
export function tooltipLayer(control: HTMLElement, bubble: HTMLElement, options: {
	placement: () => TooltipPlacement;
	enabled?: () => boolean;
	gap?: number;
	/** Off for a control whose bubble is for the pointer only. */
	onFocus?: boolean;
	/** A press on the control shows the bubble instead of putting it away. */
	pressKeeps?: () => boolean;
}): { textChanged: () => void; hide: () => void; destroy: () => void } {
	let pointed = false;
	let frame = 0;
	let shownAt: DOMRect | null = null;

	const focused = () => options.onFocus !== false && !!control.querySelector(':focus-visible');

	// A wrapper whose only child is placed absolutely has no box of its own.
	function controlRect(): DOMRect {
		const own = control.getBoundingClientRect();
		if (own.width && own.height) return own;
		return control.firstElementChild && control.firstElementChild !== bubble ? control.firstElementChild.getBoundingClientRect() : own;
	}

	function hide(): void {
		cancelAnimationFrame(frame);
		document.removeEventListener('pointerdown', pressElsewhere, true);
		shownAt = null;
		if (bubble.matches(':popover-open')) bubble.hidePopover();
	}

	function show(): void {
		if (options.enabled?.() === false || !bubble.isConnected) return;
		const rect = controlRect();
		if (!rect.width || !rect.height) return hide();
		if (!bubble.matches(':popover-open')) {
			bubble.showPopover();
			document.addEventListener('pointerdown', pressElsewhere, true);
		}
		const size = bubble.getBoundingClientRect();
		const root = document.documentElement;
		const placed = placeTooltip(rect, size, { width: root.clientWidth, height: root.clientHeight }, options.placement(), options.gap);
		bubble.style.left = `${placed.left}px`;
		bubble.style.top = `${placed.top}px`;
		bubble.style.setProperty('--tooltip-arrow', `${placed.arrow}px`);
		bubble.dataset.side = placed.side;
		shownAt = rect;
		cancelAnimationFrame(frame);
		frame = requestAnimationFrame(watch);
	}

	/** Whether the control can still be seen where it is, scrolled or covered. */
	function inSight(rect: DOMRect): boolean {
		const hit = document.elementFromPoint((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2);
		return !!hit && control.contains(hit);
	}

	// Scrolling, a resized window, a panel folding away and a removed button all come
	// to the same thing: the control is no longer where the bubble points.
	function watch(): void {
		if (!shownAt) return;
		const rect = controlRect();
		const moved = Math.max(Math.abs(rect.left - shownAt.left), Math.abs(rect.top - shownAt.top),
			Math.abs(rect.right - shownAt.right), Math.abs(rect.bottom - shownAt.bottom));
		if (!rect.width || !rect.height) return hide();
		if (moved > MOVED_PX) {
			// Moving the focus scrolls its control into view, so that bubble follows.
			if (focused() && inSight(rect)) show();
			else hide();
			return;
		}
		frame = requestAnimationFrame(watch);
	}

	const enter = () => { pointed = true; show(); };
	// A finger leaves as it lifts; what it tapped stays explained until the next tap.
	const leave = (event: PointerEvent) => {
		if (event.pointerType === 'touch') return;
		pointed = false;
		if (!focused()) hide();
	};
	function pressElsewhere(event: PointerEvent): void {
		if (event.target instanceof Node && control.contains(event.target)) return;
		pointed = false;
		hide();
	}
	const focusIn = () => { if (focused()) show(); };
	const focusOut = (event: FocusEvent) => {
		if (event.relatedTarget instanceof Node && control.contains(event.relatedTarget)) return;
		if (!pointed) hide();
	};
	// A word that is only explained does nothing when pressed, so it keeps its bubble.
	const press = (event: MouseEvent) => {
		if (options.pressKeeps?.()) return show();
		if (event.target instanceof Element && event.target.closest(PRESSABLE)) hide();
	};

	control.addEventListener('pointerenter', enter);
	control.addEventListener('pointerleave', leave);
	control.addEventListener('focusin', focusIn);
	control.addEventListener('focusout', focusOut);
	control.addEventListener('click', press, true);
	return {
		textChanged() {
			if (pointed || focused()) show();
		},
		hide,
		destroy() {
			hide();
			control.removeEventListener('pointerenter', enter);
			control.removeEventListener('pointerleave', leave);
			control.removeEventListener('focusin', focusIn);
			control.removeEventListener('focusout', focusOut);
			control.removeEventListener('click', press, true);
		},
	};
}
