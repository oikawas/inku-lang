import assert from 'node:assert/strict';
import test from 'node:test';
import { GENERATED_SAIJIKI } from './saijiki.generated.ts';
import { SAIJIKI_PREVIEWS } from './saijiki-previews.generated.ts';

test('fineness previews use bilingual examples and comparison drawings', () => {
	for (const word of GENERATED_SAIJIKI.find((entry) => entry.key === 'kime')!.words) {
		const preview = SAIJIKI_PREVIEWS[word];
		assert.ok(preview, word);
		assert.ok(preview.example_ja.includes(word));
		assert.ok(preview.example_en);
		assert.match(preview.svg, /surface-clip/);
		assert.match(preview.svg, /^<svg /);
	}
});
