import type { DemoSettings } from './demo';
import type { ExportTemplate } from './exportTemplates';
import { writable } from 'svelte/store';

export type SettingsDefaults = {
	export_templates: ExportTemplate[];
	demo_settings: DemoSettings;
	history_strip_fields: string[];
	example_descriptions: { ja: string[]; en: string[] };
	limits: {
		export_templates: { count: number; id: number; name: number; description: number; y_px: { min: number; max: number } };
		batch_prompt_history: { count: number; text: number };
		web_batch?: { box_text: number; file_text: number; file_line: number; file_works: number; file_bytes: number; confirm_works: number };
		demo_settings: { seed_phrase: number; interval_seconds: { min: number; max: number }; timeout_seconds: { min: number; max: number } };
		history_strip_fields: { count: number; allowed: string[] };
		example_descriptions: { count: number; text: number };
	};
};

let current: SettingsDefaults | null = null;
const currentBatchLimits = writable<SettingsDefaults['limits']['web_batch']>(undefined);
export const batchLimits = { subscribe: currentBatchLimits.subscribe };

export function installSettingsDefaults(value: SettingsDefaults): void {
	current = value;
	currentBatchLimits.set(value.limits.web_batch);
}

export function settingsDefaults(): SettingsDefaults {
	if (!current) throw new Error('settings_defaults_unavailable');
	return current;
}

export function loadedSettingsDefaults(): SettingsDefaults | null {
	return current;
}

export async function loadSettingsDefaults(apiFetch: (path: string, init?: RequestInit) => Promise<Response>): Promise<SettingsDefaults> {
	const response = await apiFetch('/api/auth/me/settings-defaults', { cache: 'no-store' });
	if (!response.ok) throw new Error(`HTTP ${response.status}`);
	const defaults = await response.json() as SettingsDefaults;
	installSettingsDefaults(defaults);
	return defaults;
}
