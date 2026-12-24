// Run with: npm run test:unit  (node:test, no test dependency)
//
// The five places that ask for a filtered listing (2026-12-08, the shared
// filter builder). The strip's fetchOffset, the library's fetch and openAt,
// and the library component's two group requests each send the four filters
// -- star, revision mark, share mark, model. The table below is what each of
// them sent before the filters were put on the request by one function: it was
// written down from origin/main 3364bca1e by running this file against it,
// and it is not to be regenerated. The query string is compared whole, so a
// change to a name, a value or the order of the arguments fails here.
//
// The two group requests live inside a Svelte component that node cannot
// mount. Their request-building lines are read out of the component and run
// with the component's variables supplied, from `const params = new
// URLSearchParams(` to the `try {` that sends it.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { HistoryManagerState, works } from './history-manager-harness.ts';
import { appendModelFilter, type LibraryModelFilter } from './features/library/model-filter.ts';

const { HistoryBrowsingState } = await import('./features/history/browsing-state.svelte.ts');
const shared: Record<string, unknown> = await import('./features/library/history-filters.ts').catch(() => ({}));

const here = path.dirname(new URL(import.meta.url).pathname);
const COMPONENT = fs.readFileSync(path.join(here, 'components/HistoryManager.svelte'), 'utf8');
const settle = () => new Promise<void>((resolve) => setImmediate(resolve));
const json = (value: unknown) => new Response(JSON.stringify(value));
const queryOf = (requestPath: string) => requestPath.slice(requestPath.indexOf('?') + 1);

type Filters = { starredOnly: boolean; forRevisionOnly: boolean; forShareOnly: boolean; modelFilter: LibraryModelFilter | null };
const NONE: Filters = { starredOnly: false, forRevisionOnly: false, forShareOnly: false, modelFilter: null };

/** The combinations every site is asked under. */
const COMBOS: Record<string, Filters> = {
	none: NONE,
	starred: { ...NONE, starredOnly: true },
	revision: { ...NONE, forRevisionOnly: true },
	share: { ...NONE, forShareOnly: true },
	model: { ...NONE, modelFilter: { label: 'GPT A', models: ['gpt-a', 'openai:gpt-a'], unrecorded: false } },
	unrecorded: { ...NONE, modelFilter: { label: 'No model record', models: [], unrecorded: true } },
	all: { starredOnly: true, forRevisionOnly: true, forShareOnly: true, modelFilter: { label: 'Claude B', models: ['claude-b'], unrecorded: true } },
};

