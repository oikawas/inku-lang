import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { batchLines, displayBatchLineNumbers, normalizeBatchLineBreaks, trimBatchWhitespace } from './batch-lines.ts';

const fixture = JSON.parse(readFileSync(new URL(
	'../../../../../core/crates/inku-pipeline/tests/fixtures/batch-lines.json', import.meta.url), 'utf8')) as {
	cases: Array<{ id: string; request: { text: unknown }; result?: object;
		outcome?: string; code?: string; reason?: string }>;
};

for (const example of fixture.cases) {
	test(`batch lines match the shared core fixture: ${example.id}`, () => {
		const expected = example.result
			? { outcome: 'ok', ...example.result }
			: { outcome: example.outcome, code: example.code, reason: example.reason };
		assert.deepEqual(batchLines(example.request.text), expected);
	});
}

test('Rust whitespace is removed while the byte-order mark is retained', () => {
	const rustWhitespace = '\u0009\u000a\u000b\u000c\u000d\u0020\u0085\u00a0\u1680'
		+ '\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a'
		+ '\u2028\u2029\u202f\u205f\u3000';
	assert.equal(trimBatchWhitespace(rustWhitespace + '雪' + rustWhitespace), '雪');
	assert.equal(trimBatchWhitespace(' \ufeff雪\ufeff '), '\ufeff雪\ufeff');
	assert.deepEqual(batchLines('\ufeff雪\u0085海\u2028山\u2029空').lines, [
		{ line: 1, text: '\ufeff雪' }, { line: 2, text: '海' },
		{ line: 3, text: '山' }, { line: 4, text: '空' },
	]);
});

test('only empty input uses the placeholder gutter', () => {
	const placeholder = 'one\ntwo\nthree';
	assert.equal(displayBatchLineNumbers('', '1', placeholder), '1\n2\n3');
	assert.equal(displayBatchLineNumbers('\u2028', '1\n2', placeholder), '1\n2');
	assert.equal(displayBatchLineNumbers(' ', '1', placeholder), '1');
});

test('input line-break normalization matches the core, including CRLF', () => {
	assert.equal(normalizeBatchLineBreaks('一\u0085二\u2028三\u2029四\r\n五\r六\n七'),
		'一\n二\n三\n四\n五\n六\n七');
	assert.equal(normalizeBatchLineBreaks(' 🖌️\ufeff雪 '), ' 🖌️\ufeff雪 ');
});
