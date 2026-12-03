// The library "by description" (step 1e, 2026-11-13): a description's works
// laid out in columns by the form their composition took, in the names
// table's order, then a last column for the works without a record. A child
// that shows its ancestor's composition (step 1d) stands in its ancestor's
// column, marked. A mirror only: no shares, ranks or charts.

import { formIds } from '../composition-record/composition-names.ts';
import { shownRecordOf } from '../composition-record/record.ts';

type Work = { id?: string | null; at?: number | null; stage2_model?: string | null; description_ddl?: unknown; composition_inherited?: unknown };

/** The form column a work stands in, its main law, and the kind it inherits its record through. */
export function workComposition(work: Work): { form: string | null; mainLaw: string | null; inheritedVia: string | null } {
	const { record, inherited } = shownRecordOf(work);
	const answer = record?.state === 'used' ? record.answer ?? null : null;
	const text = (value: unknown) => (typeof value === 'string' && value.trim() ? value.trim() : null);
	return { form: text(answer?.form), mainLaw: text(answer?.main_law), inheritedVia: inherited ? inherited.via[0] ?? null : null };
}

export type DescriptionColumn<T> = { form: string | null; items: T[] };

/** The columns of one description's works: known forms in table order, then other forms, then no record (form null). Oldest first in a column. */
export function descriptionColumns<T extends Work>(items: readonly T[]): DescriptionColumn<T>[] {
	const byForm = new Map<string | null, T[]>();
	for (const item of items) {
		const form = workComposition(item).form;
		byForm.set(form, [...(byForm.get(form) ?? []), item]);
	}
	const known = formIds();
	const order = [...known.filter((form) => byForm.has(form)),
		...[...byForm.keys()].filter((form): form is string => form !== null && !known.includes(form)).sort(),
		...(byForm.has(null) ? [null] : [])];
	return order.map((form) => ({ form, items: [...(byForm.get(form) ?? [])].sort((a, b) => (a.at ?? 0) - (b.at ?? 0)) }));
}

export type DescriptionOrder = 'composition' | 'model' | 'chronological';

/** A stored order, or the default (composition) for anything unknown. */
export function descriptionOrderOf(value: unknown): DescriptionOrder {
	return value === 'model' || value === 'chronological' ? value : 'composition';
}

export type DescriptionModelColumn<T> = { model: string | null; items: T[] };

/** The columns by drawing model (stage 2): most works first, equal counts by model text, no record last. Oldest first in a column. */
export function descriptionModelColumns<T extends Work>(items: readonly T[]): DescriptionModelColumn<T>[] {
	const byModel = new Map<string | null, T[]>();
	for (const item of items) {
		const model = typeof item.stage2_model === 'string' && item.stage2_model.trim() ? item.stage2_model : null;
		byModel.set(model, [...(byModel.get(model) ?? []), item]);
	}
	const named = [...byModel.keys()].filter((model): model is string => model !== null)
		.sort((a, b) => (byModel.get(b)?.length ?? 0) - (byModel.get(a)?.length ?? 0) || (a < b ? -1 : a > b ? 1 : 0));
	return [...named, ...(byModel.has(null) ? [null] : [])]
		.map((model) => ({ model, items: [...(byModel.get(model) ?? [])].sort((a, b) => (a.at ?? 0) - (b.at ?? 0)) }));
}

/** All of a description's works in one run: newest first, equal times by id. */
export function descriptionTimeline<T extends Work>(items: readonly T[]): T[] {
	return [...items].sort((a, b) => (b.at ?? 0) - (a.at ?? 0) || (a.id ?? '').localeCompare(b.id ?? ''));
}

/** A model's display text ("Provider / model") split for a two-line column head; no " / " means the model line only. */
export function modelHeadParts(display: string): { model: string; provider: string | null } {
	const at = display.indexOf(' / ');
	if (at < 0) return { model: display, provider: null };
	return { model: display.slice(at + 3).trim() || display, provider: display.slice(0, at).trim() || null };
}
