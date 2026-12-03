// The plan metadata of a refinement child. Web cannot call the core, so each
// builder is checked against fixtures/refinement-metadata-cases.json, which the
// core's `refinement_metadata` action answers too (K9 B1a).

/** A catalog change records both catalogs, on every host. */
export function catalogChangeMetadata(from: string, to: string): Record<string, unknown> {
	return { catalog_id_from: from, catalog_id_to: to };
}

/** Drawing the work again with one model for both stages. */
export function modelComparisonMetadata(model: string): Record<string, unknown> {
	return { comparison_mode: 'common', compared_model: model, stage1_model: model, stage2_model: model };
}
