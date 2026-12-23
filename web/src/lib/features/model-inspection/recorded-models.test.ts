import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import { isRecordedModel, recordedModels } from './recorded-models.ts';

test('only the models recorded on the work are blocked from comparison', () => {
	for (const result of [null, {}, { stage1_model: null, stage2_model: null }, { stage1_model: '', stage2_model: '' }]) {
		const recorded = recordedModels(result);
		assert.equal(isRecordedModel('provider:selected', recorded), false);
		assert.equal(isRecordedModel('provider:other', recorded), false);
	}
	const old = recordedModels({ stage1_model: 'provider:first', stage2_model: 'provider:second' });
	assert.equal(isRecordedModel('provider:first', old), true);
	assert.equal(isRecordedModel('provider:second', old), true);
	assert.equal(isRecordedModel('provider:other', old), false);
});

test('the comparison view uses the recorded target or its no-record label', () => {
	const owner = readFileSync(new URL('./state.svelte.ts', import.meta.url), 'utf8');
	const view = readFileSync(new URL('../canvas/RefinementModelCompareView.svelte', import.meta.url), 'utf8');
	assert.match(owner, /recordedModels\(result\)/);
	assert.match(owner, /modelInspectionTargetStage1Model \?\? modelInspectionTargetStage2Model \?\? t\(\)\.historyDescriptionModelNoRecord/);
	assert.match(owner, /isRecordedModel\(model, targetModels\)/);
	assert.match(view, /\{modelInspection\.targetModel\}/);
});
