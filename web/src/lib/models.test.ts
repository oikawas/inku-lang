// Run with: npm run test:unit  (node:test, no test dependency)
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { classifyReadiness, modelReadiness, missingApiKey } from './model-readiness.ts';
import { preferredVisionModel, costFieldDisplay, modelDisplayName, modelShortName, modelStripName, pickerSelection, splitModelReference, type ProviderGroup } from './models.ts';

test('image selection uses a usable saved model, shipping default, drawing model, then first available', () => {
	const groups = [{ id: 'api', label: 'API', models: ['off', 'first', 'drawing', 'default', 'saved'].map(id =>
		({ id, label: id, routing_available: id !== 'off' })) }];
	const pick = (saved: string, shipped: string, drawing: string) => preferredVisionModel(groups,
		['api', saved], ['api', shipped], ['api', drawing])?.model;
	assert.equal(pick('saved', 'default', 'drawing'), 'saved');
	assert.equal(pick('', 'default', 'drawing'), 'default');
	assert.equal(pick('off', 'default', 'drawing'), 'default');
	assert.equal(pick('gone', 'off', 'drawing'), 'drawing');
	assert.equal(pick('off', '', 'gone'), 'first');
	assert.equal(preferredVisionModel([]), undefined);
});

const GROUPS: ProviderGroup[] = [
	{
		id: 'nim',
		label: 'NVIDIA NIM (Cloud)',
		models: [
			{ id: 'google/gemma-4-31b-it', label: 'google/gemma-4-31b-it', qualified_id: 'nim:google/gemma-4-31b-it' },
			{ id: 'plain-model', label: 'Plain Model', qualified_id: 'nim:plain-model' },
		],
	} as ProviderGroup,
];

test('a disconnected ChatGPT reference stays qualified even with an empty explicit catalog', () => {
	assert.deepEqual(splitModelReference('chatgpt:model', []), { provider: 'chatgpt', model: 'model' });
	assert.equal(pickerSelection(GROUPS, 'chatgpt:plain-model').selected, null);
});

test('the display name comes from core and the short name is the API id', () => {
	const long = modelDisplayName('nim:plain-model', GROUPS);
	const short = modelShortName('nim:plain-model', GROUPS);
	assert.equal(long, 'NVIDIA NIM (Cloud) / plain-model');
	assert.equal(short, 'plain-model');
});

test('Sign in with ChatGPT uses the core display and history labels', () => {
	assert.equal(modelDisplayName('chatgpt:model'), 'SIWC / model');
	assert.equal(modelShortName('chatgpt:model'), 'model');
	assert.equal(modelStripName('chatgpt:model'), 'SIWC model');
});

