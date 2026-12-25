import assert from 'node:assert/strict';
import { test } from 'node:test';
import { loadSettingsDefaults, settingsDefaults, type SettingsDefaults } from './settings-defaults';

test('the export and demo defaults come from the Server', async () => {
	const value: SettingsDefaults = {
		export_templates: [{ id: 'server', name: 'Server', description: '', y_px: 1200 }],
		demo_settings: { save_db: true, save_files: false, prompt_provider: 'p', prompt_model: 'm',
			seed_phrase: 'server seed', interval_seconds: 12, timeout_seconds: 60 },
		history_strip_fields: ['generation'],
		example_descriptions: { ja: ['月'], en: ['moon'] },
		limits: { export_templates: { count: 20, id: 80, name: 80, description: 240, y_px: { min: 64, max: 12000 } },
			batch_prompt_history: { count: 50, text: 20000 },
			demo_settings: { seed_phrase: 1000, interval_seconds: { min: 1, max: 3600 }, timeout_seconds: { min: 60, max: 86400 } },
			history_strip_fields: { count: 3, allowed: ['generation'] },
			example_descriptions: { count: 10, text: 1000 } }
	};
	const loaded = await loadSettingsDefaults(async (path) => {
		assert.equal(path, '/api/auth/me/settings-defaults');
		return Response.json(value);
	});
	assert.deepEqual(loaded, value);
	assert.deepEqual(settingsDefaults(), value);
});
