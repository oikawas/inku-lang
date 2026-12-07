export type Provider = string;

export type ModelOption = {
	id: string;
	qualified_id?: string;
	routing_available?: boolean;
	routing_reason?: string | null;
	label: string;
	selection?: {
		unselectable: boolean;
		levels: Record<'none' | 'llm' | 'vision', Record<'none' | 'stage1' | 'stage2' | 'both', number>>;
		// The tier (0 to 3) each level prints as, worked out by the core.
		tiers: Record<'none' | 'llm' | 'vision', Record<'none' | 'stage1' | 'stage2' | 'both', number>>;
		sort_keys: Record<'none' | 'llm' | 'vision', Record<'none' | 'stage1' | 'stage2' | 'both', string>>;
		// Drawing quality (the author and Fable's marks, 2026-12-05): shown beside fast & cheap, never orders the list.
		drawing?: { level: number; tier: number };
	};
	notes?: string;
	purposes?: ('llm' | 'vision')[];
	// Left out of the benchmark as a kind inku does not draw with (2026-10-13).
	// Not published; model administration folds it away.
	not_supported?: boolean;
	// An older generation the provider has superseded (2026-10-13). It can still be
	// published; model administration folds it away as an older model.
	legacy?: boolean;
	// Every label of the model and the fold it is filed in, worked out by the Server from
	// the model catalog's label table (ModelLabel, 2026-10-13). The marks above stay for
	// an older reader.
	labels?: string[];
	fold?: string | null;
	enabled?: boolean;
	// v1.98: Recommendations are per purpose; recommendation_level reads the legacy format.
	recommendation_llm?: number;
	recommendation_vision?: number;
	drawing_quality_llm?: number;
	recommendation_level?: number;
	// Stage-specific recommendations narrow recommendation_llm rather than replace it.
	// End-to-end measurements (all NVIDIA and Ollama Cloud models) have one value
	// read by both stages; local Ollama models are measured separately per stage.
	recommendation_stage1?: number;
	recommendation_stage2?: number;
	speed_class?: string;
	speed_label?: string;
	// Measured reference numbers (2026-10-13): approximate USD for one drawing and
	// for one Vision image, and the mean seconds each took. Absent means not measured;
	// an absent cost is shown N/A.
	cost_usd_llm?: number;
	cost_usd_vision?: number;
	speed_llm_seconds?: number;
	speed_vision_seconds?: number;
	// Set by the core on a model of a free or local provider, or a catalog row
	// marked free: the core fills its absent cost with 0, which is shown as the
	// word Free, not as 0 or N/A (2026-12-08).
	cost_free?: boolean;
	comment_ja?: string;
	comment_en?: string;
	// v1.98: A provider-retired model remains listed but cannot start a new drawing.
	eol?: boolean;
	eol_date?: string;
};

// One row of the model catalog's label table (`model_labels` in every model list), in
// fold order.
export type ModelLabel = {
	id: string;
	ja: string;
	en: string;
	publishable: boolean;
};

export type ProviderGroup = {
	id: Provider;
	label: string;
	kind?: string;
	builtin?: boolean;
	requires_api_key?: boolean;
	api_key_set?: boolean;
	memo?: string;
	// A sign-in service's group ("Sign in with ChatGPT") carries its core labels in both
	// languages and its abbreviation; the Server puts it first.
	labels?: { ja: string; en: string };
	abbreviation?: string;
	usage_url?: string;
	models: ModelOption[];
};

/** A group's name in the screen's language: a sign-in service's core label, else its label. */
export function providerGroupLabel(group: Pick<ProviderGroup, 'label' | 'labels'>, lang: string): string {
	return group.labels?.[lang === 'ja' ? 'ja' : 'en'] ?? group.label;
}

/** A sign-in service's group comes before every other group (the author, 2026-11-14). */
export function isSignInGroup(group: Pick<ProviderGroup, 'abbreviation'>): boolean {
	return typeof group.abbreviation === 'string' && group.abbreviation !== '';
}

/**
 * What an administrator's cost box shows (the author, 2026-12-08). On a row the
 * core marks cost_free, the 0 the core gave (or one written) is no value: the box
 * stays empty and its placeholder says Free. Saving the empty box sends nothing,
 * and a 0 on such a row is dropped by the core's normalize_models, so it never
 * turns into a measured cost. A cost the catalog does not give is N/A, even on a
 * cost_free row: the core puts the 0 only into the cost of a use the model has
 * (llm for cost_usd_llm, vision for cost_usd_vision), so a free model that cannot
 * read images has no Vision value and reads N/A, not Free.
 */
export function costFieldDisplay(
	model: Pick<ModelOption, 'cost_free' | 'cost_usd_llm' | 'cost_usd_vision'>,
	key: 'cost_usd_llm' | 'cost_usd_vision',
	freeWord: string,
): { value: number | ''; placeholder: string } {
	const value = model[key];
	if (model.cost_free && value === 0) return { value: '', placeholder: freeWord };
	return { value: value ?? '', placeholder: 'N/A' };
}

// The API supplies model-reference decisions from core.
import { modelReference } from './modelReferences';

export function qualifiedModelRef(provider: Provider, ref: string): string {
    if (!provider || !ref) return ref || '';
    return modelReference({action:'qualify_ref', provider, ref})?.ref ?? '';
}
export function splitModelReference(ref: string, _groups?: ProviderGroup[]): {provider: Provider | null; model: string} {
    const answer = modelReference({action:'split_ref', ref});
    return {provider: answer?.provider ?? null, model: answer?.model ?? ref};
}
export function modelDisplayName(ref: string | null | undefined, _groups?: ProviderGroup[], defaultProvider?: Provider): string {
	ref = ref?.trim();
	if (!ref) return '';
    const answer = modelReference({action:'resolve_display', ref, default_provider: defaultProvider});
    if (!answer) return ref;
    return answer.display_name ?? ref;
}
export function modelShortName(ref: string | null | undefined, _groups?: ProviderGroup[], defaultProvider?: Provider): string {
	ref = ref?.trim();
	if (!ref) return '';
    const answer = modelReference({action:'resolve_display', ref, default_provider: defaultProvider});
    return answer?.model_label ?? ref;
}

/** The shared core names a model for the history strip. */
export function modelStripName(ref: string | null | undefined): string {
	ref = ref?.trim();
	if (!ref) return '';
	return modelReference({action:'resolve_display', ref})?.strip_label ?? ref;
}
export type PickerSelection = {
    groups: ProviderGroup[];
    selected: {group: ProviderGroup; model: ModelOption} | null;
    notInList: boolean;
};
export function pickerSelection(providerGroups: ProviderGroup[], selectedModel: string): PickerSelection {
    const groups = providerGroups.filter((group) => group.models.length > 0);
    for (const group of groups) {
        const model = group.models.find((item) => item.id === selectedModel || item.qualified_id === selectedModel);
        if (model) return {groups, selected:{group, model}, notInList:false};
    }
    return {groups, selected:null, notInList:selectedModel.trim() !== ''};
}
