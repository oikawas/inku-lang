import assert from 'node:assert/strict';
import { test } from 'node:test';

import { en } from '../../i18n/en.ts';
import { ja } from '../../i18n/ja.ts';
import {
	outputLimitRows,
	tokenDetailFromSettings,
	tokenStageLabel,
	tokenStageRows,
	TOKEN_DETAIL_FIELD,
	TOKEN_STAGES,
	type ProviderStageUsage
} from './generation-info-tokens';

const usage = (sends: number, input: number | null = 10, output: number | null = 2): ProviderStageUsage => ({
	sends,
	unreported_sends: 0,
	input_tokens: input,
	output_tokens: output,
	cached_input_tokens: null
});

test('the total alone shows for an account that never chose', () => {
	assert.equal(tokenDetailFromSettings(null), false);
	assert.equal(tokenDetailFromSettings({}), false);
	assert.equal(tokenDetailFromSettings({ [TOKEN_DETAIL_FIELD]: 'yes' }), false);
	assert.equal(tokenDetailFromSettings({ [TOKEN_DETAIL_FIELD]: true }), true);
});

test('the stages that sent are rowed in the order a work calls them', () => {
	const rows = tokenStageRows({ stage2: usage(1), laws: usage(1), stage1: usage(2), later: usage(1), colors: usage(0) });
	assert.deepEqual(rows.map((row) => row.stage), ['stage1', 'laws', 'stage2', 'later']);
	assert.deepEqual(tokenStageRows(null), []);
});

test('legacy and split stage one records give the same single row', () => {
	const old = { stage1: { ...usage(3, 30, 6), cached_input_tokens: 4, output_limit_cuts: 1, reduced_sends: 1 } };
	const split = {
		stage1: { ...usage(1, 10, 2), cached_input_tokens: 4 },
		sketch: { ...usage(1, 10, 2), output_limit_cuts: 1 },
		catalog: { ...usage(1, 10, 2), reduced_sends: 1 }
	};
	assert.deepEqual(tokenStageRows(split), tokenStageRows(old));
	assert.deepEqual(outputLimitRows(split), outputLimitRows(old));
	assert.deepEqual(tokenStageRows({ sketch: usage(1) }).map((row) => row.stage), ['stage1']);
});

test('thinking settings are retained and deduplicated across a split stage, while older records stay absent', () => {
	const rows = tokenStageRows({
		stage1: { ...usage(1), thinking_sent: ['default:adaptive'] },
		sketch: { ...usage(1), thinking_sent: ['default:adaptive', 'output_config.effort=low'] },
		catalog: usage(1)
	});
	assert.deepEqual(rows[0].usage.thinking_sent, ['default:adaptive', 'output_config.effort=low']);
	assert.equal(tokenStageRows({ stage1: usage(1), sketch: usage(1) })[0].usage.thinking_sent, undefined);
	assert.equal(tokenStageRows({ stage2: { ...usage(1), thinking_sent: ['enable_thinking=false'] } })[0].usage.thinking_sent?.[0], 'enable_thinking=false');
});

test('every stage the server times is named in both languages, and a later one by its own name', () => {
	for (const messages of [ja, en]) {
		for (const stage of TOKEN_STAGES) assert.ok(tokenStageLabel(stage, messages));
		assert.equal(tokenStageLabel('later', messages), 'later');
	}
	assert.equal(tokenStageLabel('laws', ja), '法則');
});

// 2026-11-27: a stage whose answer was cut at the output limit is named, with
// the retries sent with less thinking; a work without one shows no row.
test('only the stages with an answer cut at the output limit make the output limit row', () => {
	assert.deepEqual(outputLimitRows({ read_and_draw: usage(2), colors: usage(1) }), []);
	assert.deepEqual(outputLimitRows(null), []);
	const rows = outputLimitRows({
		colors: usage(1),
		read_and_draw: { ...usage(3), output_limit_cuts: 1, reduced_sends: 2 }
	});
	assert.deepEqual(rows, [{ stage: 'read_and_draw', cuts: 1, reduced: 2 }]);
	assert.equal(ja.provenanceOutputLimit(tokenStageLabel('read_and_draw', ja), 1, 2),
		'言葉で描く：1 回切れた、思考を浅くして 2 回送り直した');
	assert.equal(en.provenanceOutputLimit('In words', 1, 0), 'In words: cut 1 time');
});
