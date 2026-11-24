export type CaptionRect = { x: number; y: number; width: number; height: number };
type Size = { width: number; height: number };
type Caption = CaptionRect & { vertical: boolean; right: boolean };

export function captionWidth(available: number, natural: number): number {
	return natural <= available * 0.75 ? natural : available;
}

export function captionArtworkArea(stage: Size, caption: Caption | null): CaptionRect {
	const { width, height } = stage;
	if (!caption) return { x: 0, y: 0, width, height };
	const gap = 18;
	if (!caption.vertical) return { x: 0, y: 0, width, height: Math.max(0, caption.y - gap) };
	if (caption.right) return { x: 0, y: 0, width: Math.max(0, caption.x - gap), height };
	const x = Math.min(width, caption.x + caption.width + gap);
	return { x, y: 0, width: width - x, height };
}

export function captionArtworkFit(stage: Size, art: Size, caption: Caption | null) {
	const area = captionArtworkArea(stage, caption);
	const width = Math.max(120, area.width - (caption?.vertical ? 0 : 120));
	const height = Math.max(120, area.height - (caption && !caption.vertical ? 0 : 96));
	const scale = Math.min(width / art.width, height / art.height);
	const zoom = Math.max(0.25, Math.min(10, caption ? Math.floor(scale * 100) / 100 : +scale.toFixed(2)));
	return {
		zoom,
		x: area.x + (area.width - stage.width) / 2,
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
			const inset = parseFloat(options.right ? style.right : style.left);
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
