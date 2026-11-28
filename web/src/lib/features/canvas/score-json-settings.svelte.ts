// How many lines the generation-information drawer's JSON tab shows at once.
// Kept in this browser (author ruling 11-28); key, default and parsing live in
// ./score-json.ts.
import {
	clampScoreJsonLineLimit,
	parseScoreJsonLineLimit,
	SCORE_JSON_LINE_LIMIT_DEFAULT,
	SCORE_JSON_LINE_LIMIT_KEY
} from '$lib/features/canvas/score-json';
import { registerPersistedSetting } from '$lib/features/persisted-settings';

class ScoreJsonSettings {
	lineLimit = $state(SCORE_JSON_LINE_LIMIT_DEFAULT);

	// The caller owns the try/catch (see color-catalog).
	load = () => {
		this.lineLimit = parseScoreJsonLineLimit(localStorage.getItem(SCORE_JSON_LINE_LIMIT_KEY));
	};

	setLineLimit = (value: number) => {
		this.lineLimit = clampScoreJsonLineLimit(value);
		try {
			localStorage.setItem(SCORE_JSON_LINE_LIMIT_KEY, String(this.lineLimit));
		} catch {
			/* private mode / quota: the limit still holds for this page */
		}
	};
}

export const scoreJsonSettings = new ScoreJsonSettings();

// Restored at start-up with every other persisted setting.
registerPersistedSetting({ id: 'score-json', load: scoreJsonSettings.load });
