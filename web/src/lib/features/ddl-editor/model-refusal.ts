// The model a DDL editor draw was refused for (`model_not_offered`, 403), and
// the model the picker starts at (2026-12-09, the author).
//
// The refusal does not name its stage. The Server checks one model for a run:
// the request's Stage 1 model, or its Stage 2 one when the request names no
// Stage 1 (server/src/inku_server/pipeline_product.py, `model_ref` and the
// `_model_offered_to` check; one model draws both stages since 2026-09-30).
// The Web always sends both from the tab (work `pipelineOptions`), so the
// refused model is the tab's Stage 1 one. The picker writes one model to both
// stages, so a single choice answers the refusal.
export type DrawingStage = 'stage1' | 'stage2';

export function ddlModelRefusal(tab: { stage1: string; stage2: string }, offered: readonly string[]): { stage: DrawingStage; refused: string; start: string } {
	const stage: DrawingStage = tab.stage1.trim() ? 'stage1' : 'stage2';
	const refused = tab[stage];
	const other = tab[stage === 'stage1' ? 'stage2' : 'stage1'];
	// The tab's other model, when the Server offers it, is the nearer choice.
	const start = other && other !== refused && offered.includes(other) ? other : refused;
	return { stage, refused, start };
}

/** A choice draws again only when it changed the refused model: the same one would be refused again. */
export function redrawsAfterChoice(chosen: string, refused: string): boolean {
	return chosen.trim() !== '' && chosen !== refused;
}
