// The generation-information drawer's JSON tab: the coloring of each line and
// how many lines it shows at once.
//
// The page used to color every line of the score and hand the drawer one long
// string, which the drawer split again; a 4,929-line work built about 17,000
// elements and held the page for 137 ms each time the tab opened (11-28 review
// E4). The drawer now colors only the lines it shows, up to a limit this
// browser keeps (author ruling 11-28: a setting, 2,000 lines by default).

export const SCORE_JSON_LINE_LIMIT_KEY = 'inku-score-json-line-limit';
export const SCORE_JSON_LINE_LIMIT_DEFAULT = 2000;
export const SCORE_JSON_LINE_LIMIT_MIN = 100;
export const SCORE_JSON_LINE_LIMIT_MAX = 100000;
export const SCORE_JSON_LINE_LIMIT_STEP = 100;

export function clampScoreJsonLineLimit(value: number): number {
	if (!Number.isFinite(value)) return SCORE_JSON_LINE_LIMIT_DEFAULT;
	return Math.min(SCORE_JSON_LINE_LIMIT_MAX, Math.max(SCORE_JSON_LINE_LIMIT_MIN, Math.round(value)));
}

/** The stored limit, or the default when nothing usable is stored. */
export function parseScoreJsonLineLimit(raw: string | null): number {
	if (raw === null || raw.trim() === '') return SCORE_JSON_LINE_LIMIT_DEFAULT;
	const value = Number(raw);
	return Number.isFinite(value) ? clampScoreJsonLineLimit(value) : SCORE_JSON_LINE_LIMIT_DEFAULT;
}

/** How many of `total` lines the tab shows. */
export function shownScoreJsonLineCount(total: number, limit: number, showAll: boolean): number {
	return showAll ? total : Math.min(total, limit);
}

function escapeHtml(value: string): string {
	return value.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
}

/** One line of pretty-printed JSON as HTML, its keys and values in spans. */
export function highlightJsonLine(line: string): string {
	return escapeHtml(line).replace(
		/("(?:\\u[\da-fA-F]{4}|\\[^u]|[^\\"])*"(\s*:)?|\btrue\b|\bfalse\b|\bnull\b|-?\d+(?:\.\d*)?(?:[eE][+-]?\d+)?)/g,
		(match, _token, keySuffix) => {
			if (keySuffix) return `<span class="json-key">${match}</span>`;
			if (match.startsWith('"')) return `<span class="json-string">${match}</span>`;
			if (match === 'true' || match === 'false') return `<span class="json-bool">${match}</span>`;
			if (match === 'null') return `<span class="json-null">${match}</span>`;
			return `<span class="json-number">${match}</span>`;
		}
	);
}
