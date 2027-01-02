import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { compile } from 'svelte/compiler';
import { render } from 'svelte/server';
import { ja } from '../i18n/ja';
import { en } from '../i18n/en';

const source = readFileSync(new URL('./PipelineStatus.svelte', import.meta.url), 'utf8');
const notice = source.slice(source.indexOf('{#if patch}'), source.indexOf('{#if completionIssues'));
const harness = `<script>
	let { patch, strings, language } = $props();
	const t = () => strings, getLang = () => language, committedDdl = 'original';
	const busy = false, actionError = null, interruptedSend = false, onApprove = () => {}, onDecline = () => {};
</script>${notice}`;
const code = compile(harness, { generate: 'server', filename: 'pipeline-patch.svelte' }).js.code
	.replace(/(['"])svelte\/internal\/server\1/g, JSON.stringify(import.meta.resolve('svelte/internal/server')));
const component = (await import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'))).default;

for (const [language, strings, separator] of [['ja', ja, '、'], ['en', en, ', ']] as const) {
	const view = (patch: unknown) => render(component, { props: { patch, strings, language } }).body;
	test(`${language}: unread words appear in author order between comparison and actions`, () => {
		const html = view({ tag: 'awaiting_patch_approval', candidate: { source: 'proposal' }, unread_words_not_kept: [
			{ hole_id: 'one', words: ['青い', '<b>作者</b>'] },
			{ hole_id: 'two', words: ['  unchanged  '] },
		] });
		assert.ok(html.includes(strings.pipelineUnreadNotKeptTitle));
		assert.ok(html.includes(strings.pipelineUnreadNotKeptHint));
		const code = html.match(/<code(?:\s[^>]*)?>(.*?)<\/code>/s)?.[1];
		assert.ok(code);
		assert.ok(!code.includes('<b>'));
		assert.equal(code.replaceAll('&lt;', '<').replaceAll('&gt;', '>').replaceAll('&amp;', '&'),
			`青い${separator}<b>作者</b>${separator}  unchanged  `);
		assert.ok(html.indexOf('pipeline-comparison') < html.indexOf('pipeline-unread-not-kept'));
		assert.ok(html.indexOf('pipeline-unread-not-kept') < html.indexOf('pipeline-actions'));
	});

	test(`${language}: absent or empty unread words add no notice`, () => {
		for (const unread of [undefined, [], [{ hole_id: 'one', words: [] }]]) {
			const html = view({ tag: 'awaiting_patch_approval', candidate: { source: 'proposal' }, unread_words_not_kept: unread });
			assert.ok(!html.includes('pipeline-unread-not-kept'));
			assert.ok(!html.includes(strings.pipelineUnreadNotKeptTitle));
		}
		assert.ok(!view(null).includes('pipeline-unread-not-kept'));
	});
}
