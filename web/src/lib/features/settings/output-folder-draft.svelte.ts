/**
 * The output folder being typed. Typing saves nothing: the folder is sent when
 * Save is pressed, once, and only when it differs from the saved one. The
 * settings beside it (the checkbox, the PNG size) save at once and send the
 * saved folder, so a half-typed one never travels with them.
 */
export function createOutputFolderDraft<TStatus extends { output_dir: string }>(deps: {
	/** The status as the Server last answered it; replaced only when a save is accepted. */
	status: () => TStatus | null;
	save: (folder: string) => void | Promise<void>;
}) {
	let typed = $state<string | null>(null);
	let saving = $state(false);
	const saved = () => deps.status()?.output_dir ?? '';
	const value = () => typed ?? saved();
	const canSave = () => deps.status() !== null && !saving && value() !== saved();

	return {
		get saved() { return saved(); },
		get value() { return value(); },
		get canSave() { return canSave(); },
		type(folder: string): void { typed = folder; },
		async save(): Promise<void> {
			if (!canSave()) return;
			const before = deps.status();
			const sent = value();
			saving = true;
			try {
				await deps.save(sent);
				// A refused folder stays in the field to be corrected.
				if (deps.status() !== before && typed === sent) typed = null;
			} finally {
				saving = false;
			}
		}
	};
}
