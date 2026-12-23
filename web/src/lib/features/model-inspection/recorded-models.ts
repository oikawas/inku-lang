/** Only a model recorded on the work is already represented on the canvas. */
export function recordedModels(result: { stage1_model?: string | null; stage2_model?: string | null } | null) {
	return { stage1: result?.stage1_model || null, stage2: result?.stage2_model || null };
}

export function isRecordedModel(model: string, recorded: ReturnType<typeof recordedModels>): boolean {
	return model === recorded.stage1 || model === recorded.stage2;
}
