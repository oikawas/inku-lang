import type { InkuIconName } from './inkuIconShapes';

// The saijiki's category headings carry an icon beside their name (the author, 2026-12-10).
// One table for both lists (SaijikiInline, SaijikiDrawer), copied from the icon design data
// 2026-12-10-saijiki-v2 (category_mapping): the core's 17 categories and the server's aida.
// tezawari and ji reuse the refine menu's menu-tool and menu-ground.
export const SAIJIKI_CATEGORY_ICON: Record<string, InkuIconName> = {
	katachi: 'saijiki-katachi',
	katamuki: 'saijiki-katamuki',
	tezawari: 'menu-tool',
	tsuranari: 'saijiki-tsuranari',
	omote: 'saijiki-omote',
	sabaki: 'saijiki-sabaki',
	kime: 'saijiki-kime',
	ji: 'menu-ground',
	iro: 'saijiki-iro',
	yuragi: 'saijiki-yuragi',
	basho: 'saijiki-basho',
	ugoki: 'saijiki-ugoki',
	jun: 'saijiki-jun',
	wariai: 'saijiki-wariai',
	futosa: 'saijiki-futosa',
	ookisa: 'saijiki-ookisa',
	kotei: 'saijiki-kotei',
	aida: 'saijiki-aida'
};

// A category the table does not name (one the server adds later) keeps its heading without an icon.
export function saijikiCategoryIcon(key: string): InkuIconName | undefined {
	return Object.hasOwn(SAIJIKI_CATEGORY_ICON, key) ? SAIJIKI_CATEGORY_ICON[key] : undefined;
}
