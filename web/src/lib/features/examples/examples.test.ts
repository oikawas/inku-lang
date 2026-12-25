// The example descriptions: the account's lists, and the copy the settings edit.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { render } from 'svelte/server';
import '../../../../scripts/svelte-ssr-test-hooks.mjs';
import { en } from '../../i18n/en';
import { ja } from '../../i18n/ja';
import { installSettingsDefaults, type SettingsDefaults } from '../../settings-defaults';

const { createExampleTexts, exampleLanguages } = await import('./examples.svelte.ts');
const { getLang, setLang } = await import('../../i18n/index.svelte.ts');
const { default: ExamplePicker } = await import('./ExamplePicker.svelte' as string);
const { default: ExampleTextsSettings } = await import('../settings/ExampleTextsSettings.svelte' as string);

const FIRST = { ja: ['月', '舟'], en: ['moon', 'boat'] };
installSettingsDefaults({ example_descriptions: FIRST, limits: { example_descriptions: { count: 3, text: 5 } } } as SettingsDefaults);

/** A Server that keeps what it is sent; `next` replaces one answer. */
function server(start = FIRST) {
	const at = { texts: structuredClone(start), sent: [] as unknown[], next: null as (() => Promise<Response>) | null };
	const examples = createExampleTexts({
		apiFetch: async (path, init) => {
			assert.equal(path, '/api/auth/me/example-descriptions');
			if (init?.method === 'PUT') { at.sent.push(JSON.parse(String(init.body))); }
			if (at.next) { const answer = at.next; at.next = null; return answer(); }
			// A language left out stays as it is.
			if (init?.method === 'PUT') at.texts = { ...at.texts, ...JSON.parse(String(init.body)) };
			return Response.json(at.texts);
		},
		describeApiError: (detail) => String(detail)
	});
	return { at, examples };
}
const words = (rows: { text: string }[] | undefined) => rows?.map((row) => row.text);

test('texts are rewritten, added up to the limit, ordered, removed, and kept only by saving', async () => {
	const { at, examples } = server();
	assert.equal(examples.add('ja'), null, 'nothing to edit before the lists arrive');
	await examples.load();
	examples.startEditing();
	assert.equal(examples.dirty, false);

	const added = examples.add('ja')!;
	assert.equal(examples.dirty, false, 'an empty box is not a change');
	assert.equal(examples.add('ja'), null, 'the limit');
	examples.rows!.ja[2].text = ' 椿\r\n ';
	examples.move('ja', added, -1);
	assert.deepEqual(words(examples.rows?.ja), ['月', ' 椿\r\n ', '舟']);
	examples.move('ja', examples.rows!.ja[0].id, -1);
	examples.remove('ja', examples.rows!.ja[0].id);
	assert.deepEqual([examples.changed('ja'), examples.changed('en')], [true, false]);
	assert.deepEqual(at.sent, []);

	await examples.save();
	assert.deepEqual(at.sent, [{ ja: ['椿', '舟'] }], 'only the language that was changed');
	assert.equal(examples.justSaved, true);
	assert.deepEqual(examples.saved, { ja: ['椿', '舟'], en: FIRST.en });
	assert.deepEqual([examples.dirty, examples.saving, examples.saveError], [false, false, null]);
	assert.deepEqual(words(examples.rows?.ja), ['椿', '舟']);

	// Back to the first texts, one language at a time, and saved like the rest.
	assert.deepEqual([examples.isFirst('ja'), examples.isFirst('en')], [false, true]);
	examples.putBack('ja');
	assert.deepEqual([examples.isFirst('ja'), examples.dirty], [true, true]);
	await examples.save();
	assert.deepEqual(at.texts, FIRST);
});

test('a text over the limit is not sent, and a refused save keeps the writing', async () => {
	const { at, examples } = server();
	await examples.load();
	examples.startEditing();
	examples.rows!.en[0].text = '123456';
	assert.equal(examples.canSave, false);
	await examples.save();
	assert.deepEqual(at.sent, []);

	examples.rows!.en[0].text = ' 𠮷𠮷𠮷𠮷𠮷 ';
	assert.equal(examples.canSave, true, 'counted by character, without the space around it');
	at.next = async () => Response.json({ detail: 'no' }, { status: 400 });
	await examples.save();
	assert.deepEqual([examples.saveError, examples.dirty, examples.saving], ['no', true, false]);
	assert.deepEqual(examples.saved, FIRST);

	// Reading the lists again leaves what is being written.
	await examples.load();
	assert.equal(examples.rows!.en[0].text, ' 𠮷𠮷𠮷𠮷𠮷 ');
	examples.discard();
	assert.deepEqual([words(examples.rows?.en), examples.saveError], [FIRST.en, null]);
});

