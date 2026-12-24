// Run with: npm run test:unit  (node:test, no test dependency)
//
// A button that shows only a mark or an icon has no name for a screen reader
// unless one is given: a tooltip shown on demand gives it none (2026-12-24).
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';

const src = new URL('../', import.meta.url);

/** The end of the opening tag that starts at `start`: `>` outside braces and quotes. */
function tagEnd(source: string, start: number): number {
	let depth = 0, quote = '';
	for (let at = start; at < source.length; at += 1) {
		const char = source[at];
		if (quote) { if (char === quote) quote = ''; }
		else if (char === '"' && depth === 0) quote = char;
		else if (char === '{') depth += 1;
		else if (char === '}') depth -= 1;
		else if (char === '>' && depth === 0) return at;
	}
	return -1;
}

test('every button that shows no word is named', () => {
	const nameless: string[] = [];
	let seen = 0;
	for (const file of readdirSync(src, { recursive: true, encoding: 'utf8' }).filter((name) => name.endsWith('.svelte'))) {
		const source = readFileSync(new URL(file, src), 'utf8').replace(/<!--[\s\S]*?-->/g, '');
		for (const { index } of source.matchAll(/<button\b/g)) {
			seen += 1;
			const end = tagEnd(source, index), close = source.indexOf('</button>', end);
			const attributes = source.slice(index, end);
			if (/\b(?:aria-label|aria-labelledby|title)=|\{\.\.\./.test(attributes)) continue;
			// What is left once the tags and the block marks go: a word, or an expression that writes one.
			const shown = source.slice(end + 1, close)
				.replace(/<svg[\s\S]*?<\/svg>/g, '').replace(/<[A-Z][^>]*\/>/g, '').replace(/\{[#:/][^}]*\}/g, '')
				.replace(/<img\b[^>]*\balt=(?!"")[^>]*>/g, 'name').replace(/<[^>]*>/g, '');
			if (!/[\p{L}]/u.test(shown)) nameless.push(`${file}: ${source.slice(index, close).slice(0, 160)}`);
		}
	}
	assert.ok(seen > 150, `only ${seen} buttons were read`);
	assert.deepEqual(nameless, []);
});
