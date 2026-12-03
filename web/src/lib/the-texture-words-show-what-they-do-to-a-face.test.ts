import assert from 'node:assert/strict';
import test from 'node:test';
import { GENERATED_SAIJIKI } from './saijiki.generated.ts';
import { SAIJIKI_PREVIEWS } from './saijiki-previews.generated.ts';

test('fineness previews use bilingual comparison examples', () => {
	for (const word of GENERATED_SAIJIKI.find((entry) => entry.key === 'kime')!.words) {
		const preview = SAIJIKI_PREVIEWS[word];
		assert.ok(preview, word);
		assert.ok(preview.example_ja.includes(word));
		assert.equal(preview.example_ja.split('。').filter(Boolean).length, 2);
		assert.match(preview.example_en, /horizontal 0\.25.*horizontal 0\.75/i);
		assert.match(preview.svg, /^<svg /);
	}
});
