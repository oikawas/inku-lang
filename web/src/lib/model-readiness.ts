import type { ProviderGroup } from './models';
import { isModelUnselectable } from './modelMeta';

export function missingApiKey(group: ProviderGroup): boolean {
	return group.id !== 'chatgpt' && group.requires_api_key === true && group.api_key_set === false;
}

// The core's `model_readiness` classification (core/crates/inku-pipeline/data/
// model-routing-cases.json, `readiness_cases`): which state the selected model is in. The
// Web cannot call the core, so this reads the routing answer the Server carries on every
// model (`routing_available`, `routing_reason`, the sign-in group's too) and the shared
// cases check it against the core.
export type ReadinessState = 'ready' | 'no_models' | 'not_offered' | 'api_key_missing' | 'unavailable' | 'chatgpt_unavailable' | 'chatgpt_unpublished';
export type ReadinessGroup = { id: string; requires_api_key?: boolean; api_key_set?: boolean; models: { ref?: string; available?: boolean | null; reason?: string | null; unselectable?: boolean }[] };
export function classifyReadiness(groups: ReadinessGroup[], selected: string, planAvailable: boolean): { state: ReadinessState; provider?: string; alternative: boolean } {
	const keyMissing = (group: ReadinessGroup) => group.id !== 'chatgpt' && group.requires_api_key === true && group.api_key_set === false;
	const models = groups.flatMap((group) => group.models.map((model) => ({ group, model })));
	const chosen = models.find(({ model }) => model.ref === selected);
	if (selected.startsWith('chatgpt:')) {
		if (!planAvailable) return { state: 'chatgpt_unavailable', alternative: false };
		if (!chosen) return { state: 'chatgpt_unpublished', alternative: false };
	}
	if (!models.length) return { state: 'no_models', alternative: false };
	if (!chosen) return { state: 'not_offered', alternative: false };
	if (chosen.model.reason === 'api_key_missing' || keyMissing(chosen.group)) {
		const alternative = models.some(({ group, model }) => group.id !== chosen.group.id && model.available !== false && !keyMissing(group) && model.unselectable !== true && (group.id !== 'chatgpt' || planAvailable));
		return { state: 'api_key_missing', provider: chosen.group.id, alternative };
	}
	if (chosen.model.available === false) return { state: 'unavailable', alternative: false };
	return { state: 'ready', alternative: false };
}

export type ModelReadiness = { kind: 'no_models_admin' | 'no_models_user' | 'unavailable' | 'missing_key_admin' | 'missing_key_user' | 'chatgpt_unavailable' | 'chatgpt_unpublished'; action: 'settings' | 'choose' | null; provider?: string } | null;
// What to say and offer stays here: an administrator is sent to settings, anyone else to choose again.
export function modelReadiness(status: 'loading' | 'ready' | 'error', groups: ProviderGroup[], selected: string, admin: boolean, chatgptAvailable: boolean): ModelReadiness {
	if (status !== 'ready') return null;
	const answer = classifyReadiness(groups.map((group) => ({ id: group.id, requires_api_key: group.requires_api_key, api_key_set: group.api_key_set, models: group.models.map((model) => ({ ref: model.qualified_id, available: model.routing_available, reason: model.routing_reason, unselectable: isModelUnselectable(model) })) })), selected, chatgptAvailable);
	switch (answer.state) {
		case 'chatgpt_unavailable': return { kind: 'chatgpt_unavailable', action: null };
		case 'chatgpt_unpublished': return { kind: 'chatgpt_unpublished', action: 'choose' };
		case 'no_models': return { kind: admin ? 'no_models_admin' : 'no_models_user', action: admin ? 'settings' : null };
		case 'not_offered':
		case 'unavailable': return { kind: 'unavailable', action: 'choose' };
		case 'api_key_missing': return { kind: admin ? 'missing_key_admin' : 'missing_key_user', action: admin ? 'settings' : answer.alternative ? 'choose' : null, provider: answer.provider };
		default: return null;
	}
}
