// The live open / closed state of the work's title and thesis lines and of
// the history strip. Keys, default and parsing live in ./panel-folds.ts.
import {
	HISTORY_STRIP_COLLAPSED_KEY,
	parseCollapsed,
	storedCollapsed,
	WORK_HEADER_COLLAPSED_KEY
} from '$lib/features/canvas/panel-folds';
import { registerPersistedSetting } from '$lib/features/persisted-settings';

function write(key: string, collapsed: boolean): void {
	try {
		localStorage.setItem(key, storedCollapsed(collapsed));
	} catch {
		/* private mode / quota: the state still holds for this page */
	}
}

class PanelFoldSettings {
	workHeaderCollapsed = $state(false);
	historyCollapsed = $state(false);

	// The caller owns the try/catch (see color-catalog): an unreadable store
	// leaves both open.
	load = () => {
		this.workHeaderCollapsed = parseCollapsed(localStorage.getItem(WORK_HEADER_COLLAPSED_KEY));
		this.historyCollapsed = parseCollapsed(localStorage.getItem(HISTORY_STRIP_COLLAPSED_KEY));
	};

	toggleWorkHeader = () => {
		this.workHeaderCollapsed = !this.workHeaderCollapsed;
		write(WORK_HEADER_COLLAPSED_KEY, this.workHeaderCollapsed);
	};

	toggleHistory = () => {
		this.historyCollapsed = !this.historyCollapsed;
		write(HISTORY_STRIP_COLLAPSED_KEY, this.historyCollapsed);
	};
}

export const panelFoldSettings = new PanelFoldSettings();

// Restored at start-up with every other persisted setting.
registerPersistedSetting({ id: 'panel-folds', load: panelFoldSettings.load });
