// The filters of a history listing, in one place (2026-12-08). The strip
// and the library each hold their own set -- the strip looks around the work in
// hand, the library at the whole -- but both put a set on a request, and key it,
// the same way. Five places build a filtered listing request (the strip's
// fetchOffset, the library's fetch and openAt, the library component's two
// group requests); every one of them goes through appendHistoryFilters, and
// every key that tells two requests or two cached pages apart goes through
// historyFiltersKey. the-filters-are-put-on-the-request-in-one-place.test.ts
// holds them to it.
import { appendModelFilter, modelFilterKey, type LibraryModelFilter } from './model-filter.ts';

/** One box's filters. The field names are the state's own, so a box passes itself. */
export type HistoryFilters = {
	starredOnly: boolean;
	forRevisionOnly: boolean;
	forShareOnly: boolean;
	/** null lists every model. */
	modelFilter: LibraryModelFilter | null;
	instructionLang?: 'ja' | 'en' | null;
};

/** The name of one filter, in the order they go on a request. */
export type HistoryFilterName = 'starred' | 'forRevision' | 'forShare' | 'model' | 'instructionLang';

export const NO_HISTORY_FILTERS: HistoryFilters = Object.freeze({
	starredOnly: false,
	forRevisionOnly: false,
	forShareOnly: false,
	modelFilter: null,
});

/** Just the filter fields, so a box's other state is not carried along. */
export function historyFiltersOf(source: HistoryFilters): HistoryFilters {
	return {
		starredOnly: source.starredOnly,
		forRevisionOnly: source.forRevisionOnly,
		forShareOnly: source.forShareOnly,
		modelFilter: source.modelFilter,
		...(source.instructionLang ? { instructionLang: source.instructionLang } : {}),
	};
}

/**
 * Put the filters on a listing request. The marks are independent, so asking
 * for several means all of them; the model narrows with them.
 *
 * Marks precede model / model_unrecorded and the optional description language.
 */
export function appendHistoryFilters(params: URLSearchParams, filters: HistoryFilters): void {
	if (filters.starredOnly) params.set('starred', 'true');
	if (filters.forRevisionOnly) params.set('for_revision', 'true');
	if (filters.forShareOnly) params.set('for_share', 'true');
	appendModelFilter(params, filters.modelFilter);
	if (filters.instructionLang) params.set('instruction_lang', filters.instructionLang);
}

/**
 * The same filters give the same key. Requests in flight, cached pages and
 * the library's group queries compare by it. No filter gives '0|0|0|'.
 */
export function historyFiltersKey(filters: HistoryFilters): string {
	const key = [
		filters.starredOnly ? 1 : 0,
		filters.forRevisionOnly ? 1 : 0,
		filters.forShareOnly ? 1 : 0,
		modelFilterKey(filters.modelFilter),
	].join('|');
	return filters.instructionLang ? `${key}|${filters.instructionLang}` : key;
}

/** The filters that are on, in request order. */
export function activeHistoryFilters(filters: HistoryFilters): HistoryFilterName[] {
	const names: HistoryFilterName[] = [];
	if (filters.starredOnly) names.push('starred');
	if (filters.forRevisionOnly) names.push('forRevision');
	if (filters.forShareOnly) names.push('forShare');
	// Any chosen model filter counts, as the boxes have always counted it.
	if (filters.modelFilter) names.push('model');
	if (filters.instructionLang) names.push('instructionLang');
	return names;
}

/** Whether any filter is on. */
export function historyFiltered(filters: HistoryFilters): boolean {
	return activeHistoryFilters(filters).length > 0;
}
