import type { LangPack } from '$lib/i18n/types';

export function lineageTabLabel(
	dict: Pick<LangPack, 'canvasTabLineage' | 'canvasTabLineageGenerations'>,
	hasWork: boolean,
	pending: boolean,
	maximum: number | null | undefined,
	current: number | null
): string {
	if (!hasWork || pending) return dict.canvasTabLineage;
	const generation = current ?? 1;
	return dict.canvasTabLineageGenerations(Math.max(maximum ?? 1, generation), generation);
}