test('model selection and administration show ids instead of saved labels', () => {
	const paths = ['./components/ModelCardPicker.svelte', './features/settings/ModelSelectionSettings.svelte',
		'./features/settings/ModelAdministrationSettings.svelte', './features/model-inspection/state.svelte.ts'];
	for (const path of paths) {
		const source = readFileSync(new URL(path, import.meta.url), 'utf8');
		assert.doesNotMatch(source, /\{(?:selected\?\.model|model)\.label\}/, path);
		assert.doesNotMatch(source, /label:\s*model\.label/, path);
		assert.doesNotMatch(source, /\.models\.find\([^\n]+\)\?\.label/, path);
		assert.doesNotMatch(source, /aria-label=\{`\$\{model\.label\}/, path);
		assert.match(source, /model\.id/, path);
	}
});

test('the vendor prefix of a served id is retained', () => {
	assert.equal(modelShortName('nim:google/gemma-4-31b-it', GROUPS), 'google/gemma-4-31b-it');
});

test('all slashes in a served id are retained', () => {
	assert.equal(modelShortName('nim:a/b/c', GROUPS), 'a/b/c');
});

test('nothing in, nothing out', () => {
	assert.equal(modelShortName(''), '');
	assert.equal(modelShortName(null), '');
	assert.equal(modelShortName(undefined), '');
	assert.equal(modelShortName('   '), '');
});

test('the name is never truncated', () => {
	// Two models that differ only in their tail must not come back equal: a
	// truncating short name would make gemma-4-31b-it and gemma-4-31b-it-v2 the
	// same word on the card.
	const a = modelShortName('nim:google/gemma-4-31b-it', GROUPS);
	const b = modelShortName('nim:google/gemma-4-31b-it-v2', GROUPS);
	assert.notEqual(a, b);
	assert.equal(b, 'google/gemma-4-31b-it-v2');
});

test('I-297: the picker knows when it has nothing to offer, and when the stored id is not offered', () => {
	const empty = [{ id: 'nim', label: 'NVIDIA NIM (Cloud)', models: [] } as unknown as ProviderGroup];
	assert.deepEqual(pickerSelection(empty, 'nim:google/gemma-4-31b-it'), { groups: [], selected: null, notInList: true });
	assert.deepEqual(pickerSelection([], ''), { groups: [], selected: null, notInList: false });

	const found = pickerSelection(GROUPS, 'nim:google/gemma-4-31b-it');
	assert.equal(found.selected?.model.id, 'google/gemma-4-31b-it');
	assert.equal(found.notInList, false);
	assert.equal(pickerSelection(GROUPS, 'plain-model').selected?.model.label, 'Plain Model');

	// Unpublished, retired, or from a provider no longer listed: named as it stands, marked.
	const gone = pickerSelection(GROUPS, 'nim:google/gemma-3-27b-it');
	assert.equal(gone.selected, null);
	assert.equal(gone.notInList, true);
	assert.equal(gone.groups.length, GROUPS.filter((group) => group.models.length > 0).length);
});

test('drawing readiness distinguishes unpublished models, missing keys, sign-in and loading', () => {
 const groups = [{id:'openai', label:'OpenAI', requires_api_key:true, api_key_set:false, models:[{id:'example', label:'example', qualified_id:'openai:example'}]}, {id:'local', label:'Local', requires_api_key:false, api_key_set:false, models:[{id:'local', label:'local', qualified_id:'local:local'}]}] as ProviderGroup[];
 assert.equal(missingApiKey(groups[0]), true);
 assert.equal(missingApiKey(groups[1]), false);
 assert.deepEqual(modelReadiness('ready', groups, 'openai:example', true, false), {kind:'missing_key_admin',action:'settings',provider:'openai'});
 assert.deepEqual(modelReadiness('ready', groups, 'openai:example', false, false), {kind:'missing_key_user',action:'choose',provider:'openai'});
 assert.equal(modelReadiness('loading', groups, 'openai:example', true, false), null);
 assert.deepEqual(modelReadiness('ready', groups, 'chatgpt:example', true, false), {kind:'chatgpt_unavailable',action:null});
 assert.deepEqual(modelReadiness('ready', groups, 'chatgpt:example', true, true), {kind:'chatgpt_unpublished',action:'choose'});
 assert.deepEqual(modelReadiness('ready', [], 'chatgpt:example', true, false), {kind:'chatgpt_unavailable',action:null});
 assert.deepEqual(modelReadiness('ready', [], 'chatgpt:example', true, true), {kind:'chatgpt_unpublished',action:'choose'});
 assert.equal(modelReadiness('ready', [...groups, {id:'chatgpt', label:'ChatGPT', models:[{id:'example', label:'example', qualified_id:'chatgpt:example'}]}] as ProviderGroup[], 'chatgpt:example', true, true), null);
 assert.deepEqual(modelReadiness('ready', groups, 'missing:example', true, false), {kind:'unavailable',action:'choose'});
 assert.deepEqual(modelReadiness('ready', [], '', false, false), {kind:'no_models_user',action:null});
 const unavailable = [{id:'custom', label:'Custom', models:[{id:'x', label:'x', qualified_id:'custom:x', routing_available:false, routing_reason:'provider_url_invalid'}]}] as ProviderGroup[];
 assert.deepEqual(modelReadiness('ready', unavailable, 'custom:x', true, false), {kind:'unavailable',action:'choose'});
});

// The same cases the core answers (`model_readiness`); the Web classifies the same way.
test('readiness is classified as the core classifies it', () => {
 const fixture = JSON.parse(readFileSync(new URL('../../../core/crates/inku-pipeline/data/model-routing-cases.json', import.meta.url), 'utf8')) as {
  readiness_cases: { name: string; request: { groups: Parameters<typeof classifyReadiness>[0]; selected: string; plan_available: boolean }; expected: { state: string; provider?: string; alternative: boolean } }[];
 };
 assert.ok(fixture.readiness_cases.length >= 12);
 for (const row of fixture.readiness_cases) {
  const answer = classifyReadiness(row.request.groups, row.request.selected, row.request.plan_available);
  assert.equal(answer.state, row.expected.state, row.name);
  assert.equal(answer.alternative, row.expected.alternative, row.name);
  assert.equal(answer.provider, row.expected.provider, row.name);
 }
});

test('an administrator cost box shows Free for the core-given 0, N/A for none (even on a free row), and a written value as it is', () => {
	// The 0 the core gives a cost_free row is not a value: empty box, Free placeholder.
	assert.deepEqual(costFieldDisplay({ cost_free: true, cost_usd_llm: 0 }, 'cost_usd_llm', '無償'), { value: '', placeholder: '無償' });
	// A cost_free row has a 0 only for the uses the model has: a model that cannot read
	// images (NVIDIA laguna-xs-2.1) has no Vision value, which reads N/A, not Free.
	assert.deepEqual(costFieldDisplay({ cost_free: true }, 'cost_usd_llm', '無償'), { value: '', placeholder: 'N/A' });
	// A nonzero cost written on a free row is kept by the core and shown.
	assert.deepEqual(costFieldDisplay({ cost_free: true, cost_usd_llm: 0.02 }, 'cost_usd_llm', 'Free'), { value: 0.02, placeholder: 'N/A' });
	// Without the mark: no cost is N/A, a measured 0 stays 0.
	assert.deepEqual(costFieldDisplay({}, 'cost_usd_llm', 'Free'), { value: '', placeholder: 'N/A' });
	assert.deepEqual(costFieldDisplay({ cost_usd_llm: 0 }, 'cost_usd_llm', 'Free'), { value: 0, placeholder: 'N/A' });
});

test('the administrator cost boxes take their placeholder and value from costFieldDisplay', () => {
	const source = readFileSync(new URL('./features/settings/ModelAdministrationSettings.svelte', import.meta.url), 'utf8');
	assert.match(source, /costFieldDisplay\(draft, key, t\(\)\.settingsModelCostFree\)/);
	assert.match(source, /placeholder=\{shown\.placeholder\} value=\{shown\.value\}/);
});
