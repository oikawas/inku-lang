import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import {
	clampScoreJsonLineLimit,
	highlightJsonLine,
	parseScoreJsonLineLimit,
	SCORE_JSON_LINE_LIMIT_DEFAULT,
	SCORE_JSON_LINE_LIMIT_MAX,
	SCORE_JSON_LINE_LIMIT_MIN,
	shownScoreJsonLineCount
} from './score-json';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');

test('the JSON tab shows up to 2,000 lines unless this browser keeps another limit', () => {
	assert.equal(SCORE_JSON_LINE_LIMIT_DEFAULT, 2000);
	assert.equal(parseScoreJsonLineLimit(null), 2000);
	assert.equal(parseScoreJsonLineLimit(''), 2000);
	assert.equal(parseScoreJsonLineLimit('not a number'), 2000);
	assert.equal(parseScoreJsonLineLimit('5000'), 5000);
	assert.equal(parseScoreJsonLineLimit('3'), SCORE_JSON_LINE_LIMIT_MIN);
	assert.equal(parseScoreJsonLineLimit('99999999'), SCORE_JSON_LINE_LIMIT_MAX);
	assert.equal(clampScoreJsonLineLimit(1234.6), 1235);
	assert.equal(clampScoreJsonLineLimit(Number.NaN), 2000);
});

test('lines past the limit are folded until "show all"', () => {
	assert.equal(shownScoreJsonLineCount(287, 2000, false), 287);
	assert.equal(shownScoreJsonLineCount(4929, 2000, false), 2000);
	assert.equal(shownScoreJsonLineCount(4929, 2000, true), 4929);
});

test('a line is escaped and its keys and values are colored', () => {
	assert.equal(
		highlightJsonLine('  "a<b": "x&y",'),
		'  <span class="json-key">"a&lt;b":</span> <span class="json-string">"x&amp;y"</span>,'
	);
	assert.equal(
		highlightJsonLine('  "n": -1.5e3, true, null'),
		'  <span class="json-key">"n":</span> <span class="json-number">-1.5e3</span>, <span class="json-bool">true</span>, <span class="json-null">null</span>'
	);
});

test('the drawer colors only the lines it shows, and the page no longer colors them all', () => {
	const tabs = read('../../components/OutputTabsContent.svelte');
	assert.match(tabs, /scoreJsonLines\.slice\(0, scoreJsonShownCount\)\.map\(highlightJsonLine\)/);
	assert.match(tabs, /t\(\)\.scoreJsonShowRest\(scoreJsonHiddenCount\)/);
	// The copy button still copies the whole text.
	assert.match(tabs, /onCopyPromptText\('score', scoreJsonText\)/);
	const page = read('../../../routes/+page.svelte');
	assert.doesNotMatch(page, /highlightJsonLine|scoreJsonHighlighted/);
});

test('JSON includes the recorded DDL versions immediately after the render engine version', () => {
	const page = read('../../../routes/+page.svelte');
	const start = page.indexOf('const scoreJsonPayload = $derived.by(() => {');
	const end = page.indexOf('\n\t});', start);
	assert.ok(start >= 0 && end > start);
	const body = page.slice(page.indexOf('{', start) + 1, end)
		.replace('const payload: Record<string, unknown> = {};', 'const payload = {};');
	const project = new Function('work', body) as (work: unknown) => Record<string, unknown> | null;
	const result = { score: { instructions: [] }, render_engine_version: '112', ddl_version: '41', ddl_engine_version: '88' };
	const json = project({ result, displayedHistoryItem: null });
	assert.equal(json?.ddl_version, '41');
	assert.equal(json?.ddl_engine_version, '88');
	assert.deepEqual(Object.keys(json!).slice(0, 3), ['render_engine_version', 'ddl_version', 'ddl_engine_version']);
	const old = project({ result: { score: result.score }, displayedHistoryItem: null });
	assert.equal('ddl_version' in old!, false);
	assert.equal('ddl_engine_version' in old!, false);
	const unknown = project({ result: { score: result.score, ddl_version: null, ddl_engine_version: null }, displayedHistoryItem: null });
	assert.equal(unknown?.ddl_version, null);
	assert.equal(unknown?.ddl_engine_version, null);
	const noModels = project({ result: { score: result.score, stage1_model: null, stage2_model: null }, displayedHistoryItem: null });
	assert.equal(noModels?.stage1_model, null);
	assert.equal(noModels?.stage2_model, null);
	assert.match(page, /work\.result\?\.stage1_model \? statusModelName\(work\.result\.stage1_model\) : '-'/);
	assert.match(page, /work\.result\?\.stage2_model \? statusModelName\(work\.result\.stage2_model\) : '-'/);
});
