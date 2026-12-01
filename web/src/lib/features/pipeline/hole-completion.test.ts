import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import { ja } from '../../i18n/ja.ts';
import { en } from '../../i18n/en.ts';

test('completion reasons use the specified plain words in both languages and keep unknown codes', () => {
	assert.equal(typeof ja.pipelineCompletionReason, 'function');
	const reasons = [
		['established_fact_changed', '元の文で読めた語（位置・個数・色・形・動作など）が案で消えた', 'The proposal lost a word read in the original sentence (a place, count, colour, shape, action, …).'],
		['owner_association_changed', '語と形の結びつきが案で変わった', 'The proposal changed which shape a word belongs to.'],
		['target_unresolved', '案にも読めない語が残り、描ける文にならなかった', 'The proposal still had words that could not be read, so it could not be drawn.'],
		['new_diagnostic', '案に新しい読めない語句が入った', 'The proposal added a phrase that could not be read.'],
		['numeric_range_outside_words', '数の範囲が、括弧の前の位置の語の範囲から外れた', 'The numeric range fell outside the place word before the parenthesis.'],
		['dependency_rejected', '一緒に直す別の文が補えなかった', 'Another sentence that has to be fixed with it could not be completed.'],
		['dependency_unresolved', '一緒に直す別の文が補えなかった', 'Another sentence that has to be fixed with it could not be completed.'],
		['outside_explicit_changed', '案が穴の外の書いた内容を変えた', 'The proposal changed what is written outside the gap.'],
		['schema_violation', 'モデルの答えが読めなかった', "The model's answer could not be read."],
		['unsupported', '今の文法では書けないと答えた', 'The model answered that the current grammar cannot write it.'],
		['ambiguous', '意味を一つに決められないと答えた', 'The model answered that the meaning cannot be decided.'],
		['context_limit', '文脈が長すぎて補えなかった', 'The context was too long to complete.'],
	];
	for (const [code, japanese, english] of reasons) {
		assert.equal(ja.pipelineCompletionReason(code), japanese);
		assert.equal(en.pipelineCompletionReason(code), english);
	}
	assert.equal(ja.pipelineCompletionReason('future_reason'), '検査で断られた（future_reason）');
	assert.equal(en.pipelineCompletionReason('future_reason'), 'Refused by the check (future_reason).');
	assert.doesNotMatch(ja.pipelineAttentionReason('hole_completion_context_limit'), /hole_completion_context_limit/);
	assert.doesNotMatch(en.pipelineAttentionReason('hole_completion_context_limit'), /hole_completion_context_limit/);
});

test('completion issues show only uncompleted holes at a stop or approval and retain author source', async () => {
	const { holeCompletionIssues } = await import('./hole-completion.ts');
	const fixture = JSON.parse(readFileSync(new URL('../../../../../core/crates/inku-pipeline/tests/fixtures/pipeline-view-cases.json', import.meta.url), 'utf8'));
	const recorded = fixture.cases.find((entry: { id: string }) => entry.id === 'recorded-long-hole');
	const view = { view: { hole_completion_issues: recorded.issues } } as Parameters<typeof holeCompletionIssues>[0];
	const shown = holeCompletionIssues(view, ja);
	assert.equal(shown[0].source, recorded.issues[0].source);
	assert.ok(shown[0].source.length > 8192);
	assert.equal(shown[0].reason, ja.pipelineCompletionReason(recorded.issues[0].reason));
	assert.deepEqual(holeCompletionIssues(null, ja), []);
	const component = readFileSync(new URL('../../components/PipelineStatus.svelte', import.meta.url), 'utf8');
	assert.match(component, /\{#each completionIssues as issue/);
	assert.match(component, /<pre>\{issue\.source\}<\/pre>/);
	assert.match(component, /\{issue\.reason\}/);
	assert.doesNotMatch(component, /\{@html/);
	const page = readFileSync(new URL('../../../routes/+page.svelte', import.meta.url), 'utf8');
	assert.match(page, /completionIssues=\{holeCompletionIssues\(work\.pipelineView, t\(\)\)\}/);
});
