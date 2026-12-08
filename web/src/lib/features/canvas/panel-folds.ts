// Whether the work's title and thesis lines and the history strip are closed
// (author ruling 2026-12-08). Each is kept in this browser, as the library's
// display mode is, so a close survives a reload and opening another work.
//
// The keys, default and parsing live here (plain .ts, so they are testable
// without the rune compiler); ./panel-folds-settings.svelte.ts holds the live
// state.

export const WORK_HEADER_COLLAPSED_KEY = 'inku-work-header-collapsed';
export const HISTORY_STRIP_COLLAPSED_KEY = 'inku-history-strip-collapsed';

const COLLAPSED = 'collapsed';
const OPEN = 'open';

/** Only a stored close closes: anything else, or nothing, leaves it open. */
export function parseCollapsed(raw: string | null): boolean {
	return raw === COLLAPSED;
}

export function storedCollapsed(collapsed: boolean): string {
	return collapsed ? COLLAPSED : OPEN;
}
