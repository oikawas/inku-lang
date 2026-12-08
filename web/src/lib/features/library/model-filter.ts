// The library's model filter (2026-12-08). A work is listed for a model when
// its instruction step or its drawing step used it. The Server counts the
// models every readable work used (GET /api/history/models); here the values
// that resolve to one display name become one choice, which sends all of them.
// "No record" is the last choice. Not kept between visits, like the marks.

/** A chosen filter: the display text it was chosen by, the values it sends, and whether it asks for works with no record. */
export type LibraryModelFilter = { label: string; models: string[]; unrecorded: boolean };

/** The answer of GET /api/history/models. */
export type HistoryModelCounts = { models: { model: string; count: number }[]; unrecorded_count: number };

/** One entry of the menu, with the number of works the Server counted for it. */
export type ModelFilterChoice = LibraryModelFilter & { count: number };

/**
 * The menu's choices: one per display name, most works first, equal counts by
 * display name, then "no record" when any work has none.
 *
 * A choice's count adds the counts of its values. A work that recorded one
 * value for one step and another value of the same display name for the other
 * is counted under both values, so it adds twice here.
 */
export function modelFilterChoices(
	counts: HistoryModelCounts,
	displayName: (model: string) => string,
	unrecordedLabel: string,
): ModelFilterChoice[] {
	const byLabel = new Map<string, ModelFilterChoice>();
	for (const { model, count } of counts.models) {
		const value = model.trim();
		if (!value) continue;
		const label = displayName(value) || value;
		const choice = byLabel.get(label) ?? { label, models: [], unrecorded: false, count: 0 };
		if (!choice.models.includes(value)) choice.models.push(value);
		choice.count += count;
		byLabel.set(label, choice);
	}
	const named = [...byLabel.values()].sort((a, b) => b.count - a.count || (a.label < b.label ? -1 : a.label > b.label ? 1 : 0));
	return counts.unrecorded_count > 0
		? [...named, { label: unrecordedLabel, models: [], unrecorded: true, count: counts.unrecorded_count }]
		: named;
}

/** The same filter gives the same key; no filter gives ''. Requests and caches compare by it. */
export function modelFilterKey(filter: LibraryModelFilter | null | undefined): string {
	if (!filter || (filter.models.length === 0 && !filter.unrecorded)) return '';
	return JSON.stringify([[...filter.models].sort(), filter.unrecorded]);
}

/** Put the filter on a listing request: `model` once per value, `model_unrecorded` for no record. */
export function appendModelFilter(params: URLSearchParams, filter: LibraryModelFilter | null | undefined): void {
	if (!filter) return;
	for (const model of filter.models) params.append('model', model);
	if (filter.unrecorded) params.set('model_unrecorded', 'true');
}
