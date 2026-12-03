import assert from 'node:assert/strict';
import test from 'node:test';
import { GENERATED_SAIJIKI } from './saijiki.generated.ts';
import { SAIJIKI_PREVIEWS } from './saijiki-previews.generated.ts';

test('each colour word has a bilingual core-generated drawing', () => {
	for (const word of GENERATED_SAIJIKI.find((entry) => entry.key === 'iro')!.words) {
		const entry = SAIJIKI_PREVIEWS[word];
		assert.ok(entry?.example_ja && entry.example_en, word);
		assert.match(entry.svg, /^<svg /);
	}
});
