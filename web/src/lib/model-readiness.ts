import type { ProviderGroup } from './models';
import { isModelUnselectable } from './modelMeta';

export function missingApiKey(group: ProviderGroup): boolean {
	return group.id !== 'chatgpt' && group.requires_api_key === true && group.api_key_set === false;
}
export type ModelReadiness = { kind: 'no_models_admin' | 'no_models_user' | 'unavailable' | 'missing_key_admin' | 'missing_key_user' | 'chatgpt_unavailable' | 'chatgpt_unpublished'; action: 'settings' | 'choose' | null; provider?: string } | null;
export function modelReadiness(status: 'loading' | 'ready' | 'error', groups: ProviderGroup[], selected: string, admin: boolean, chatgptAvailable: boolean): ModelReadiness {
	if (status !== 'ready') return null;
	const models = groups.flatMap(group => group.models.map(model => ({group, model})));
	const chosen = models.find(({model}) => model.qualified_id === selected);
	if (selected.startsWith('chatgpt:')) {
		if (!chatgptAvailable) return {kind: 'chatgpt_unavailable', action: null};
		if (!chosen) return {kind: 'chatgpt_unpublished', action: 'choose'};
	}
	if (!models.length) return {kind: admin ? 'no_models_admin' : 'no_models_user', action: admin ? 'settings' : null};
	if (!chosen) return {kind: 'unavailable', action: 'choose'};
	if (chosen.model.routing_reason === 'api_key_missing' || missingApiKey(chosen.group)) return {kind: admin ? 'missing_key_admin' : 'missing_key_user', action: admin ? 'settings' : models.some(({group, model}) => group.id !== chosen.group.id && model.routing_available !== false && !missingApiKey(group) && !isModelUnselectable(model) && (group.id !== 'chatgpt' || chatgptAvailable)) ? 'choose' : null, provider: chosen.group.id};
	if (chosen.model.routing_available === false) return {kind: 'unavailable', action: 'choose'};
	return null;
}
