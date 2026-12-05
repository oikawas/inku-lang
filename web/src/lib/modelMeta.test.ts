// Run with: node --import ./scripts/ts-extensionless-resolve.mjs --test src/lib/modelMeta.test.ts
//
// What the model lists print from the measured reference numbers and the labels.
// The levels have their own check in scripts/model-recommendation-check.mjs.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import { isModelUnselectable, modelDrawingStars, modelDrawingTier, modelRecommendationLevel, modelRecommendationTier, recommendationTierOfLevel, setRecommendationTierTable, modelFold, modelFoldTitle, modelFolds, modelSpeed, modelStatusLabel, modelStatusParts, purposeUnsupported, setModelLabelTable, sortModels } from './modelMeta';
import type { ModelLabel, ModelOption } from './models';

// The Server's model catalog and the cases every client checks itself against (2026-10-13).
const catalog = JSON.parse(readFileSync(new URL('../../../core/crates/inku-pipeline/data/model_catalog.json', import.meta.url), 'utf8')) as { labels: ModelLabel[] };
const cases = JSON.parse(readFileSync(new URL('../../../core/crates/inku-pipeline/data/model-catalog-cases.json', import.meta.url), 'utf8')) as {
	cases: { name: string; labels: string[]; fold: string | null; publishable: boolean }[];
};
const fixtures = JSON.parse(readFileSync(new URL('./model-selection-fixtures.json', import.meta.url), 'utf8')) as {
	models: Record<string, ModelOption['selection']>; cases: Record<string, ModelOption>;
};
function coreModel<T extends ModelOption>(model: T): T {
	const key = JSON.stringify(Object.fromEntries(Object.entries(model).sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0)));
	assert.ok(fixtures.models[key], `missing core fixture ${key}`);
	return { ...model, selection: fixtures.models[key] };
}
setModelLabelTable(catalog.labels);

test('a purpose measured without a response is not recommended, and a model with neither can still be chosen', () => {
	const drawsNothing = coreModel({ id: 'x', label: 'x', purposes: ['vision'] as ('llm' | 'vision')[], unsupported_purposes: ['llm'] as ('llm' | 'vision')[], labels: [], fold: null });
	assert.equal(isModelUnselectable(drawsNothing), false);
	assert.deepEqual([purposeUnsupported(drawsNothing, 'llm'), purposeUnsupported(drawsNothing, 'vision')], [true, false]);
	// Chosen against the measurement (2026-10-26): publishable; the row only holds a measurement, so it is a measured badge.
	const answersNothing = coreModel({ id: 'x', label: 'x', purposes: ['llm'] as ('llm' | 'vision')[], unsupported_purposes: ['llm', 'vision'] as ('llm' | 'vision')[], labels: ['measured'], fold: null });
	assert.equal(isModelUnselectable(answersNothing), false);
	assert.deepEqual(modelStatusParts(answersNothing, true), [{ id: 'measured', text: '計測済', blocking: false }]);
	assert.equal(isModelUnselectable({ id: 'x', label: 'x', unsupported_purposes: ['llm', 'vision'] }), false);
});

test('a model chosen for a purpose it did not answer is listed after those that answered it', () => {
	const answered = coreModel({ id: 'b', label: 'b', recommendation_llm: 1 });
	const unanswered = coreModel({ id: 'a', label: 'a', purposes: ['llm'] as ('llm' | 'vision')[], unsupported_purposes: ['llm'] as ('llm' | 'vision')[], recommendation_llm: 5 });
	assert.deepEqual(sortModels([unanswered, answered], 'llm').map((model) => model.id), ['b', 'a']);
});

test('the labels the Server worked out decide the fold and the publication, as the shared cases say', () => {
	assert.deepEqual(modelFolds(), ['eol']);
	for (const entry of cases.cases) {
		const model = fixtures.cases[entry.name];
		assert.deepEqual([modelFold(model), !isModelUnselectable(model)], [entry.fold, entry.publishable], entry.name);
	}
	assert.equal(cases.cases.length, 12);
});

