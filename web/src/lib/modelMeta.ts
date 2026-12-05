// Single source for formatting model evaluation metadata (recommendation, speed,
// labels). All model-picker surfaces read from here so the values and formatting
// stay consistent. The underlying data lives on ModelOption (server model catalog,
// editable via settings). The pickers show no floating card (the author,
// 2026-11-12: every float shown while choosing a model is abolished).
import type { ModelLabel, ModelOption } from './models';

export type ModelPurpose = 'llm' | 'vision';

// A purpose the benchmark found the model does not answer (no drawing, or no
// Vision answer). It can be chosen, but the system does not recommend it: every
// control that chooses it is framed in red (the author, 2026-10-26).
export function purposeUnsupported(model: ModelOption, purpose: ModelPurpose): boolean {
	return model.selection?.unsupported[purpose] ?? false;
}

// Which stage is choosing the model. 'both' assigns one model to both stages.
export type ModelStage = 'stage1' | 'stage2' | 'both';

// v1.98: Recommendations are measured per purpose because LLM evaluation uses
// three successful runs, schema validity, and correction frequency, while Vision
// uses visual-feature recall. Calls without purpose use the model's highest score.
//
// stage narrows the LLM score further. Models measured end to end (all NVIDIA
// and Ollama Cloud models) fall back to recommendation_llm, so a stage argument
// does not change their result. 'both' takes the lower stage score because a
// model assigned to both stages is limited by its weaker one. Using max would
// let qwen3.5:4b's Stage 1 result hide its 32% Stage 2 coverage and appear as ★5.
export function modelRecommendationLevel(
	model: ModelOption,
	purpose?: ModelPurpose,
	stage?: ModelStage
): number {
	return model.selection?.levels[purpose ?? 'none'][stage ?? 'none'] ?? 0;
}

// The card prints three tiers (the author, 2026-10-13). The stored levels keep
// their five steps -- the measurements were scored on them and they still order
// the cards -- and the core reads them as 4-5 recommended, 3 standard, 1-2 modest.
// Each model carries its tiers in `selection.tiers`.
export function modelRecommendationTier(
	model: ModelOption,
	purpose?: ModelPurpose,
	stage?: ModelStage
): number {
	return model.selection?.tiers[purpose ?? 'none'][stage ?? 'none'] ?? 0;
}

// The core's tier for each stored level ("0" to "5"), for a level the model
// administration screen has only in a draft. It arrives with every model list
// as `recommendation_tiers`.
let tierTable: Record<string, number> = {};

export function setRecommendationTierTable(tiers: Record<string, number> | undefined): void {
	if (tiers && Object.keys(tiers).length > 0) tierTable = tiers;
}

export function recommendationTierOfLevel(level: number): number {
	return tierTable[String(Math.min(5, Math.max(0, Math.trunc(level))))] ?? 0;
}

export function modelRecommendationStars(
	model: ModelOption,
	purpose?: ModelPurpose,
	stage?: ModelStage
): string {
	const tier = modelRecommendationTier(model, purpose, stage);
	return tier > 0 ? `${'★'.repeat(tier)}${'☆'.repeat(3 - tier)}` : 'N/A';
}

// Drawing quality: the core's tier for `drawing_quality_llm`, shown beside fast & cheap.
export function modelDrawingTier(model: ModelOption): number {
	return model.selection?.drawing?.tier ?? 0;
}

export function modelDrawingStars(model: ModelOption): string {
	const tier = modelDrawingTier(model);
	return tier > 0 ? `${'★'.repeat(tier)}${'☆'.repeat(3 - tier)}` : 'N/A';
}

export function modelRecommendation(
	model: ModelOption,
	purpose?: ModelPurpose,
	stage?: ModelStage
): string {
	const tier = modelRecommendationTier(model, purpose, stage);
	return tier > 0 ? `${modelRecommendationStars(model, purpose, stage)} (${tier}/3)` : 'N/A';
}