/** What each site sent before the shared builder, combination by combination. Fixed; do not regenerate. */
const BEFORE: Record<string, Record<string, string>> = {
	'strip fetchOffset': {
		none: 'offset=0&limit=1&include_svg=false',
		starred: 'offset=0&limit=1&include_svg=false&starred=true',
		revision: 'offset=0&limit=1&include_svg=false&for_revision=true',
		share: 'offset=0&limit=1&include_svg=false&for_share=true',
		model: 'offset=0&limit=1&include_svg=false&model=gpt-a&model=openai%3Agpt-a',
		unrecorded: 'offset=0&limit=1&include_svg=false&model_unrecorded=true',
		all: 'offset=0&limit=1&include_svg=false&starred=true&for_revision=true&for_share=true&model=claude-b&model_unrecorded=true',
	},
	'strip fetchOffset anchored': {
		none: 'offset=0&limit=1&include_svg=false&anchor_id=anchor',
		starred: 'offset=0&limit=1&include_svg=false&starred=true&anchor_id=anchor',
		revision: 'offset=0&limit=1&include_svg=false&for_revision=true&anchor_id=anchor',
		share: 'offset=0&limit=1&include_svg=false&for_share=true&anchor_id=anchor',
		model: 'offset=0&limit=1&include_svg=false&model=gpt-a&model=openai%3Agpt-a&anchor_id=anchor',
		unrecorded: 'offset=0&limit=1&include_svg=false&model_unrecorded=true&anchor_id=anchor',
		all: 'offset=0&limit=1&include_svg=false&starred=true&for_revision=true&for_share=true&model=claude-b&model_unrecorded=true&anchor_id=anchor',
	},
	'library fetch': {
		none: 'offset=0&limit=5&q=&include_svg=false',
		starred: 'offset=0&limit=5&q=&include_svg=false&starred=true',
		revision: 'offset=0&limit=5&q=&include_svg=false&for_revision=true',
		share: 'offset=0&limit=5&q=&include_svg=false&for_share=true',
		model: 'offset=0&limit=5&q=&include_svg=false&model=gpt-a&model=openai%3Agpt-a',
		unrecorded: 'offset=0&limit=5&q=&include_svg=false&model_unrecorded=true',
		all: 'offset=0&limit=5&q=&include_svg=false&starred=true&for_revision=true&for_share=true&model=claude-b&model_unrecorded=true',
	},
	'library fetch trash': {
		none: 'offset=0&limit=5&q=&include_svg=false&trashed=true',
		starred: 'offset=0&limit=5&q=&include_svg=false&trashed=true&starred=true',
		revision: 'offset=0&limit=5&q=&include_svg=false&trashed=true&for_revision=true',
		share: 'offset=0&limit=5&q=&include_svg=false&trashed=true&for_share=true',
		model: 'offset=0&limit=5&q=&include_svg=false&trashed=true&model=gpt-a&model=openai%3Agpt-a',
		unrecorded: 'offset=0&limit=5&q=&include_svg=false&trashed=true&model_unrecorded=true',
		all: 'offset=0&limit=5&q=&include_svg=false&trashed=true&starred=true&for_revision=true&for_share=true&model=claude-b&model_unrecorded=true',
	},
	'library openAt': {
		none: 'anchor_id=anchor&offset=0&limit=1&q=&include_svg=false',
		starred: 'anchor_id=anchor&offset=0&limit=1&q=&include_svg=false&starred=true',
		revision: 'anchor_id=anchor&offset=0&limit=1&q=&include_svg=false&for_revision=true',
		share: 'anchor_id=anchor&offset=0&limit=1&q=&include_svg=false&for_share=true',
		model: 'anchor_id=anchor&offset=0&limit=1&q=&include_svg=false&model=gpt-a&model=openai%3Agpt-a',
		unrecorded: 'anchor_id=anchor&offset=0&limit=1&q=&include_svg=false&model_unrecorded=true',
		all: 'anchor_id=anchor&offset=0&limit=1&q=&include_svg=false&starred=true&for_revision=true&for_share=true&model=claude-b&model_unrecorded=true',
	},
	'component groups': {
		none: 'offset=12&limit=12&q=coast&include_svg=false&trashed=true&min_items=2',
		starred: 'offset=12&limit=12&q=coast&include_svg=false&trashed=true&starred=true&min_items=2',
		revision: 'offset=12&limit=12&q=coast&include_svg=false&trashed=true&for_revision=true&min_items=2',
		share: 'offset=12&limit=12&q=coast&include_svg=false&trashed=true&for_share=true&min_items=2',
		model: 'offset=12&limit=12&q=coast&include_svg=false&trashed=true&model=gpt-a&model=openai%3Agpt-a&min_items=2',
		unrecorded: 'offset=12&limit=12&q=coast&include_svg=false&trashed=true&model_unrecorded=true&min_items=2',
		all: 'offset=12&limit=12&q=coast&include_svg=false&trashed=true&starred=true&for_revision=true&for_share=true&model=claude-b&model_unrecorded=true&min_items=2',
	},
	'component group members': {
		none: 'limit=10000&q=coast&include_svg=false&trashed=true',
		starred: 'limit=10000&q=coast&include_svg=false&trashed=true&starred=true',
		revision: 'limit=10000&q=coast&include_svg=false&trashed=true&for_revision=true',
		share: 'limit=10000&q=coast&include_svg=false&trashed=true&for_share=true',
		model: 'limit=10000&q=coast&include_svg=false&trashed=true&model=gpt-a&model=openai%3Agpt-a',
		unrecorded: 'limit=10000&q=coast&include_svg=false&trashed=true&model_unrecorded=true',
		all: 'limit=10000&q=coast&include_svg=false&trashed=true&starred=true&for_revision=true&for_share=true&model=claude-b&model_unrecorded=true',
	},
};

