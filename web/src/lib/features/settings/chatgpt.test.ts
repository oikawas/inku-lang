import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { test } from 'node:test';
import { compile, compileModule } from 'svelte/compiler';
import { render } from 'svelte/server';
import { ja } from '../../i18n/ja';
import ts from 'typescript';

// Execute the actual rune controller, without a browser or a real account.
const source = ts.transpileModule(readFileSync(new URL('./chatgpt.svelte.ts', import.meta.url), 'utf8'), {
	compilerOptions: { target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext }
}).outputText;
const generated = compileModule(source, { filename: 'chatgpt.svelte.js', generate: 'client' }).js.code
	.replace(/(['"])svelte\/internal\/client\1/g, JSON.stringify(import.meta.resolve('svelte/internal/client')));
const { createChatGPTSettings } = await import('data:text/javascript;base64,' + Buffer.from(generated).toString('base64'));

const response = (value: unknown) => new Response(JSON.stringify(value), { headers: { 'Content-Type': 'application/json' } });
// The shared core's answers (Sign in with ChatGPT), which the Server returns from /view and /models/draft.
const SIGN_IN_CASES = (JSON.parse(readFileSync(new URL('../../../../../core/crates/inku-pipeline/data/sign-in-cases.json', import.meta.url), 'utf8')) as {
	cases: { name: string; request: Record<string, unknown>; answer: Record<string, unknown> }[];
}).cases;
// /models/draft answers recorded from the shared core for the exact requests these tests send
// (server/tests/test_sign_in_cases.py checks that the core still gives them).
const DRAFT_ANSWERS = JSON.parse(readFileSync(new URL('./chatgpt-draft-answers.json', import.meta.url), 'utf8')) as
	{ request: Record<string, unknown>; answer: Record<string, unknown> }[];
const canonical = (value: unknown): string => JSON.stringify(value, (_key, item) => item && typeof item === 'object' && !Array.isArray(item)
	? Object.fromEntries(Object.entries(item).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))) : item);
// INKU_RECORD_DRAFT_REQUESTS=<file> writes the requests out, to record their answers again.
const recordedRequests: unknown[] = [];
process.on('exit', () => {
	if (process.env.INKU_RECORD_DRAFT_REQUESTS) writeFileSync(process.env.INKU_RECORD_DRAFT_REQUESTS, JSON.stringify(recordedRequests));
});
const coreDraftAnswer = (request: unknown): any => {
	recordedRequests.push(request);
	const row = DRAFT_ANSWERS.find((entry) => canonical(entry.request) === canonical(request));
	if (!row) throw new Error('no recorded core answer for ' + JSON.stringify(request));
	return row.answer;
};
const signInCase = (name: string): any => {
	const { schema: _schema, outcome: _outcome, ...answer } = SIGN_IN_CASES.find((row) => row.name === name)!.answer;
	return answer;
};
// What the Server's /authorize adds from the core: where the URL may open and how long to wait.
const SIGN_IN_ATTEMPT = { authorization_endpoint: 'https://auth.openai.com/api/accounts/authorize', deadline_seconds: 300 };
// The publication as the Server answers it: every model with its purposes (the core's default is
// both), the group the core builds from the descriptor with those models, and the state.
const publicationAnswer = (saved: { models: any[] }) => {
	const models = saved.models.map((model) => ({ ...model, purposes: model.purposes ?? ['llm', 'vision'] }));
	return { ...saved, models, state: 'connected',
		group: { id: 'chatgpt', label: 'Sign in with ChatGPT', labels: { ja: 'ChatGPT でサインイン', en: 'Sign in with ChatGPT' },
			abbreviation: 'SIWC', usage_url: 'https://chatgpt.com/settings/usage', kind: 'chatgpt_responses', requires_api_key: false, models } };
};
const state = (label: string) => ({ available: true, reason: null, self_hosted: true, active_profile_id: 'profile', profiles: [{ id: 'profile', label, state: 'connected' }] });

test('completed authorization refreshes the catalog once and keeps login successful on refresh failure', async () => {
	const previousWindow = globalThis.window, previousTimer = globalThis.setTimeout, previousClear = globalThis.clearTimeout;
	let scheduled: (() => void) | undefined;
	(globalThis as any).window = { open() {} };
	(globalThis as any).setTimeout = (callback: () => void) => { scheduled = callback; return 1; };
	(globalThis as any).clearTimeout = () => {};
	try {
		for (const failed of [false, true]) {
			const requests: string[] = [];
			let available: string[] = [], cached = false;
			let finish!: () => void;
			const finished = new Promise<void>((resolve) => { finish = resolve; });
			const connection = createChatGPTSettings({
				owner: () => 'owner', available: () => true, invalidate() {}, changed() { available = cached ? ['previously-published'] : []; finish(); },
				apiFetch: async (url: string) => {
					requests.push(url);
					// A sign-in again carries the kept id token as id_token_hint (the author, 2026-11-14).
					if (url.endsWith('/authorize')) return response({ ...SIGN_IN_ATTEMPT, attempt_id: 'attempt', authorization_url: 'https://auth.openai.com/api/accounts/authorize?id_token_hint=kept' });
					if (url.endsWith('/attempts/attempt')) return response({ status: 'completed', profile_id: 'profile', code: null });
					if (url.endsWith('/models/refresh')) { cached = !failed; return failed ? new Response(JSON.stringify({ detail: { code: 'chatgpt_auth_unavailable' } }), { status: 403 }) : response({ models: [{ id: 'previously-published' }], enabled_models: { 'previously-published': true } }); }
					return response(state('Account'));
				}
			});
			await connection.load();
			assert.equal(requests.filter((url) => url.endsWith('/models/refresh')).length, 0);
			await connection.authorize(true);
			scheduled!();
			await finished;
			assert.equal(requests.filter((url) => url.endsWith('/models/refresh')).length, 1);
			assert.equal(connection.state.profiles[0].state, 'connected');
			assert.equal(connection.code, failed ? 'chatgpt_auth_unavailable' : null);
			assert.deepEqual(available, failed ? [] : ['previously-published']);
			connection.reset();
		}
	} finally {
		(globalThis as any).window = previousWindow;
		globalThis.setTimeout = previousTimer;
		globalThis.clearTimeout = previousClear;
	}
});

test('failed authorization does not refresh the catalog', async () => {
	const previousWindow = globalThis.window, previousTimer = globalThis.setTimeout, previousClear = globalThis.clearTimeout;
	let scheduled: (() => void) | undefined, fetches = 0, finish!: () => void;
	const finished = new Promise<void>((resolve) => { finish = resolve; });
	(globalThis as any).window = { open() {} };
	(globalThis as any).setTimeout = (callback: () => void) => { scheduled = callback; return 1; };
	(globalThis as any).clearTimeout = () => {};
	const connection = createChatGPTSettings({
		owner: () => 'owner', available: () => true, invalidate() {}, changed() { finish(); },
		apiFetch: async (url: string) => {
			if (url.endsWith('/authorize')) return response({ ...SIGN_IN_ATTEMPT, attempt_id: 'attempt', authorization_url: 'https://auth.openai.com/api/accounts/authorize' });
			if (url.endsWith('/attempts/attempt')) return response({ status: 'failed', profile_id: 'profile', code: 'chatgpt_auth_rejected' });
			if (url.endsWith('/models/refresh')) fetches++;
			return response(state('Account'));
		}
	});
	try {
		await connection.load();
		await connection.authorize();
		scheduled!();
		await finished;
		assert.equal(fetches, 0);
		assert.equal(connection.code, 'chatgpt_auth_rejected');
	} finally { connection.reset(); (globalThis as any).window = previousWindow; globalThis.setTimeout = previousTimer; globalThis.clearTimeout = previousClear; }
});

test('a self-hosted Server with a fixed callback port signs in from this page, without the Mac helper', async () => {
	const previousWindow = globalThis.window, previousTimer = globalThis.setTimeout, previousClear = globalThis.clearTimeout;
	const opened: string[] = [], assigned: string[] = [], requests: string[] = [];
	let scheduled: (() => void) | undefined, finish!: () => void;
	const finished = new Promise<void>((resolve) => { finish = resolve; });
	(globalThis as any).window = { open(url: string) { opened.push(url); }, location: { assign(url: string) { assigned.push(url); } } };
	(globalThis as any).setTimeout = (callback: () => void) => { scheduled = callback; return 1; };
	(globalThis as any).clearTimeout = () => {};
	const direct = { ...state('Account'), self_hosted: true, local_helper: false };
	const connection = createChatGPTSettings({
		owner: () => 'owner', available: () => true, invalidate() {}, changed() { finish(); },
		apiFetch: async (url: string) => {
			requests.push(url);
			if (url.endsWith('/authorize')) return response({ ...SIGN_IN_ATTEMPT, attempt_id: 'attempt', authorization_url: 'https://auth.openai.com/api/accounts/authorize?redirect_uri=http%3A%2F%2F127.0.0.1%3A18455%2Fauth%2Fcallback' });
			if (url.endsWith('/attempts/attempt')) return response({ status: 'completed', profile_id: 'profile', code: null });
			if (url.endsWith('/models/refresh')) return response({ models: [] });
			return response(direct);
		}
	});
	try {
		await connection.load();
		await connection.authorize();
		assert.deepEqual(opened, ['https://auth.openai.com/api/accounts/authorize?redirect_uri=http%3A%2F%2F127.0.0.1%3A18455%2Fauth%2Fcallback']);
		assert.deepEqual(assigned, []);
		assert.equal(connection.helperUrl, null);
		assert.equal(connection.viewInput.attempt.helper, false);
		assert.equal(connection.viewInput.attempt.can_reopen, true);
		scheduled!();
		await finished;
		assert.ok(requests.some((url) => url.endsWith('/attempts/attempt')));
		assert.equal(requests.filter((url) => url.endsWith('/models/refresh')).length, 1);
		assert.equal(connection.code, null);
	} finally { connection.reset(); (globalThis as any).window = previousWindow; globalThis.setTimeout = previousTimer; globalThis.clearTimeout = previousClear; }
});

test('helper completion is detected by generation and refreshes only once', async () => {
	const owner = '00000000-0000-4000-8000-000000000001';
	const profile = '00000000-0000-4000-8000-000000000002';
	const previous = globalThis.window, previousTimer = globalThis.setTimeout, previousClear = globalThis.clearTimeout;
	(globalThis as any).window = { location: { assign() {} } };
	let scheduled: (() => void) | undefined;
	(globalThis as any).setTimeout = (callback: () => void) => { scheduled = callback; return 1; };
	(globalThis as any).clearTimeout = () => {};
	let generation = 1, fetches = 0, changes = 0;
	let finish!: () => void;
	const finished = new Promise<void>((resolve) => { finish = resolve; });
	const connection = createChatGPTSettings({
		owner: () => owner, available: () => true, invalidate() {}, changed() { changes++; finish(); },
		apiFetch: async (url: string) => {
			if (url.endsWith('/authorize')) return response({ action: 'local_helper', deadline_seconds: 300 });
			if (url.endsWith('/models/refresh')) { fetches++; return response({ models: [] }); }
			return response({ ...state('Account'), active_profile_id: profile, profiles: [{ id: profile, state: 'connected', generation }] });
		}
	});
	try {
		await connection.load();
		await connection.authorize();
		await connection.recheck();
		assert.equal(fetches, 0);
		generation = 2;
		scheduled!();
		await finished;
		await connection.recheck();
		assert.equal(fetches, 1);
		assert.equal(changes, 1);
		assert.equal(connection.state.profiles[0].generation, 2);
	} finally { connection.reset(); (globalThis as any).window = previous; globalThis.setTimeout = previousTimer; globalThis.clearTimeout = previousClear; }
});

test('self-hosted authorization keeps Brave and Japanese in the public Mac helper action', async () => {
	const owner = '00000000-0000-4000-8000-000000000001';
	const launched: string[] = [];
	const previous = globalThis.window;
	const previousNavigator = Object.getOwnPropertyDescriptor(globalThis, 'navigator');
	Object.defineProperty(globalThis, 'navigator', { configurable: true, value: { brave: { isBrave: async () => true } } });
	(globalThis as any).window = { location: { assign: (url: string) => launched.push(url) } };
	try {
		const connection = createChatGPTSettings({
			owner: () => owner, available: () => true, invalidate() {}, changed() {},
			apiFetch: async (url: string) => response(url.endsWith('/authorize') ? { action: 'local_helper', deadline_seconds: 300 } : state('Account'))
		});
		await connection.authorize(true);
		assert.equal(launched.length, 1);
		const url = new URL(launched[0]);
		assert.equal(url.protocol, 'inku-chatgpt:');
		assert.equal(url.hostname, 'connect');
		// No registration id: the helper's server signs in its one registration.
		assert.deepEqual([...url.searchParams], [['owner_id', owner], ['consent', '1'], ['browser', 'brave'], ['language', 'ja']]);
		assert.equal(ja.chatgptConnectHelper, 'inku ChatGPTで接続');
		assert.match(ja.chatgptLocalHelperHint, new RegExp(ja.chatgptConnectHelper));
		assert.doesNotMatch(ja.chatgptLocalHelperHint, /Chrome|helper|Continue with/);
		assert.equal(connection.helperUrl, url.href);
		assert.equal(connection.busy, false);
		connection.reset();
		assert.equal(connection.helperUrl, null);
		// After the account changed, a new registration (the core's `new_sign_in`).
		await connection.authorize(false, true);
		assert.deepEqual([...new URL(launched[1]).searchParams],
			[['owner_id', owner], ['consent', '0'], ['new_registration', '1'], ['browser', 'brave'], ['language', 'ja']]);
		connection.reset();
	} finally {
		(globalThis as any).window = previous;
		if (previousNavigator) Object.defineProperty(globalThis, 'navigator', previousNavigator);
		else Reflect.deleteProperty(globalThis, 'navigator');
	}
});

test('only the fixed server-selected container target enters the helper URI', async () => {
	const owner = '00000000-0000-4000-8000-000000000001';
	const launched: string[] = [];
	const previous = globalThis.window;
	(globalThis as any).window = { location: { assign: (url: string) => launched.push(url) } };
	try {
		let helperTarget: string | undefined = 'container';
		const connection = createChatGPTSettings({
			owner: () => owner, available: () => true, invalidate() {}, changed() {},
			apiFetch: async (url: string) => response(url.endsWith('/authorize') ? { action: 'local_helper', deadline_seconds: 300, helper_target: helperTarget } : state('Account'))
		});
		await connection.authorize();
		assert.equal(new URL(launched[0]).searchParams.get('target'), 'container');
		helperTarget = undefined;
		await connection.authorize();
		assert.equal(new URL(launched[1]).searchParams.has('target'), false);
		helperTarget = 'https://arbitrary.example/command';
		await connection.authorize();
		assert.equal(launched.length, 2);
		assert.equal(connection.code, 'chatgpt_operation_failed');
	} finally { (globalThis as any).window = previous; }
});

test('owner changes hide saved profiles and discard a late response; unconfirmed revocation stays visible', async () => {
	let owner = 'A', available = true, changes = 0;
	let deferred: ((response: Response) => void) | undefined;
	let slow = false;
	const connection = createChatGPTSettings({
		owner: () => owner, available: () => available, invalidate() {}, changed() { changes++; },
		apiFetch: async (url: string) => url.endsWith('sign-out')
			? response({ status: 'signed_out', revocation_confirmed: false })
			: slow ? new Promise<Response>((resolve) => { deferred = resolve; }) : response(state(owner))
	});
	await connection.load();
	assert.equal(connection.state.profiles[0].label, 'A');
	slow = true;
	const old = connection.load();
	await Promise.resolve();
	owner = 'B';
	assert.equal(connection.state, null);
	deferred!(response(state('A')));
	await old;
	assert.equal(connection.state, null);
	slow = false;
	await connection.load();
	await connection.signOut();
	// The shared core reports the unconfirmed revocation from what the screen passes it.
	assert.equal(connection.code, null);
	assert.deepEqual([connection.viewInput.last_operation, connection.viewInput.revocation_confirmed], ['sign_out', false]);
	assert.equal(changes, 1);
	available = false;
	assert.equal(connection.state, null);
	assert.equal(connection.code, null);
	assert.deepEqual([connection.viewInput.last_operation, connection.viewInput.revocation_confirmed], [null, null]);
	connection.reset();
});

test('connected guide leads to personal model settings with explicit publication and stale-owner protection', async () => {
	const viewSource = readFileSync(new URL('./ChatGPTSettings.svelte', import.meta.url), 'utf8')
		.replace("import { t } from '$lib/i18n/index.svelte';", `import { ja } from ${JSON.stringify(new URL('../../i18n/ja.ts', import.meta.url).href)}; const t = () => ja;`)
		// The decorative icon is not under test here; a no-op stands in for it.
		.replace("import InkuIcon from '$lib/components/InkuIcon.svelte';", 'const InkuIcon = () => {};')
		.replace("import { leaveUnasked } from '$lib/features/work/page-leave';", 'const leaveUnasked = (go) => go();');
	const viewCode = compile(viewSource, { filename: 'ChatGPTSettings.svelte', generate: 'server' }).js.code
		.replace(/(['"])svelte\/internal\/server\1/g, JSON.stringify(import.meta.resolve('svelte/internal/server')))
		.replace(/(['"])svelte\1/g, JSON.stringify(import.meta.resolve('svelte')));
	const view = (await import('data:text/javascript;base64,' + Buffer.from(viewCode).toString('base64'))).default;
	let deferred: ((value: Response) => void) | undefined;
	let changes = 0, owner = 'owner', admin = false, available = true;
	const connected = { ...state('Account'), profiles: [{ id: 'profile', label: 'Account', state: 'connected', generation: 1, scopes: ['chatgpt.tokens.use.direct'] }] };
	const connection = createChatGPTSettings({
		owner: () => owner, available: () => true, invalidate() {}, changed() { changes++; },
		apiFetch: async () => response(connected)
	});
	// Rendering a snapshot keeps SSR's destroy hook from cancelling the controller under test.
	// What it shows is the shared core's answer for a connected registration with the plan scope.
	const connectedView = signInCase('view: connected with the plan scope');
	const body = () => render(view, { props: { connection: {
		state: connection.state, code: connection.code, busy: connection.busy, viewInput: connection.viewInput,
		view: async () => connectedView, load() {}, cancel() {}
	}, initialView: connectedView, onOpenModelSettings() {} } }).body;
	await connection.load();
	assert.match(body(), new RegExp(ja.chatgptModelSettingsGuide));
	assert.match(body(), new RegExp(ja.chatgptOpenModelSettings));
	assert.doesNotMatch(body(), new RegExp(ja.chatgptRefreshModels));
	// Connected: no action of its own; sign-out stands apart with its notice.
	assert.doesNotMatch(body(), new RegExp('>' + ja.chatgptConnectHelper + '<'));
	assert.match(body(), new RegExp('>' + ja.chatgptSignOut + '<'));
	assert.match(body(), new RegExp(ja.chatgptStatus('chatgpt_disconnect_in_settings')));
	// Signed out: through the Mac helper, the button names the helper it opens; when the Server
	// receives the return itself (off a self-hosted Server, or on one with a fixed callback port,
	// as on Docker Desktop), it signs in, with no word of the helper.
	const signedOutView = signInCase('view: signed out');
	const signedOut = (selfHosted: boolean, localHelper: boolean) => render(view, { props: { connection: {
		state: { ...connection.state, self_hosted: selfHosted, local_helper: localHelper }, code: null, busy: false, viewInput: connection.viewInput,
		view: async () => signedOutView, load() {}, cancel() {} }, initialView: signedOutView, onOpenModelSettings() {} } }).body;
	assert.match(signedOut(true, true), new RegExp('>' + ja.chatgptConnectHelper + '<'));
	assert.match(signedOut(true, true), new RegExp(ja.chatgptLocalHelperHint));
	assert.doesNotMatch(signedOut(true, true), new RegExp(ja.chatgptSignIn));
	for (const selfHosted of [true, false]) {
		assert.match(signedOut(selfHosted, false), new RegExp('>' + ja.chatgptSignIn + '<'));
		assert.doesNotMatch(signedOut(selfHosted, false), new RegExp(ja.chatgptConnectHelper));
		assert.doesNotMatch(signedOut(selfHosted, false), new RegExp(ja.chatgptLocalHelperHint));
		assert.doesNotMatch(signedOut(selfHosted, false), new RegExp('>' + ja.chatgptSignOut + '<'));
	}
	// Another account: the one action is a sign-in with a new registration.
	const changedView = signInCase('view: another account signed in');
	const changed = render(view, { props: { connection: { state: connection.state, code: null, busy: false, viewInput: connection.viewInput,
		view: async () => changedView, load() {}, cancel() {} }, initialView: changedView, onOpenModelSettings() {} } }).body;
	assert.match(changed, new RegExp('>' + ja.chatgptNewSignIn + '<'));
	assert.match(changed, new RegExp(ja.chatgptStatus('chatgpt_account_changed')));

	const adminSource = ts.transpileModule(readFileSync(new URL('./model-administration.svelte.ts', import.meta.url), 'utf8')
		.replace("import { t } from '$lib/i18n/index.svelte';", `import { ja } from ${JSON.stringify(new URL('../../i18n/ja.ts', import.meta.url).href)}; const t = () => ja;`)
		.replace(/(['"])\$lib\/modelMeta\1/g, JSON.stringify(new URL('../../modelMeta.ts', import.meta.url).href))
		.replace(/(['"])\$lib\/models\1/g, JSON.stringify(new URL('../../models.ts', import.meta.url).href)), {
		compilerOptions: { target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext }
	}).outputText;
	const adminCode = compileModule(adminSource, { filename: 'model-administration.svelte.js', generate: 'client' }).js.code
		.replace(/(['"])svelte\/internal\/client\1/g, JSON.stringify(import.meta.resolve('svelte/internal/client')));
	const { createModelAdministration } = await import('data:text/javascript;base64,' + Buffer.from(adminCode).toString('base64'));
	const requests: { path: string; body?: unknown }[] = [];
	let saved = { profile_id: 'profile', generation: 1, models: [] as any[], enabled_models: {} as Record<string, boolean>,
		assessment_keys: ['recommendation_vision', 'recommendation_stage1', 'speed_label', 'comment_ja'] };
	const administration = createModelAdministration({
		currentUser: () => ({ id: owner, permission_groups: admin ? ['admins'] : ['users'] }), chatgptAvailable: () => available,
		loadAvailableModels() { changes++; }, requestConfirmation() {}, describeApiError() { return 'Error'; },
		apiFetch: async (path: string, init?: RequestInit) => {
			requests.push({ path, body: init?.body ? JSON.parse(String(init.body)) : undefined });
			if (path === '/api/settings/models') {
				assert.equal(admin, true);
				if (init?.method === 'PUT') {
					const body = JSON.parse(String(init.body));
					// A ChatGPT assessment is shared model settings, saved whole for the model that changed.
					if (body.providers?.chatgpt) {
						assert.deepEqual(body, { providers: { chatgpt: { models: [{ id: 'second-slug', label: 'First offered', recommendation_vision: 3, comment_ja: '共通の評価' }] } } });
						return response({ catalog: [], settings: { providers: {} } });
					}
					assert.deepEqual(Object.keys(body.providers), ['openai']);
				}
				return response({ catalog: [{ id: 'openai', label: 'OpenAI', models: [] }], settings: {
					providers: { openai: { base_url: '', api_key_set: false, api_key_hint: null, enabled_models: {} } }
				} });
			}
			assert.ok(path.startsWith('/api/me/chatgpt/'));
			if (path.endsWith('/models/draft')) return response(coreDraftAnswer(JSON.parse(String(init!.body))));
			if (path.endsWith('/refresh')) return new Promise<Response>((resolve) => { deferred = resolve; });
			if (init?.method === 'PUT') {
				const body = JSON.parse(String(init.body));
				assert.deepEqual(body, { profile_id: 'profile', generation: 1, published_models: ['second-slug'],
					model_purposes: { 'second-slug': ['vision'], 'first-slug': [] } });
				saved = { ...saved, models: [{ id: 'second-slug', label: 'First offered', purposes: ['vision'], enabled: true,
					recommendation_stage1: 4, comment_ja: '実測の評価' },
					{ id: 'first-slug', label: 'Second offered', purposes: [], enabled: false }], enabled_models: { 'second-slug': true, 'first-slug': false } };
			}
			return response(publicationAnswer(saved));
		}
	});
	await administration.loadModelSettings();
	assert.deepEqual(administration.modelCatalog.map((provider: any) => provider.id), ['chatgpt']);
	const pending = administration.fetchProviderModels('chatgpt');
	assert.equal(administration.modelSettingsLoading, true);
	assert.equal(administration.modelFetchResults.chatgpt.message, ja.chatgptStatus('chatgpt_models_loading'));
	saved = { ...saved, models: [{ id: 'second-slug', label: 'First offered', speed_label: 'Old speed' }, { id: 'first-slug', label: 'Second offered' }], enabled_models: { 'second-slug': false, 'first-slug': false } };
	deferred!(response(publicationAnswer(saved)));
	await pending;
	assert.deepEqual(administration.modelCatalog[0].models.map((model: any) => model.id), ['second-slug', 'first-slug']);
	assert.deepEqual(administration.modelCatalog[0].models[0].purposes, ['llm', 'vision']);
	assert.equal(administration.modelFetchResults.chatgpt.message, ja.chatgptModelsLoaded(2));
	assert.equal(await administration.saveModelProvider('chatgpt', { models: [
		{ id: 'second-slug', label: 'First offered', purposes: ['vision'], recommendation_stage1: 4, speed_label: '', comment_ja: '実測の評価' },
		{ id: 'first-slug', label: 'Second offered', purposes: [] }
	], enabled_models: { 'second-slug': true, 'first-slug': false } }), true);
	assert.equal(administration.modelSettings.providers.chatgpt.enabled_models['second-slug'], true);
	assert.deepEqual(administration.modelCatalog[0].models[0].purposes, ['vision']);
	assert.equal(administration.modelCatalog[0].models[0].recommendation_stage1, 4);
	assert.equal(administration.modelCatalog[0].models[0].comment_ja, '実測の評価');
	assert.equal(administration.modelCatalog[0].models[0].speed_label, undefined);
	assert.deepEqual(administration.modelSettings.providers.chatgpt.models[1].purposes, []);
	assert.equal(changes, 2);
	const failed = administration.fetchProviderModels('chatgpt');
	deferred!(new Response(JSON.stringify({ detail: { code: 'chatgpt_transport_unavailable' } }), { status: 503 }));
	await failed;
	assert.equal(administration.modelFetchResults.chatgpt.type, 'error');
	assert.equal(administration.modelSettings.providers.chatgpt.enabled_models['second-slug'], true);
	const late = administration.fetchProviderModels('chatgpt');
	owner = 'other';
	assert.equal(administration.modelSettings, null);
	deferred!(response(publicationAnswer(saved)));
	await late;
	assert.deepEqual(administration.modelCatalog, []);
	assert.equal(changes, 2);
	assert.equal(requests.filter((request) => request.body && (request.body as any).published_models).length, 1);
	administration.resetForLoggedOut();
	owner = 'owner'; admin = true;
	await administration.loadModelSettings();
	// Sign in with ChatGPT leads the list (the author, 2026-11-14).
	assert.deepEqual(administration.modelCatalog.map((provider: any) => provider.id), ['chatgpt', 'openai']);
	const before = requests.length;
	assert.equal(await administration.saveModelProvider('chatgpt', { models: [
		{ id: 'second-slug', label: 'First offered', purposes: ['vision'], recommendation_vision: 3, comment_ja: '共通の評価' },
		{ id: 'first-slug', label: 'Second offered', purposes: [] }
	], enabled_models: { 'second-slug': true, 'first-slug': false } }), true);
	// The shared core works out the save body and the changed assessment first (step 2, 2026-11-14).
	assert.deepEqual(requests.slice(before).map((request) => request.path), ['/api/me/chatgpt/models/draft', '/api/settings/models', '/api/me/chatgpt/models/settings']);
	await administration.saveModelSettings();
	assert.equal(administration.modelSettings.providers.chatgpt.enabled_models['second-slug'], true);
	assert.equal(changes, 4);
	admin = false;
	assert.deepEqual(administration.modelCatalog.map((provider: any) => provider.id), ['chatgpt']);
	assert.deepEqual(Object.keys(administration.modelSettings.providers), ['chatgpt']);
	available = false;
	assert.deepEqual(administration.modelCatalog, []);
	assert.deepEqual(administration.modelSettings.providers, {});
	administration.resetForLoggedOut();
	connection.reset();
});

test('personal publication picker exposes Vision use; the shared assessments are an administrator\'s to edit', async () => {
	const source = readFileSync(new URL('./ModelAdministrationSettings.svelte', import.meta.url), 'utf8')
		.replace("import { t } from '$lib/i18n/index.svelte';", `import { ja } from ${JSON.stringify(new URL('../../i18n/ja.ts', import.meta.url).href)}; const t = () => ja;`)
		// The badge component is not under test here; a no-op stands in for it.
		.replace("import ModelStatusBadges from '$lib/components/ModelStatusBadges.svelte';", 'const ModelStatusBadges = () => {};')
		.replace("import InkuIcon from '$lib/components/InkuIcon.svelte';", 'const InkuIcon = () => {};')
		.replace("from '$lib/modelMeta'", `from ${JSON.stringify(new URL('../../modelMeta.ts', import.meta.url).href)}`)
		.replace(/(['"])\$lib\/models\1/g, JSON.stringify(new URL('../../models.ts', import.meta.url).href))
		.replace("import './model-administration-settings.css';", '')
		// Open the existing dialog in the SSR fixture, without changing production props.
		.replace('</script>', "openModelPicker('chatgpt');\n</script>");
	const generated = compile(source, { filename: 'ModelAdministrationSettings.svelte', generate: 'server' }).js.code
		.replace(/(['"])svelte\/internal\/server\1/g, JSON.stringify(import.meta.resolve('svelte/internal/server')))
		.replace(/(['"])svelte\1/g, JSON.stringify(import.meta.resolve('svelte')));
	const view = (await import('data:text/javascript;base64,' + Buffer.from(generated).toString('base64'))).default;
	const models = [{ id: 'vision-model', label: 'Vision model', purposes: ['vision'], speed_label: 'Upstream speed', comment_ja: '接続元の評価' },
		{ id: 'no-purpose', label: 'Unused model', purposes: [] }];
	const picker = (personalOnly: boolean) => render(view, { props: {
		providerGroups: [{ id: 'chatgpt', label: ja.chatgptPlanLabel, models }], personalOnly,
		administration: { modelSettings: { providers: { chatgpt: { enabled_models: { 'vision-model': true, 'no-purpose': false } } } },
			modelFetchResults: {}, modelSettingsLoading: false }
	} }).body;
	const body = picker(true);
	assert.match(body, /<option value="vision">/);
	assert.match(body, /aria-label="vision-model LLM \/ Vision"/);
	assert.match(body, /aria-pressed="true"[^>]*>Vision<\/button>/);
	const unused = [...body.matchAll(/<article class="model-picker-entry">[\s\S]*?<\/article>/g)]
		.find(([row]) => row.includes('<strong>no-purpose</strong>'))?.[0];
	assert.ok(unused);
	assert.match(unused, /<input type="checkbox"[^>]*\bdisabled\b/);
	// Assessments are shared model settings (2026-10-13): a person publishes, an administrator assesses.
	assert.doesNotMatch(body, /<details class="model-metadata-editor">/);
	const administrator = picker(false);
	assert.match(administrator, /<details class="model-metadata-editor">/);
	assert.match(administrator, /Upstream speed/);
	assert.match(administrator, /接続元の評価/);
	for (const key of ['recommendation_llm', 'recommendation_vision'] as const) assert.ok(administrator.includes(ja.settingsModelRecommendationFields[key]));
	assert.ok(!administrator.includes(ja.settingsModelRecommendationFields.recommendation_stage1));
	assert.match(administrator, /平均秒数 Vision/);
});

test('sign-out posts to the one registration, and a return from the Mac helper re-reads the state', async () => {
	const owner = '00000000-0000-4000-8000-000000000001';
	const id = '00000000-0000-4000-8000-000000000002';
	const calls: string[] = [];
	let current: unknown = { ...state('Account'), profiles: [{ id, label: 'Account', state: 'signed_out', generation: 2, scopes: [] }] };
	let changes = 0;
	const previous = globalThis.window;
	(globalThis as any).window = { location: { assign() {} } };
	try {
		const connection = createChatGPTSettings({
			owner: () => owner, available: () => true, invalidate() {}, changed() { changes++; },
			apiFetch: async (url: string) => {
				calls.push(url);
				if (url.endsWith('/authorize')) return response({ action: 'local_helper', deadline_seconds: 300 });
				if (url.endsWith('/sign-out')) { current = { ...state('Account'), active_profile_id: id, profiles: [{ id, label: 'Account', state: 'signed_out', generation: 3, scopes: [] }] }; return response({ status: 'signed_out', revocation_confirmed: true }); }
				return response(current);
			}
		});
		await connection.load();
		await connection.recheck();
		assert.equal(calls.length, 1, 'no helper was opened, so a return does not re-read');
		await connection.authorize();
		assert.equal(connection.code, 'chatgpt_helper_requested');
		current = { ...state('Account'), profiles: [{ id, label: 'Account', state: 'connected', generation: 3, scopes: ['chatgpt.tokens.use.direct'] }] };
		await connection.recheck();
		assert.equal(connection.state.profiles[0].state, 'connected');
		assert.equal(connection.code, 'chatgpt_helper_requested');
		assert.ok(connection.helperUrl);
		assert.equal(changes, 1);
		await connection.recheck();
		assert.equal(changes, 1, 'an unchanged state does not reload the model lists');
		await connection.signOut();
		// The one registration: the active one, or else the only one.
		assert.ok(calls.some((url) => url === '/api/me/chatgpt/profiles/' + id + '/sign-out'));
		assert.equal(connection.state.profiles[0].state, 'signed_out');
		assert.equal(connection.code, null);
	} finally { (globalThis as any).window = previous; }
});
