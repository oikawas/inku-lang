import type { LangPack } from '$lib/i18n/types';

export function lineageTabText(
	dict: Pick<LangPack, 'canvasTabLineage' | 'canvasTabLineageGenerations'
		| 'tooltipCanvasTabLineage' | 'tooltipCanvasTabLineageGenerations'>,
	hasWork: boolean,
	pending: boolean,
	maximum: number | null | undefined,
	current: number | null
): { label: string; tooltip: string } {
	if (!hasWork || pending) return { label: dict.canvasTabLineage, tooltip: dict.tooltipCanvasTabLineage };
	const generation = current ?? 1;
	const highest = Math.max(maximum ?? 1, generation);
	return {
		label: dict.canvasTabLineageGenerations(highest, generation),
		tooltip: dict.tooltipCanvasTabLineageGenerations(highest, generation)
	};
}
