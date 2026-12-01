import type { LangPack } from '../../i18n/types';
import type { PipelineView } from './api';

export type HoleCompletionIssue = { holeId: string; source: string; reason: string };

/** Explain uncompleted holes when the author must decide or edit. */
export function holeCompletionIssues(
	view: Pick<PipelineView, 'view'> | null | undefined,
	strings: LangPack,
): HoleCompletionIssue[] {
	if (!view) return [];
	return (view.view?.hole_completion_issues ?? [])
		.map(result => ({
			holeId: result.hole_id,
			source: result.source,
			reason: strings.pipelineCompletionReason(result.reason),
		}));
}
