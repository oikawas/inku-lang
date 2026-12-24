// The form a single work was last exported in, kept in this browser only, so
// that the export menu can offer it again without going through the forms.
import type { ExportTemplate } from '../../exportTemplates.ts';
import type { SvgProfile } from './download.ts';

const KEY = 'inku.export.last.v1';
const SVG_PROFILES: readonly SvgProfile[] = ['display', 'editable', 'compat', 'live'];
const PLAIN = ['card', 'animation', 'ddl', 'wav', 'workpack'] as const;

export type LastExport =
	| { form: 'png'; template: string }
	| { form: 'svg'; profile: SvgProfile }
	| { form: typeof PLAIN[number] };

type Store = Pick<Storage, 'getItem' | 'setItem'>;

function browserStorage(): Store | null {
	try { return globalThis.localStorage ?? null; } catch { return null; }
}

export function readLastExport(storage: Store | null = browserStorage()): LastExport | null {
	try {
		const value = JSON.parse(storage?.getItem(KEY) ?? 'null') as { form?: unknown; template?: unknown; profile?: unknown } | null;
		if (!value || typeof value !== 'object') return null;
		if (value.form === 'png') return typeof value.template === 'string' ? { form: 'png', template: value.template } : null;
		if (value.form === 'svg') {
			const profile = SVG_PROFILES.find((known) => known === value.profile);
			return profile ? { form: 'svg', profile } : null;
		}
		const form = PLAIN.find((known) => known === value.form);
		return form ? { form } : null;
	} catch { return null; }
}

/** A browser that keeps nothing simply offers nothing next time. */
export function rememberLastExport(last: LastExport, storage: Store | null = browserStorage()): void {
	try { storage?.setItem(KEY, JSON.stringify(last)); } catch { /* Storage full or refused. */ }
}

/** The remembered form, where this menu can still make it: a PNG size may have
 *  been removed from the settings, and not every place offers every form. */
export function offeredLastExport(last: LastExport | null, menu: { templates: readonly Pick<ExportTemplate, 'id'>[]; card: boolean; ddl: boolean; workpack: boolean }): LastExport | null {
	if (!last) return null;
	if (last.form === 'png') return menu.templates.some((template) => template.id === last.template) ? last : null;
	if (last.form === 'card' || last.form === 'ddl' || last.form === 'workpack') return menu[last.form] ? last : null;
	return last;
}