test('a model shows every label it carries, and a fold is titled from the table', () => {
	const retired = { id: 'x', label: 'x', labels: ['subscription', 'eol'], fold: 'eol', eol_date: '2026-10-13' };
	assert.equal(modelStatusLabel(retired, true), '有料プラン限定 · 提供終了 (2026-10-13)');
	assert.equal(modelStatusLabel(retired, false), 'Paid plan only · End of life (2026-10-13)');
	assert.equal(modelStatusLabel({ id: 'x', label: 'x', labels: [], fold: null }, true), null);
	assert.equal(modelFoldTitle('eol', 46, false), 'End of life (46)');
});

test('each label keeps its own colour: only one that keeps the model from publication warns', () => {
	const retired = { id: 'x', label: 'x', labels: ['subscription', 'eol'], fold: 'eol', eol_date: '2026-10-13' };
	assert.deepEqual(modelStatusParts(retired, true), [
		{ id: 'subscription', text: '有料プラン限定', blocking: false },
		{ id: 'eol', text: '提供終了 (2026-10-13)', blocking: true }
	]);
	assert.deepEqual(modelStatusParts({ id: 'x', label: 'x', labels: [], fold: null }, true), []);
});

test('the server selection decides whether the model can be chosen', () => {
	// Paid plan only is a badge since 2026-12-05; only the end of life blocks.
	assert.equal(isModelUnselectable(coreModel({ id: 'paid', label: 'x', requires_subscription: true })), false);
	assert.equal(isModelUnselectable(coreModel({ id: 'free', label: 'x' })), false);
	assert.equal(modelFold({ id: 'paid', label: 'x', requires_subscription: true }), null);
});

test('measured means read as a reference and replace the old label; an unmeasured model keeps it', () => {
	const measured = { id: 'x', label: 'x', speed_label: '中央値 11s', speed_llm_seconds: 12.53, speed_vision_seconds: 2.2 };
	assert.equal(modelSpeed(measured, true), 'LLM 平均 12.5秒 / Vision 平均 2.2秒（参考値）');
	assert.equal(modelSpeed(measured, false), 'LLM mean 12.5 s / Vision mean 2.2 s (reference)');
	assert.equal(modelSpeed({ id: 'x', label: 'x', speed_label: '中央値 11s' }, true), '中央値 11s');
});

test('tiers come from the core: its table, its per-model answers, and the shared cases', () => {
	const shared = JSON.parse(readFileSync(new URL('../../../core/crates/inku-pipeline/data/model-catalog-cases.json', import.meta.url), 'utf8')) as {
		tier_table: Record<string, number>; tier_cases: { level: number; tier: number }[];
	};
	setRecommendationTierTable(shared.tier_table);
	for (const row of shared.tier_cases) assert.equal(recommendationTierOfLevel(row.level), row.tier, String(row.level));
	for (const [key, selection] of Object.entries(fixtures.models)) {
		const model = { ...JSON.parse(key), selection } as ModelOption;
		const level = modelRecommendationLevel(model, 'llm', 'stage1');
		assert.equal(modelRecommendationTier(model, 'llm', 'stage1'), recommendationTierOfLevel(level), key);
	}
});

test('drawing quality is its own star row beside fast & cheap, and never orders the list', () => {
	const drawn = coreModel({ id: 'x', label: 'x', drawing_quality_llm: 3 });
	assert.deepEqual([modelDrawingTier(drawn), modelDrawingStars(drawn)], [2, '★★☆']);
	assert.equal(modelDrawingStars(coreModel({ id: 'x', label: 'x' })), 'N/A');
	const cheap = coreModel({ id: 'x', label: 'x', recommendation_llm: 1, drawing_quality_llm: 5 });
	assert.equal(modelDrawingStars(cheap), '★★★');
	assert.equal(cheap.selection?.levels.llm.none, 1);
});
