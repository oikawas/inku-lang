/** What a drag of the picture starts from: a pointer event, or what is left of one that was looked at first. */
type DragStart = Pick<PointerEvent, 'button' | 'clientX' | 'clientY' | 'pointerId' | 'currentTarget' | 'preventDefault'> & Partial<Pick<PointerEvent, 'isPrimary'>>;

export type CanvasViewport = {
	readonly zoom: number;
	readonly actualZoom: number;
	readonly canPan: boolean;
	readonly panX: number;
	readonly panY: number;
	readonly dragging: boolean;
	setZoom(nextZoom: number): void;
	fit(): void;
	updateFitZoom(nextZoom: number, captionConstrained?: boolean): void;
	startDrag(event: DragStart, canvasActive: boolean): void;
	moveDrag(event: PointerEvent): void;
	endDrag(event: PointerEvent): void;
};

const clampZoom = (value: number): number => Math.max(0.25, Math.min(10, +value.toFixed(2)));

/** Route-instance owner for the Canvas viewport and its direct interactions. */
export class CanvasViewportState implements CanvasViewport {
	zoom = $state(1);
	fitZoom = $state(1);
	panX = $state(0);
	panY = $state(0);
	dragging = $state(false);

	/** The pointer that moves the picture; another finger that comes down meanwhile does not. */
	private dragPointer: number | null = null;
	private dragStartX = 0;
	private dragStartY = 0;
	private dragStartPanX = 0;
	private dragStartPanY = 0;

	get actualZoom(): number {
		return this.fitZoom * this.zoom;
	}

	get canPan(): boolean {
		return this.zoom > 1;
	}

	setZoom(nextZoom: number): void {
		const zoom = clampZoom(nextZoom);
		const ratio = zoom / this.zoom;
		const previousPanX = this.panX, previousPanY = this.panY;
		// Keep the artwork point at the viewport center fixed, including when
		// zooming through the fitted size. Only an explicit fit recenters it.
		this.panX *= ratio;
		this.panY *= ratio;
		this.zoom = zoom;
		if (this.dragging) {
			this.dragStartPanX += this.panX - previousPanX;
			this.dragStartPanY += this.panY - previousPanY;
		}
	}

	fit(): void {
		// User zoom is relative to the latest measured fit. A new work resets the
		// relative transform without discarding the panel's ResizeObserver result.
		this.zoom = 1;
		this.panX = 0;
		this.panY = 0;
		this.dragging = false;
	}

	updateFitZoom(nextZoom: number, captionConstrained = false): void {
		// The caption fit already bounds the scale. Rounding up can eat into its gap.
		this.fitZoom = captionConstrained ? nextZoom : clampZoom(nextZoom);
	}

	startDrag(event: DragStart, canvasActive: boolean): void {
		if (!canvasActive || this.zoom <= 1 || event.button !== 0 || event.isPrimary === false) return;
		this.dragging = true;
		this.dragPointer = event.pointerId;
		this.dragStartX = event.clientX;
		this.dragStartY = event.clientY;
		this.dragStartPanX = this.panX;
		this.dragStartPanY = this.panY;
		(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
		event.preventDefault();
	}

	moveDrag(event: PointerEvent): void {
		if (!this.dragging || event.pointerId !== this.dragPointer) return;
		this.panX = this.dragStartPanX + event.clientX - this.dragStartX;
		this.panY = this.dragStartPanY + event.clientY - this.dragStartY;
	}

	endDrag(event: PointerEvent): void {
		if (!this.dragging || event.pointerId !== this.dragPointer) return;
		this.dragging = false;
		const target = event.currentTarget as HTMLElement;
		if (target.hasPointerCapture(event.pointerId)) target.releasePointerCapture(event.pointerId);
	}

	handleKeydown(event: KeyboardEvent, canvasActive: boolean): void {
		if (!canvasActive) return;
		if (event.key === '+' || event.key === '=' || event.code === 'Equal' || event.code === 'NumpadAdd') {
			this.setZoom(this.zoom + 0.25);
			event.preventDefault();
			return;
		}
		if (event.key === '-' || event.key === '_' || event.code === 'Minus' || event.code === 'NumpadSubtract') {
			this.setZoom(this.zoom - 0.25);
			event.preventDefault();
			return;
		}
		if (event.key === '0' || event.code === 'Digit0' || event.code === 'Numpad0') {
			this.fit();
			event.preventDefault();
			return;
		}
		if (!this.canPan) return;
		const step = event.shiftKey ? 120 : 40;
		if (event.key === 'ArrowLeft') this.panX += step;
		else if (event.key === 'ArrowRight') this.panX -= step;
		else if (event.key === 'ArrowUp') this.panY += step;
		else if (event.key === 'ArrowDown') this.panY -= step;
		else return;
		event.preventDefault();
	}
}
