import type { CanvasViewport } from '../canvas/viewport-state.svelte.ts';
import type { GrabPoint } from './moves.ts';
import type { GrabSession } from './session.svelte.ts';

/** How far from a thing the pointer still takes it, in pixels: the phones' finger, in points. */
const REACH = 14;
/** Less than this is a press, not a pull. */
const SLOP = 3;

type Layer = Pick<HTMLElement, 'getBoundingClientRect' | 'setPointerCapture' | 'hasPointerCapture' | 'releasePointerCapture'>;

/** What the pointer does over the picture: takes a thing, or moves the paper where there is none. */
export class GrabPointer {
	/** The paper is moved, not a thing. */
	panning = $state(false);
	private pressed: { id: number; at: GrabPoint; x: number; y: number; pulled: boolean } | null = null;
	/** The pressed pointer's last event: the paper is moved on from there. */
	private latest: PointerEvent | null = null;
	private readonly session: GrabSession;
	private readonly viewport: CanvasViewport;
	private readonly layer: () => Layer;

	constructor(session: GrabSession, viewport: CanvasViewport, layer: () => Layer) {
		this.session = session;
		this.viewport = viewport;
		this.layer = layer;
	}

	down(event: PointerEvent, paper = false): void {
		event.stopPropagation();
		if (event.button !== 0 || !event.isPrimary || this.pressed || this.viewport.dragging) return;
		if (paper || (this.session.phase === 'on' && !this.session.canMove)) { this.pan(event); return; }
		const { at, reach } = this.on(event);
		// Set before the session is told: it may know already that nothing is here.
		this.latest = event;
		this.pressed = { id: event.pointerId, at, x: event.clientX, y: event.clientY, pulled: false };
		if (!this.session.down(at, reach, (still) => this.nothingHere(still))) { this.pressed = null; return; }
		event.preventDefault();
		if (this.pressed) this.layer().setPointerCapture(event.pointerId);
	}

	move(event: PointerEvent): void {
		if (this.panning) { event.stopPropagation(); this.viewport.moveDrag(event); return; }
		const { at, reach } = this.on(event), { pressed } = this;
		if (!pressed) { if (event.pointerType !== 'touch') this.session.hover(at, reach); return; }
		if (event.pointerId !== pressed.id) return;
		this.latest = event;
		pressed.pulled ||= Math.hypot(event.clientX - pressed.x, event.clientY - pressed.y) > SLOP;
		if (pressed.pulled) this.session.drag({ dx: at.x - pressed.at.x, dy: at.y - pressed.at.y });
	}

	up(event: PointerEvent, cancelled = false): void {
		if (this.panning) { event.stopPropagation(); this.viewport.endDrag(event); this.panning = this.viewport.dragging; return; }
		if (event.pointerId !== this.pressed?.id) return;
		this.pressed = null;
		this.session.lift(cancelled);
	}

	leave(): void {
		if (!this.pressed && !this.panning) this.session.hover(null);
	}

	private nothingHere(still: boolean): boolean {
		if (!still || !this.viewport.canPan || !this.latest) return false;
		this.pressed = null;
		this.pan(this.latest);
		return true;
	}

	private pan(event: PointerEvent): void {
		this.viewport.startDrag({ button: 0, clientX: event.clientX, clientY: event.clientY, pointerId: event.pointerId, currentTarget: this.layer() as HTMLElement, preventDefault: () => event.preventDefault() }, true);
		this.panning = this.viewport.dragging;
	}

	private on(event: PointerEvent): { at: GrabPoint; reach: number } {
		// The layer's rectangle already carries the zoom and the pan.
		const rect = this.layer().getBoundingClientRect();
		return { at: { x: (event.clientX - rect.left) / rect.width, y: (event.clientY - rect.top) / rect.height }, reach: REACH / Math.min(rect.width, rect.height) };
	}
}
