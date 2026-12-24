import assert from 'node:assert/strict';
import { test } from 'node:test';
import { en, noun } from './en';

test('an English count takes the singular for one and the plural for the rest', () => {
	assert.deepEqual([0, 1, 2].map((n) => noun(n, 'work')), ['works', 'work', 'works']);
	assert.equal(noun('1', 'axis', 'axes'), 'axis');
	assert.equal(en.batchCount(1), '1 line');
	assert.equal(en.batchCount(2), '2 lines');
	assert.equal(en.batchResumeKnown(2, 1, 2), 'Resume at line 2 of the original 2-line batch; 1 line remains.');
	assert.equal(en.settingsDbBackupListTotal(1, '3 MB'), '1 copy, 3 MB in total');
	assert.equal(en.imageFolderFailures(1), '1 picture could not be painted (Continue paints it again)');
});

test('the macOS export passes a placeholder instead of a number, and gets the plural', () => {
	assert.equal(noun('%@', 'model'), 'models');
});