test('what another window saved stays, except in the language being written here', async () => {
	const { at, examples } = server();
	await examples.load();
	examples.startEditing();
	examples.rows!.ja[0].text = '梅';
	at.texts = { ja: ['別の窓'], en: ['other'] };
	await examples.load();
	assert.deepEqual([words(examples.rows?.ja), words(examples.rows?.en)], [['梅', '舟'], ['other']]);
	assert.deepEqual([examples.changed('ja'), examples.changed('en')], [true, false]);
	at.texts = { ja: ['別の窓'], en: ['later'] };
	await examples.save();
	assert.deepEqual(at.texts, { ja: ['梅', '舟'], en: ['later'] });
	assert.deepEqual(words(examples.rows?.en), ['later']);
});

test('unsaved texts come back after the session ended by itself', async () => {
	const { examples } = server();
	await examples.load();
	examples.startEditing();
	assert.equal(examples.toKeep(), null);
	examples.rows!.en[0].text = 'plum ';
	examples.add('en');
	const kept = examples.toKeep()!;
	assert.deepEqual(kept, { en: ['plum ', 'boat', ''] });
	examples.forget();
	assert.equal(examples.dirty, false);
	examples.putWritingBack(kept);
	assert.equal(examples.dirty, true, 'still unsaved while the lists are read');
	await new Promise((done) => setTimeout(done));
	assert.deepEqual([words(examples.rows?.ja), words(examples.rows?.en), examples.canSave], [FIRST.ja, kept.en, true]);
	assert.deepEqual([examples.changed('ja'), examples.changed('en')], [false, true]);
});

test('an answer for the account that signed out shows nothing to the next one', async () => {
	const { at, examples } = server();
	let answer: (value: Response) => void = () => {};
	at.next = () => new Promise((done) => { answer = done; });
	const reading = examples.load();
	examples.forget();
	answer(Response.json({ ja: ['前の人'], en: [] }));
	await reading;
	assert.deepEqual([examples.saved, examples.rows, examples.loadFailed], [null, null, false]);

	await examples.load();
	examples.startEditing();
	examples.rows!.ja[0].text = '梅';
	at.next = () => new Promise((done) => { answer = done; });
	const saving = examples.save();
	assert.equal(examples.saving, true);
	examples.forget();
	answer(Response.json({ ja: ['梅'], en: [] }));
	await saving;
	assert.deepEqual([examples.saved, examples.rows, examples.saving], [null, null, false]);
});

test('a list that cannot be read says so and can be read again', async () => {
	const { at, examples } = server();
	const warn = console.warn;
	console.warn = () => {};
	at.next = async () => new Response(null, { status: 500 });
	try { await examples.load(); } finally { console.warn = warn; }
	assert.equal(examples.loadFailed, true);
	await examples.load();
	assert.deepEqual([examples.loadFailed, examples.saved], [false, FIRST]);
});

test('the window and the settings list the language of the screen first', async () => {
	assert.deepEqual([exampleLanguages('ja'), exampleLanguages('en')], [['ja', 'en'], ['en', 'ja']]);
	const { examples } = server({ ja: ['<月>', '舟'], en: [] });
	await examples.load();
	examples.startEditing();
	const language = getLang();
	const nothing = () => {};
	try {
		for (const [code, pack, order] of [['ja', ja, ['日本語', '英語']], ['en', en, ['English', 'Japanese']]] as const) {
			setLang(code);
			const picker = render(ExamplePicker, { props: { examples, onChoose: nothing, onEdit: nothing, onClose: nothing } } as never).body;
			const page = render(ExampleTextsSettings, { props: { examples } } as never).body;
			for (const body of [picker, page]) {
				const tabs = [...body.matchAll(/<button type="button" aria-pressed="(true|false)"[^>]*>([^<]*)</g)];
				assert.deepEqual(tabs.map((tab) => [tab[1], tab[2]]), [['true', order[0]], ['false', order[1]]]);
			}
			if (code === 'ja') {
				assert.deepEqual([...picker.matchAll(/class="example-text[^"]*">([^<]*)</g)].map((found) => found[1]), ['&lt;月>', '舟']);
				assert.equal((page.match(/<textarea/g) ?? []).length, 2);
			} else {
				assert.ok(picker.includes(pack.examplesEmpty) && page.includes(pack.examplesNone));
			}
		}
	} finally { setLang(language); }
});
