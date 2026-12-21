// Run with: npm run test:unit  (node:test, no test dependency)
//
// The four filters of a history listing -- star, revision mark, share mark,
// model -- go on a request through one function, and every key that tells two
// requests or two cached pages apart goes through one function
// (features/library/history-filters.ts, 2026-12-08).
//
// Replaces two gates that counted sites: T-203 counted `params.set('for_share'`
// against `params.set('for_revision'` (I-191, where the fourth site -- the
// strip's own fetch, in another file -- was missed by searching for the
// existing filters), and the model-filter gate counted `appendModelFilter`
// against the share mark. Neither held the star or the revision mark. Here no
// source may write a filter onto a request by hand, so a new site has to call
// the shared function to carry any filter at all, and that carries all four.
//
// What each site sends is held, byte for byte against what it sent before, by
// the-filter-query-is-the-same-at-every-site.test.ts.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import {
	activeHistoryFilters,
	appendHistoryFilters,
	historyFiltered,
	historyFiltersKey,
	historyFiltersOf,
	NO_HISTORY_FILTERS,
	type HistoryFilters,
} from './features/library/history-filters.ts';

const here = path.dirname(new URL(import.meta.url).pathname);
const SRC = path.join(here, '..');
const read = (relative: string) => fs.readFileSync(path.join(here, relative), 'utf8');

const STATE = read('./historyManagerState.svelte.ts');
const COMPONENT = read('./components/HistoryManager.svelte');
const BROWSING = read('./features/history/browsing-state.svelte.ts');
const PAGE = read('../routes/+page.svelte');

const ALL: HistoryFilters = { starredOnly: true, forRevisionOnly: true, forShareOnly: true, modelFilter: { label: 'B', models: ['b', 'a'], unrecorded: true } };

/** Every product source under src/, tests and their harnesses left out. */
function productSources(): { name: string; source: string }[] {
	const found: { name: string; source: string }[] = [];
	const walk = (dir: string) => {
		for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
			const full = path.join(dir, entry.name);
			if (entry.isDirectory()) walk(full);
			else if (/\.(ts|svelte)$/.test(entry.name) && !entry.name.endsWith('.test.ts') && !entry.name.endsWith('-harness.ts')) {
				found.push({ name: path.relative(SRC, full), source: fs.readFileSync(full, 'utf8') });
			}
		}
	};
	walk(SRC);
	return found;
}

test('the four filters go on the wire in one order, as one function writes them', () => {
	const params = new URLSearchParams({ offset: '0' });
	appendHistoryFilters(params, ALL);
	params.set('min_items', '2');
	assert.equal(params.toString(), 'offset=0&starred=true&for_revision=true&for_share=true&model=b&model=a&model_unrecorded=true&min_items=2');
	const none = new URLSearchParams({ offset: '0' });
	appendHistoryFilters(none, NO_HISTORY_FILTERS);
	assert.equal(none.toString(), 'offset=0');
	// The marks are independent: each alone asks for itself only.
	for (const [field, wire] of [['starredOnly', 'starred'], ['forRevisionOnly', 'for_revision'], ['forShareOnly', 'for_share']] as const) {
		const one = new URLSearchParams();
		appendHistoryFilters(one, { ...NO_HISTORY_FILTERS, [field]: true });
		assert.equal(one.toString(), `${wire}=true`);
	}
});

