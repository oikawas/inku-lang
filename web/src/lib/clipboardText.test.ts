import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { copyText } from './clipboardText';

type Fake = { written: string[]; commanded: string[]; attached: number; allowed: boolean };

function install(clipboard: { writeText: (text: string) => Promise<void> } | undefined): Fake {
	const fake: Fake = { written: [], commanded: [], attached: 0, allowed: true };
	let selected = '';
	Object.defineProperty(globalThis, 'navigator', { value: { clipboard }, configurable: true });
	Object.defineProperty(globalThis, 'document', {
		configurable: true,
		value: {
			createElement: () => ({
				value: '', style: {}, setAttribute() {},
				select() { selected = this.value; }
			}),
			body: { appendChild: () => { fake.attached += 1; }, removeChild: () => { fake.attached -= 1; } },
			execCommand: (command: string) => { fake.commanded.push(`${command}:${selected}`); return fake.allowed; }
		}
	});
	return fake;
}

test('the Clipboard API is used when it answers, and the textarea way when it is missing or refuses (11-28 review F)', async () => {
	const answered = install({ writeText: async (text) => { answered.written.push(text); } });
	await copyText('work-1');
	assert.deepEqual(answered.written, ['work-1']);
	assert.deepEqual(answered.commanded, []);

	const missing = install(undefined);
	await copyText('work-2');
	assert.deepEqual(missing.commanded, ['copy:work-2']);
	assert.equal(missing.attached, 0, 'the textarea is removed again');

	const refused = install({ writeText: async () => { throw new Error('NotAllowedError'); } });
	await copyText('work-3');
	assert.deepEqual(refused.commanded, ['copy:work-3']);
});

test('a browser that refuses both ways is a failure, not a copy', async () => {
	const refused = install(undefined);
	refused.allowed = false;
	await assert.rejects(copyText('work-4'));
	assert.equal(refused.attached, 0);
});

test('the page, the library and the lineage panel share the one copy', () => {
	for (const path of ['./components/HistoryManager.svelte', './components/LineagePanel.svelte', '../routes/+page.svelte']) {
		const source = readFileSync(new URL(path, import.meta.url), 'utf8');
		assert.match(source, /import \{ CopyOutcome \} from '\$lib\/copy-outcome\.svelte';/, path);
		assert.doesNotMatch(source, /execCommand\('copy'\)/, path);
	}
});