// The Server returns a core-generated key for each purpose and stage.
export function sortModels(models: ModelOption[], purpose?: ModelPurpose, stage?: ModelStage): ModelOption[] {
	return [...models].sort((a, b) => {
		const left = a.selection?.sort_keys[purpose ?? 'none'][stage ?? 'none'];
		const right = b.selection?.sort_keys[purpose ?? 'none'][stage ?? 'none'];
		if (left === undefined || right === undefined) return 0;
		return left < right ? -1 : left > right ? 1 : 0;
	});
}

// "LLM … / Vision …" for whichever of the two was measured, or null for neither.
function perPurpose(
	llm: number | undefined,
	vision: number | undefined,
	format: (value: number, purpose: ModelPurpose) => string
): string | null {
	const parts = [
		...(typeof llm === 'number' ? [`LLM ${format(llm, 'llm')}`] : []),
		...(typeof vision === 'number' ? [`Vision ${format(vision, 'vision')}`] : [])
	];
	return parts.length > 0 ? parts.join(' / ') : null;
}

// The measured means are a reference, not a promise: one sample of six
// descriptions and two images, on one day. A model measured only the old way
// keeps its label.
export function modelSpeed(model: ModelOption, isJapanese: boolean): string {
	const seconds = (value: number) => (value < 100 ? value.toFixed(1) : String(Math.round(value)));
	const means = perPurpose(model.speed_llm_seconds, model.speed_vision_seconds, (value) =>
		isJapanese ? `平均 ${seconds(value)}秒` : `mean ${seconds(value)} s`);
	if (means) return isJapanese ? `${means}（参考値）` : `${means} (reference)`;
	return model.speed_label || '—';
}

// The label table of the core model catalog (the author,
// 2026-10-13), in fold order: what each label is called and whether a model carrying it
// can be published. It arrives with every model list as `model_labels`, and every listed
// model carries its `labels` and the `fold` it is filed in, worked out by the Server. The
// Web only reads them, so a new label or fold needs no change here.
let labelTable: ModelLabel[] = [];

export function setModelLabelTable(labels: ModelLabel[] | undefined): void {
	if (Array.isArray(labels) && labels.length > 0) labelTable = labels;
}

function labelText(id: string, isJapanese: boolean): string {
	const label = labelTable.find((entry) => entry.id === id);
	return label ? (isJapanese ? label.ja : label.en) : id;
}

// A placeholder has no core decision yet; allow it until the API answers.
export function isModelUnselectable(model: ModelOption): boolean {
	return model.selection?.unselectable ?? false;
}

// Every label of the model, in the table's order, each with whether it keeps the model
// from publication: a row paints those in the warning colour and leaves the others
// (paid plan only, measured, unmeasured) muted as badges. The end of life carries its date.
export type ModelStatusPart = { id: string; text: string; blocking: boolean };

export function modelStatusParts(model: ModelOption, isJapanese: boolean): ModelStatusPart[] {
	return (model.labels ?? []).map((id) => ({
		id,
		text: id === 'eol' && model.eol_date ? `${labelText(id, isJapanese)} (${model.eol_date})` : labelText(id, isJapanese),
		blocking: labelTable.find((entry) => entry.id === id)?.publishable === false
	}));
}

export function modelStatusLabel(model: ModelOption, isJapanese: boolean): string | null {
	const parts = modelStatusParts(model, isJapanese);
	return parts.length === 0 ? null : parts.map((part) => part.text).join(' · ');
}

// Model administration files a retired model into the end-of-life fold, below the
// list and closed at first; every other label is a badge, so any other model stays in the list.
export type ModelFold = string;

export function modelFolds(): ModelFold[] {
	return labelTable.map((label) => label.id).filter((id) => id === 'eol');
}

export function modelFold(model: ModelOption): ModelFold | null {
	return model.fold ?? null;
}

export function modelFoldTitle(fold: ModelFold, count: number, isJapanese: boolean): string {
	return isJapanese ? `${labelText(fold, true)}（${count}）` : `${labelText(fold, false)} (${count})`;
}