test('one key for one set of filters; no filter keeps the seed key it always had', () => {
	assert.equal(historyFiltersKey(NO_HISTORY_FILTERS), '0|0|0|');
	// The order of a model filter's values does not make another question.
	assert.equal(
		historyFiltersKey({ ...ALL, modelFilter: { label: 'x', models: ['a', 'b'], unrecorded: true } }),
		historyFiltersKey(ALL),
	);
	const keys = new Set([
		NO_HISTORY_FILTERS,
		{ ...NO_HISTORY_FILTERS, starredOnly: true },
		{ ...NO_HISTORY_FILTERS, forRevisionOnly: true },
		{ ...NO_HISTORY_FILTERS, forShareOnly: true },
		{ ...NO_HISTORY_FILTERS, modelFilter: { label: 'a', models: ['a'], unrecorded: false } },
		{ ...NO_HISTORY_FILTERS, modelFilter: { label: 'none', models: [], unrecorded: true } },
		ALL,
	].map(historyFiltersKey));
	assert.equal(keys.size, 7, 'two different sets of filters share a key');
	assert.deepEqual(activeHistoryFilters(ALL), ['starred', 'forRevision', 'forShare', 'model']);
	assert.deepEqual(activeHistoryFilters(NO_HISTORY_FILTERS), []);
	assert.equal(historyFiltered(NO_HISTORY_FILTERS), false);
	assert.equal(historyFiltered({ ...NO_HISTORY_FILTERS, forShareOnly: true }), true);
	assert.deepEqual(historyFiltersOf({ ...ALL, extra: 1 } as HistoryFilters), ALL);
});

test('description language narrows alongside the existing filters and separates cached pages', () => {
	const filters: HistoryFilters = { ...ALL, instructionLang: 'ja' };
	const params = new URLSearchParams();
	appendHistoryFilters(params, filters);
	assert.equal(params.get('instruction_lang'), 'ja');
	assert.equal(params.get('starred'), 'true');
	assert.deepEqual(params.getAll('model'), ['b', 'a']);
	assert.notEqual(historyFiltersKey(filters), historyFiltersKey({ ...filters, instructionLang: 'en' }));
	assert.notEqual(historyFiltersKey(filters), historyFiltersKey(ALL));
	assert.equal(historyFiltered(filters), true);
	assert.deepEqual(activeHistoryFilters(filters), ['starred', 'forRevision', 'forShare', 'model', 'instructionLang']);
});

test('every place that asks for a filtered listing puts the filters on through the one function', () => {
	const sites = [
		{ name: 'historyManagerState.svelte.ts (openAt, fetch)', source: STATE, calls: /appendHistoryFilters\(params, (this\.filters|filters)\);/g, count: 2 },
		{ name: 'components/HistoryManager.svelte (groups, group members)', source: COMPONENT, calls: /appendHistoryFilters\(params, historyManagerFilters\);/g, count: 2 },
		{ name: 'features/history/browsing-state.svelte.ts (fetchOffset)', source: BROWSING, calls: /appendHistoryFilters\(params, this\.filters\);/g, count: 1 },
	];
	for (const { name, source, calls, count } of sites) {
		assert.equal(source.match(calls)?.length ?? 0, count, name);
	}
	// openAt and fetch by name, so two in one function cannot pass for one in each.
	const openAt = STATE.slice(STATE.indexOf('private async openAt('), STATE.indexOf('fetch = async ('));
	assert.match(openAt, /appendHistoryFilters\(params, this\.filters\);/);
	const fetch = STATE.slice(STATE.indexOf('fetch = async ('), STATE.indexOf('retry = () =>'));
	assert.match(fetch, /appendHistoryFilters\(params, filters\);/);
});

