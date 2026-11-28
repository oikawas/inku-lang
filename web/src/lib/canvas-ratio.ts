/**
 * The canvas ratio a DDL declares (「画面比W:H。」 / `Aspect ratio W:H.`, DDL 26)
 * and the ratio of a canvas format. The core reads the declaration; the screen
 * reads it only to ask whether a work moving to another paper is fitted into it.
 */
import { getCanvasAspectOption, type CanvasAspectId } from '$lib/plugins/system/canvas-aspect';

export type CanvasRatio = { width: number; height: number };

const MAX_UNITS = 10_000;

/** A positive ratio in lowest terms, or null when a term is out of range. */
export function reducedCanvasRatio(width: number, height: number): CanvasRatio | null {
	if (!Number.isInteger(width) || !Number.isInteger(height)) return null;
	if (width < 1 || height < 1 || width > MAX_UNITS || height > MAX_UNITS) return null;
	let [a, b] = [width, height];
	while (b !== 0) [a, b] = [b, a % b];
	return { width: width / a, height: height / a };
}

/** The registry ratio of a canvas format. */
export function canvasRatioOfAspect(aspectId: CanvasAspectId): CanvasRatio | null {
	const option = getCanvasAspectOption(aspectId);
	return reducedCanvasRatio(option.ratioW, option.ratioH);
}

export function sameCanvasRatio(left: CanvasRatio, right: CanvasRatio): boolean {
	return left.width === right.width && left.height === right.height;
}

export function canvasRatioLabel(ratio: CanvasRatio): string {
	return `${ratio.width}:${ratio.height}`;
}
