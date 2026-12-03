type Preview = { example_ja: string; example_en: string; svg: string };
let previews: Record<string, Preview> | undefined;
let loading: Promise<void> | undefined;

/** Load the generated drawings only when a preview is requested. */
export function loadSaijikiPreviews(): Promise<void> {
	return loading ??= import('./saijiki-previews.generated').then((module) => { previews = module.SAIJIKI_PREVIEWS; })
		.catch((error) => { loading = undefined; throw error; });
}

export function saijikiPreviewEntry(word: string): Preview | undefined {
	return previews?.[word];
}
