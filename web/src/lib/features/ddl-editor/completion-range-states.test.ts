import test from 'node:test';
import assert from 'node:assert/strict';
import { ja } from '../../i18n/ja.ts';
import { en } from '../../i18n/en.ts';
import { stableCompletionWork } from './completion-range-states.ts';

test('legacy failure reasons remain readable without the obsolete approval hint', () => {
	assert.equal(ja.pipelineCompletionReason('range_words_not_kept'), '言葉を直した範囲の、括弧の前の言葉か範囲の形が案で変わった');
	assert.equal(en.pipelineCompletionReason('range_words_not_kept'), 'The proposal changed the edited words before the parenthesis, or the form of the range.');
	for (const lang of [ja,en]) assert.ok(!('ddlCompletionWordsHint' in lang));
});

test('the editor keeps the same work identity until the source work changes', () => {
	const stable = stableCompletionWork();
	const first = stable({history_id:'a'});
	assert.equal(stable({history_id:'a'}),first);
	assert.notEqual(stable({execution_id:'a'}),first);
	assert.equal(stable(null),null);
});