test('no source writes a filter onto a request by hand, the star and the revision mark included', () => {
	const byHand = [
		/params\.set\('starred'/,
		/params\.set\('for_revision'/,
		/params\.set\('for_share'/,
		/\.append\('model'/,
		/\.set\('model_unrecorded'/,
		/\bappendModelFilter\(/,
		/[?&](starred|for_revision|for_share|model|model_unrecorded)=/,
	];
	const allowed = new Set([path.join('lib', 'features', 'library', 'history-filters.ts'), path.join('lib', 'features', 'library', 'model-filter.ts')]);
	const sources = productSources();
	assert.ok(sources.length > 100, 'the walk found too few sources to mean anything');
	const hits: string[] = [];
	for (const { name, source } of sources) {
		if (allowed.has(name)) continue;
		for (const pattern of byHand) if (pattern.test(source)) hits.push(`${name}: ${pattern}`);
	}
	assert.deepEqual(hits, []);
});

test('every key that tells requests, pages or group queries apart uses the one key', () => {
	// The library state: a request in flight, the request still current, the
	// cached page, and the strip's seed.
	assert.match(STATE, /sent\.filtersKey === request\.filtersKey/);
	assert.match(STATE, /filtersKey === historyFiltersKey\(this\)/);
	assert.match(STATE, /return \[view, offset, search, historyFiltersKey\(filters\), total\]\.join\('\|'\);/);
	assert.equal(STATE.match(/this\.cacheKey\('active', 0, '', NO_HISTORY_FILTERS, activeTotal\)/g)?.length, 2, 'the seed key and the key it is checked against');
	assert.match(STATE, /preloadMatches\(view: HistoryManagerView, page: number, pageSize: number, search: string, filters: HistoryFilters, total: number\)/);
	// The component: the group query key, read by the effect, and the arrow query.
	assert.match(COMPONENT, /const filtersKey = historyFiltersKey\(historyManagerFilters\);\n\t\tconst queryKey = JSON\.stringify\(\[historyDisplayMode, historyManagerView, groupSearch, filtersKey\]\);/);
	assert.match(COMPONENT, /historyManagerView; groupSearch; filtersKey; lineageGroupPage;/);
	assert.match(COMPONENT, /function arrowQuery\(\): string \{\n\t\treturn JSON\.stringify\(\[historySearch, historyManagerView, historyFiltersKey\(historyManagerFilters\)\]\);/);
	// No second, hand-written key for one filter beside it.
	for (const [name, source] of [['state', STATE], ['component', COMPONENT], ['browsing', BROWSING]] as const) {
		assert.doesNotMatch(source, /\bmodelFilterKey\(/, name);
		assert.doesNotMatch(source, /starredOnly \? 1 : 0/, name);
	}
});

test('the strip and the library keep their own filters', () => {
	// Independent since 2026-08 (8f3f9c481); the author kept it so on 2026-12-08.
	// Pressing a filter in one box must not change the other.
	for (const [name, source] of [['browsing', BROWSING], ['state', STATE]] as const) {
		for (const field of ['starredOnly = $state(false);', 'forRevisionOnly = $state(false);', 'forShareOnly = $state(false);', 'modelFilter = $state<LibraryModelFilter | null>(null);']) {
			assert.ok(source.includes(field), `${name}: ${field}`);
		}
		assert.match(source, /get filters\(\): HistoryFilters \{\n\t\treturn historyFiltersOf\(this\);/, name);
	}
	// The component's filters are the props the page hands it, nothing else.
	assert.match(COMPONENT, /const historyManagerFilters = \$derived<HistoryFilters>\(\{\n\t\tstarredOnly: historyManagerStarredOnly,\n\t\tforRevisionOnly: historyManagerForRevisionOnly,\n\t\tforShareOnly: historyManagerForShareOnly,\n\t\tmodelFilter: historyManagerModelFilter,\n\t\tinstructionLang: historyManagerInstructionLang,\n\t\}\);/);
	assert.ok(PAGE.includes('historyManagerInstructionLang={historyManager.instructionLang}'));
	assert.ok(PAGE.includes('onSetInstructionLang={historyManager.setInstructionLang}'));
	// The page wires the strip to its own state and the library to its own.
	for (const [derived, field] of [['historyStarredOnly', 'starredOnly'], ['historyForRevisionOnly', 'forRevisionOnly'], ['historyForShareOnly', 'forShareOnly'], ['historyModelFilter', 'modelFilter']]) {
		assert.ok(PAGE.includes(`const ${derived} = $derived(history.${field});`), derived);
	}
	for (const name of ['StarredOnly', 'ForRevisionOnly', 'ForShareOnly', 'ModelFilter']) {
		assert.ok(PAGE.includes(`onSetModelFilter={setHistoryModelFilter}`));
		assert.match(PAGE, new RegExp(`function setHistory${name}\\(value: [^)]*\\) \\{\\n\\t\\thistory\\.set${name}\\(value\\);`), `strip setter ${name}`);
		const field = name[0].toLowerCase() + name.slice(1);
		assert.ok(PAGE.includes(`historyManager${name}={historyManager.${field}}`), `library prop ${name}`);
		assert.ok(PAGE.includes(`onSet${name}={historyManager.set${name}}`), `library setter ${name}`);
	}
});
