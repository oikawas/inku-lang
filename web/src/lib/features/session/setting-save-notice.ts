import type { LangPack } from '../../i18n/types.ts';

/** The settings an author changes outside a form that could say so itself. */
export type SavedSetting = 'theme' | 'tooltips' | 'download-folder' | 'caption' | 'auto-title' | 'demo' | 'model-compare';

const nameOf = (setting: SavedSetting, labels: LangPack): string => ({
	theme: labels.settingNameTheme, tooltips: labels.settingNameTooltips, 'download-folder': labels.settingsDownloadFolderLabel,
	caption: labels.settingNameCaption, 'auto-title': labels.autoTitleLabel,
	demo: labels.settingNameDemo, 'model-compare': labels.settingNameModelCompare,
})[setting];

/**
 * Tells the author that a setting was not saved, and what it is now. One that
 * went back is told at every press, which otherwise looks as if it did nothing.
 * One that stays as chosen is told once, until a save of it goes through.
 */
export class SettingSaveNotice {
	private readonly told = new Set<SavedSetting>();
	private readonly deps: { labels: () => LangPack; signedIn: () => boolean; show: (heading: string, message: string) => void };

	constructor(deps: SettingSaveNotice['deps']) {
		this.deps = deps;
	}

	private show(setting: SavedSetting, outcome: (name: string) => string, cause: unknown): void {
		const labels = this.deps.labels();
		this.deps.show(labels.settingSaveFailed, [outcome(nameOf(setting, labels)), cause instanceof Error ? cause.message : String(cause)].join('\n'));
	}

	wentBack(setting: SavedSetting, cause: unknown): void {
		// An ended session has its own words, on the sign-in screen.
		if (this.deps.signedIn()) this.show(setting, this.deps.labels().settingSaveWentBack, cause);
	}

	stays(setting: SavedSetting, cause: unknown): void {
		if (!this.deps.signedIn() || this.told.has(setting)) return;
		this.told.add(setting);
		this.show(setting, this.deps.labels().settingSaveStays, cause);
	}

	saved(setting: SavedSetting): void {
		this.told.delete(setting);
	}

	forget(): void {
		this.told.clear();
	}
}
