import { type ProviderGroup } from '$lib/models';

export function demoInstructionModelGroups(groups: ProviderGroup[]): ProviderGroup[] {
	return groups.filter((group) => group.models.length > 0);
}

export type DemoSettings = {
	save_db: boolean;
	save_files: boolean;
	prompt_provider: string;
	prompt_model: string;
	seed_phrase: string;
	interval_seconds: number;
	timeout_seconds: number;
};