async function stripQuery(filters: Filters, anchorId?: string): Promise<string> {
	const calls: string[] = [];
	const deps = {
		apiFetch: async (requestPath: string) => {
			calls.push(requestPath);
			return json({ items: works(1), total: 1, offset: 0 });
		},
		signedIn: () => true,
		drawing: () => false,
		visible: () => true,
		navigationLocked: () => false,
		currentHistoryId: () => null, canvasOccupied: () => false,
		currentItem: () => null,
		managerPageSize: () => 5,
		now: () => 10_000,
		onStarredFilterCleared: () => {},
		onOtherFilterCleared: () => {},
		onFiltersCleared: () => {},
	};
	const state = new HistoryBrowsingState(deps as unknown as ConstructorParameters<typeof HistoryBrowsingState>[0]);
	Object.assign(state, filters);
	await state.fetchOffset(0, anchorId ? { anchorId } : {});
	return queryOf(calls.at(-1)!);
}

function managerWith(filters: Filters, calls: string[]) {
	const manager = new HistoryManagerState(async (requestPath) => {
		calls.push(requestPath);
		return json({ items: works(1), total: 1, offset: 0 });
	}, () => {});
	Object.assign(manager, filters);
	manager.pageSize = 5;
	return manager;
}

async function libraryFetchQuery(filters: Filters, trash: boolean): Promise<string> {
	const calls: string[] = [];
	const manager = managerWith(filters, calls);
	manager.libraryInitialized = true;
	manager.open = true;
	if (trash) manager.view = 'trash';
	await manager.fetch({ page: 0 });
	return queryOf(calls.at(-1)!);
}

async function libraryOpenAtQuery(filters: Filters): Promise<string> {
	const calls: string[] = [];
	const manager = managerWith(filters, calls);
	manager.openWith([], 1, 0, 'anchor');
	await settle();
	return queryOf(calls.find((call) => call.includes('anchor_id='))!);
}

/** Run one of the component's request-building blocks with its variables supplied. */
function componentQuery(start: string, filters: Filters): string {
	const from = COMPONENT.indexOf(start);
	assert.ok(from > 0, `the component no longer builds a request with: ${start}`);
	const to = COMPONENT.indexOf('try {', from);
	// The one TypeScript-only mark in these lines: a non-null assertion.
	const block = COMPONENT.slice(from, to).replace(/\)!\)/g, '))');
	const scope: Record<string, unknown> = {
		...shared,
		appendModelFilter,
		lineageStartOffset: 0,
		lineageGroupPage: 1,
		lineageGroupPageSize: 12,
		groupSearch: 'coast',
		focusRequest: null,
		lineageAnchorVisit: 0,
		byDescription: false,
		currentLineageRootId: null,
		groupsRoute: '/api/history/lineages',
		lineageIncludeId: null,
		lineageThumbsMode: true,
		historyManagerView: 'trash',
		historyManagerStarredOnly: filters.starredOnly,
		historyManagerForRevisionOnly: filters.forRevisionOnly,
		historyManagerForShareOnly: filters.forShareOnly,
		historyManagerModelFilter: filters.modelFilter,
		historyManagerFilters: filters,
	};
	// eslint-disable-next-line no-new-func -- sloppy mode is what allows `with`.
	return new Function('scope', `with (scope) {\n${block}\nreturn params.toString();\n}`)(scope) as string;
}

const SITES: Record<string, (filters: Filters) => Promise<string> | string> = {
	'strip fetchOffset': (filters) => stripQuery(filters),
	'strip fetchOffset anchored': (filters) => stripQuery(filters, 'anchor'),
	'library fetch': (filters) => libraryFetchQuery(filters, false),
	'library fetch trash': (filters) => libraryFetchQuery(filters, true),
	'library openAt': (filters) => libraryOpenAtQuery(filters),
	'component groups': (filters) => componentQuery('const params = new URLSearchParams({ offset: String(lineageStartOffset', filters),
	'component group members': (filters) => componentQuery("const params = new URLSearchParams({ limit: '10000'", filters),
};

for (const [site, run] of Object.entries(SITES)) {
	test(`${site} sends the same query it sent before the shared builder`, async () => {
		const now: Record<string, string> = {};
		for (const [combo, filters] of Object.entries(COMBOS)) now[combo] = await run(filters);
		if (process.env.PRINT_FILTER_QUERIES) console.log(JSON.stringify({ [site]: now }, null, '\t'));
		assert.deepEqual(now, BEFORE[site]);
	});
}
