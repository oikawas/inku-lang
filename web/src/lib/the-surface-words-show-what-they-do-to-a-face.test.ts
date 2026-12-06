import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { GENERATED_SAIJIKI } from './saijiki.generated.ts';
import { SAIJIKI_PREVIEWS } from './saijiki-previews.generated.ts';

test('all surface and handling words have core-generated previews', () => {
	for (const category of ['omote', 'sabaki']) {
		for (const word of GENERATED_SAIJIKI.find((entry) => entry.key === category)!.words) {
			const preview = SAIJIKI_PREVIEWS[word];
			assert.ok(preview, `${category}: ${word}`);
			assert.ok(preview.example_ja && preview.example_en);
			assert.match(preview.svg, /^<svg /);
		}
	}
});

test('every process word has its own drawing and an example that names it', () => {
	const words = GENERATED_SAIJIKI.find((entry) => entry.key === 'kotei')!.words;
	assert.deepEqual([...words].sort(), ['削り跡', '塗り残し', '重ね描き'].sort());
	for (const word of words) {
		const preview = SAIJIKI_PREVIEWS[word];
		assert.ok(preview, word);
		assert.ok(preview.example_ja.includes(word), word);
		assert.ok(preview.example_en, word);
		assert.match(preview.svg, /^<svg /);
	}
});

test('drawings load on request and match the core-generated asset', () => {
	const loader = readFileSync(new URL('./saijiki-preview-loader.ts', import.meta.url), 'utf8');
	assert.match(loader, /import\('\.\/saijiki-previews\.generated'\)/);
	const core = JSON.parse(readFileSync(new URL('../../../core/crates/inku-app-logic/data/saijiki-previews.generated.json', import.meta.url), 'utf8'));
	assert.deepEqual(SAIJIKI_PREVIEWS, core);
});
