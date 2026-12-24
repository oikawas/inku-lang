import assert from 'node:assert/strict';
import { test } from 'node:test';
import { clearChatGPTReferences, clearModelReferences, configureModelReferences, disableModelReferences, loadModelReferences, modelReference, setModelReferenceRetryDelay } from './modelReferences';

test('reference requests use server answers and preserve the query order', async () => {
	clearModelReferences();
	const seen: unknown[] = [];
	configureModelReferences(async (_path, init) => {
		const { queries } = JSON.parse(String(init?.body));
		seen.push(...queries);
		return Response.json({ results: [{outcome:'ok', ref:'remote:resolved'}, {outcome:'ok',provider:'remote',model:'resolved'}] });
	});
	const queries = [{action:'qualify_ref',provider:'remote',ref:'raw'}, {action:'split_ref',ref:'remote:resolved'}] as const;
	await loadModelReferences([...queries]);
	assert.deepEqual(seen, queries);
	assert.equal(modelReference(queries[0])?.ref, 'remote:resolved');
	assert.deepEqual(modelReference(queries[1]), {outcome:'ok',provider:'remote',model:'resolved'});
});

test('a failed reference request can be retried and never caches the failed answer', async () => {
	clearModelReferences();
	let calls = 0;
	configureModelReferences(async () => ++calls === 1 ? new Response('', {status:503}) : Response.json({results:[{outcome:'ok',ref:'provider:model'}]}));
	const query = {action:'qualify_ref',provider:'provider',ref:'model'} as const;
	await assert.rejects(loadModelReferences([query]), /503/);
	await loadModelReferences([query]);
	assert.equal(modelReference(query)?.ref, 'provider:model');
	assert.equal(calls, 2);
});

test('clearing a ChatGPT registration drops its names but keeps unrelated references', async () => {
	clearModelReferences();
	configureModelReferences(async () => Response.json({results:[
		{outcome:'ok', provider:'chatgpt', model:'private', provider_label:'ChatGPT plan', model_label:'Private'},
		{outcome:'ok', provider:'openai', model:'public', provider_label:'OpenAI', model_label:'Public'}
	]}));
	const privateRef = {action:'resolve_display',ref:'chatgpt:private'} as const;
	const publicRef = {action:'resolve_display',ref:'openai:public'} as const;
	await loadModelReferences([privateRef, publicRef]);
	clearChatGPTReferences();
	assert.equal(modelReference(publicRef)?.model_label, 'Public');
	assert.equal(modelReference(privateRef), undefined);
});

test('the screen language is sent and each language keeps its own answer', async () => {
	clearModelReferences();
	let lang = 'ja';
	const sent: string[] = [];
	configureModelReferences(async (_path, init) => {
		const body = JSON.parse(String(init?.body));
		sent.push(body.language);
		const label = body.language === 'ja' ? 'ChatGPT でサインイン' : 'Sign in with ChatGPT';
		return Response.json({ results: [{outcome:'ok', provider:'chatgpt', model:'gpt-6.1-sol', provider_label:label, provider_abbreviation:'SIWC', model_label:'GPT-6.1 Sol'}] });
	}, () => lang);
	const query = {action:'resolve_display', ref:'chatgpt:gpt-6.1-sol'} as const;
	await loadModelReferences([query]);
	assert.equal(modelReference(query)?.provider_label, 'ChatGPT でサインイン');
	lang = 'en';
	assert.equal(modelReference(query), undefined);
	await loadModelReferences([query]);
	assert.equal(modelReference(query)?.provider_label, 'Sign in with ChatGPT');
	assert.equal(modelReference(query)?.provider_abbreviation, 'SIWC');
	assert.deepEqual([...new Set(sent)], ['ja', 'en']);
	configureModelReferences(async () => Response.json({results:[]}), () => 'en');
});

test('signed-out lookups do not send a reference request', async () => {
	let calls = 0;
	configureModelReferences(async () => { calls++; return Response.json({results:[]}); });
	disableModelReferences();
	assert.equal(modelReference({action:'split_ref',ref:'private:model'}), undefined);
	await Promise.resolve();
	assert.equal(calls, 0);
});

const settle = (milliseconds = 0) => new Promise((resolve) => setTimeout(resolve, milliseconds));
const named = (query: { ref: string }) => ({ outcome: 'ok', provider: 'chatgpt', model: query.ref.replace('chatgpt:', ''), display_name: `SIWC / ${query.ref.replace('chatgpt:', '')}` });

test('a name the screen shows is asked for again when its answer is lost', async () => {
	clearModelReferences();
	setModelReferenceRetryDelay(1);
	let calls = 0;
	configureModelReferences(async (_path, init) => ++calls < 3 ? new Response('', { status: 503 })
		: Response.json({ results: JSON.parse(String(init?.body)).queries.map(named) }), () => 'en');
	const query = { action: 'resolve_display', ref: 'chatgpt:gpt-6.3-astra' } as const;
	assert.equal(modelReference(query), undefined);
	await settle(40);
	assert.equal(calls, 3);
	assert.equal(modelReference(query)?.display_name, 'SIWC / gpt-6.3-astra');
	setModelReferenceRetryDelay(2000);
});

test('a name asked for while the sign-in changes is asked for again', async () => {
	clearModelReferences();
	let calls = 0;
	configureModelReferences(async (_path, init) => {
		if (++calls === 1) clearChatGPTReferences();
		return Response.json({ results: JSON.parse(String(init?.body)).queries.map(named) });
	}, () => 'en');
	const query = { action: 'resolve_display', ref: 'chatgpt:gpt-6.3-astra' } as const;
	assert.equal(modelReference(query), undefined);
	await settle(5);
	assert.equal(calls, 2);
	assert.equal(modelReference(query)?.display_name, 'SIWC / gpt-6.3-astra');
});

test('one refused reference does not take the other names with it, and is not asked for in a loop', async () => {
	clearModelReferences();
	let calls = 0;
	configureModelReferences(async (_path, init) => {
		calls++;
		return Response.json({ results: JSON.parse(String(init?.body)).queries.map((query: { ref: string }) => query.ref === 'gone' ? { outcome: 'refused' } : named(query)) });
	}, () => 'en');
	const query = { action: 'resolve_display', ref: 'chatgpt:gpt-6.3-astra' } as const;
	modelReference({ action: 'resolve_display', ref: 'gone' });
	modelReference(query);
	await settle(5);
	assert.equal(calls, 1);
	assert.equal(modelReference(query)?.display_name, 'SIWC / gpt-6.3-astra');
});

test('switching the screen language during a request files the answer under the language it was asked in', async () => {
	clearModelReferences();
	let lang = 'ja';
	configureModelReferences(async (_path, init) => {
		const body = JSON.parse(String(init?.body));
		lang = 'en';
		return Response.json({ results: body.queries.map((query: { ref: string }) => ({ ...named(query), provider_label: body.language })) });
	}, () => lang);
	const query = { action: 'resolve_display', ref: 'chatgpt:gpt-6.3-astra' } as const;
	await loadModelReferences([query]);
	assert.equal(modelReference(query), undefined);
	await settle(5);
	assert.equal(modelReference(query)?.provider_label, 'en');
	configureModelReferences(async () => Response.json({ results: [] }), () => 'en');
});
