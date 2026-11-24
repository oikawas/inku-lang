export type CaptionRect = { x: number; y: number; width: number; height: number };
type Size = { width: number; height: number };
type Caption = CaptionRect & { vertical: boolean; right: boolean };
const captionGap = 24;

export function captionWidth(available: number, natural: number): number {
	return natural <= available * 0.75 ? natural : available;
}

export function captionArtworkArea(stage: Size, caption: Caption | null): CaptionRect {
	const { width, height } = stage;
	if (!caption) return { x: 0, y: 0, width, height };
	if (!caption.vertical) {
		const bandHeight = Math.max(0, caption.y);
		return {
			x: 0, y: Math.min(captionGap, bandHeight / 2),
			width, height: Math.max(0, bandHeight - 2 * captionGap)
		};
	}
	const inset = Math.min(width / 2, verticalCaptionInset(width, caption) + captionGap);
	return { x: inset, y: 0, width: width - 2 * inset, height };
}

function verticalCaptionInset(stageWidth: number, caption: Caption): number {
	return caption.right ? stageWidth - caption.x : caption.x + caption.width;
}

export function verticalCaptionShift(stageWidth: number, caption: Caption, artWidth: number): number {
	const slack = Math.max(0, (stageWidth - artWidth) / 2 - verticalCaptionInset(stageWidth, caption) - captionGap);
	return caption.right ? -slack : slack;
}

export function captionArtworkFit(stage: Size, art: Size, caption: Caption | null) {
	const area = captionArtworkArea(stage, caption);
	const width = caption?.vertical ? area.width : Math.max(120, area.width - 120);
	const height = caption?.vertical ? Math.max(0, area.height - 96)
		: caption ? area.height : Math.max(120, area.height - 96);
	const scale = Math.min(width / art.width, height / art.height);
	const zoom = caption
		? Math.min(10, scale)
		: Math.max(0.25, Math.min(10, +scale.toFixed(2)));
	return {
		zoom,
		x: 0,
		y: area.y + (area.height - stage.height) / 2,
		captionShift: caption?.vertical ? verticalCaptionShift(stage.width, caption, art.width * zoom) : 0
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
		let x = bounds.left - container.left;
		if (options.vertical) {
			// Use the CSS inset before translation so moving the caption cannot affect fit.
			const style = getComputedStyle(node);
			x = options.right ? stage.clientWidth - parseFloat(style.right) - bounds.width : parseFloat(style.left);
		}
		const rect = { x, y: bounds.top - container.top, width: bounds.width, height: bounds.height };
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
