// Whether a new work from a description is given a title written from it
// before it is drawn (2026-11-28, the author's setting `auto_title`, off by
// default). It rides in the user's `model_settings` on the server, like the
// generation information settings: see features/user-settings.ts.
import { registerUserSettingsContributor } from '$lib/features/user-settings';

export const AUTO_TITLE_FIELD = 'auto_title';

export function autoTitleFromSettings(settings: Record<string, unknown> | null | undefined): boolean {
	return settings?.[AUTO_TITLE_FIELD] === true;
}

class AutoTitleSettings {
	enabled = $state(false);

	setEnabled = (enabled: boolean) => {
		this.enabled = enabled;
		persist({ [AUTO_TITLE_FIELD]: enabled });
	};
}

export const autoTitleSettings = new AutoTitleSettings();

// The page lends the write because it owns `apiFetch` and the current user.
let persist: (fields: Record<string, boolean>) => void = () => {};

export function bindAutoTitleSettingsPersist(write: (fields: Record<string, boolean>) => void): void {
	persist = write;
}

registerUserSettingsContributor({
	id: 'auto-title',
	collect: () => ({ [AUTO_TITLE_FIELD]: autoTitleSettings.enabled }),
	apply: (settings) => {
		autoTitleSettings.enabled = autoTitleFromSettings(settings);
	}
});
