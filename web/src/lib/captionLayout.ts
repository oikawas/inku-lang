export type CaptionRect = { x: number; y: number; width: number; height: number };
type Size = { width: number; height: number };
type Caption = CaptionRect & { vertical: boolean; right: boolean };

export function captionWidth(available: number, natural: number): number {
	return natural <= available * 0.75 ? natural : available;
}

export function captionArtworkArea(stage: Size, caption: Caption | null): CaptionRect {
	const { width, height } = stage;
	if (!caption) return { x: 0, y: 0, width, height };
	const gap = 24;
	if (!caption.vertical) {
		const bandHeight = Math.max(0, caption.y);
		return { x: 0, y: Math.min(gap, bandHeight / 2), width, height: Math.max(0, bandHeight - 2 * gap) };
	}
	const bandStart = caption.right ? 0 : Math.min(width, caption.x + caption.width);
	const bandEnd = caption.right ? Math.max(0, caption.x) : width;
	const bandWidth = bandEnd - bandStart;
	return {
		x: bandStart + Math.min(gap, bandWidth / 2), y: 0,
		width: Math.max(0, bandWidth - 2 * gap), height
	};
}

export function captionArtworkFit(stage: Size, art: Size, caption: Caption | null) {
	const area = captionArtworkArea(stage, caption);
	const width = caption?.vertical ? area.width : Math.max(120, area.width - 120);
	const height = caption && !caption.vertical ? area.height : Math.max(120, area.height - 96);
	const scale = Math.min(width / art.width, height / art.height);
	const zoom = caption
		? Math.min(10, scale)
		: Math.max(0.25, Math.min(10, +scale.toFixed(2)));
	const horizontalSlack = area.width - art.width * zoom;
	const x = caption?.vertical
		? area.x + (caption.right ? horizontalSlack : 0) + (art.width * zoom - stage.width) / 2
		: area.x + (area.width - stage.width) / 2;
	return {
		zoom,
		x,
		y: area.y + (area.height - stage.height) / 2
	};
}

type MeasureOptions = {
	vertical: boolean;
	right: boolean;
	onMeasure: (rect: CaptionRect | null) => void;
	bottom?: number;
};

/** Measure the caption independently of the artwork's pan and scale. */
export function measureCaption(node: HTMLElement, initial: MeasureOptions) {
	const stage = node.parentElement!;
	const wide = window.matchMedia('(min-width: 721px)');
	let options = initial;
	let probe: HTMLElement | null = null;
	let previous: CaptionRect | null = null;

	function measure() {
		const nextProbe = node.querySelector<HTMLElement>('[data-caption-measure]');
		if (probe !== nextProbe) {
			if (probe) observer.unobserve(probe);
			probe = nextProbe;
			if (probe) observer.observe(probe);
		}
		let width = '';
		if (wide.matches && !options.vertical && probe) {
			const style = getComputedStyle(node);
			const inset = parseFloat(style.left);
			const available = Math.max(0, stage.clientWidth - 2 * inset);
			const natural = Math.ceil(probe.getBoundingClientRect().width
				+ parseFloat(style.paddingLeft) + parseFloat(style.paddingRight));
			width = `${captionWidth(available, natural)}px`;
		}
		if (node.style.width !== width) node.style.width = width;
		const bounds = node.getBoundingClientRect();
		const container = stage.getBoundingClientRect();
		const rect = { x: bounds.left - container.left, y: bounds.top - container.top, width: bounds.width, height: bounds.height };
		if (!previous || rect.x !== previous.x || rect.y !== previous.y
			|| rect.width !== previous.width || rect.height !== previous.height) {
			previous = rect;
			options.onMeasure(rect);
		}
	}

	const observer = new ResizeObserver(measure);
	observer.observe(stage);
	observer.observe(node);
	wide.addEventListener('change', measure);
	measure();
	return {
		update(next: MeasureOptions) {
			options = next;
			measure();
		},
		destroy() {
			observer.disconnect();
			wide.removeEventListener('change', measure);
			options.onMeasure(null);
		}
	};
}
