import assert from 'node:assert/strict';
import { test } from 'node:test';
import { codePointCount, normalizeBatchLineBreaks } from './batch-lines.ts';
import { needsFileBatchConfirmation, readBatchTextFile } from './text-file.ts';

const limits = { box_text: 8, file_text: 10, file_line: 4, file_works: 2, file_bytes: 40, confirm_works: 100 };
const paintable = (text: string) => text.length > 0 && !text.startsWith('#');

test('counts the transmitted code points including normalized blank lines and spaces', () => {
	assert.equal(codePointCount(normalizeBatchLineBreaks('\r\n 😀e\u0301 \r\n')), 7);
});

test('decodes UTF-8, BOM and Shift_JIS, preserving physical line numbers', async () => {
	for (const bom of ['', '\ufeff']) {
		const plan = await readBatchTextFile(new File([bom + '#\r\n\r\n鳥'], 'works.txt'), limits, paintable);
		assert.deepEqual(plan.lines, [{ line: 3, input: '鳥' }]);
		assert.equal(plan.encoding, 'UTF-8');
	}
	const legacy = await readBatchTextFile(new File([new Uint8Array([0x82, 0xa0])], 'legacy.txt'), limits, paintable);
	assert.equal(legacy.encoding, 'Shift_JIS');
	assert.equal(legacy.lines[0].input, 'あ');
	await assert.rejects(readBatchTextFile(new File([new Uint8Array([0xef, 0xbb, 0xbf, 0x82, 0xa0])], 'broken.txt'), limits, paintable), { code: 'encoding' });
	await assert.rejects(readBatchTextFile(new File([new Uint8Array([0x82])], 'broken.txt'), limits, paintable), { code: 'encoding' });
});

test('rejects empty and over-limit files without yielding any plan', async () => {
	const read = (text: string) => readBatchTextFile(new File([text], 'works.txt'), limits, paintable);
	await assert.rejects(read('#\n\n'), { code: 'empty' });
	await assert.rejects(read('1\n2\n3'), { code: 'works', actual: 3, limit: 2 });
	await assert.rejects(read('\n😀😀😀😀😀'), { code: 'line', actual: 5, limit: 4, line: 2 });
	await assert.rejects(read('1234\n5678\n9'), { code: 'characters', actual: 11, limit: 10 });
	await assert.rejects(read('😀'.repeat(11)), { code: 'bytes', actual: 44, limit: 40 });
	assert.equal((await read('1234\n5678\n')).characters, 10);
});

test('confirmation is required at 101 works, but not at 100', async () => {
	const read = (count: number) => readBatchTextFile(
		new File([Array(count).fill('鳥').join('\n')], 'works.txt'),
		{ ...limits, file_text: 205, file_bytes: 405, file_works: 101 }, paintable,
	);
	assert.equal(needsFileBatchConfirmation(await read(100), limits.confirm_works), false);
	assert.equal(needsFileBatchConfirmation(await read(101), limits.confirm_works), true);
});
