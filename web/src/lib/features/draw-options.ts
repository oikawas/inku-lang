/** The choices returned for a saved work. Null means it was not recorded. */
export type PositionNotation = 'words' | 'numbers';
export type RecordedDrawOptions = {
	placement?: PositionNotation | null;
	route: 'read_and_draw' | 'stages' | null;
	sketch: 'on' | 'off' | null;
	composition: 'on' | 'off' | null;
	kotei: 'on' | 'off' | null;
	wild: 'on' | 'off' | null;
	/** `fallback`: the work asked for an automatic choice and its run fell
	 *  back to the default catalog (I-730, 2026-12-07). Absent otherwise. */
	catalog: { id: string | null; mode: string | null; fallback?: boolean } | null;
	canvas_aspect: string | null;
	models: { stage1?: string | null; stage2?: string | null; vision?: string | null } | null;
};

export const DRAW_OPTIONS = ['route', 'sketch', 'composition', 'kotei', 'placement', 'wild', 'catalog', 'canvas_aspect', 'models'] as const;
export type DrawTab = 'describe' | 'image' | 'batch_text' | 'batch_image';
export type DrawOptions = {
	placement: PositionNotation;
	route: 'read_and_draw' | 'stages';
	sketch: 'on' | 'off';
	composition: 'on' | 'off';
	/** The process words (P9, 2026-12-06): set only in Settings, sent only
	 *  for a new work without a parent; a child takes its parent's record. */
	kotei: 'on' | 'off';
	wild: 'on' | 'off';
	catalog: { id: string; mode: 'fixed' | 'auto' };
	canvas_aspect: string;
	models: { stage1?: string; stage2?: string; vision?: string };
};
export type DrawDefaults = Record<DrawTab, DrawOptions>;

/** The options a picture never sends: it has no route, sketch, composition or process words. */
export const TEXT_ONLY_OPTIONS = ['route', 'sketch', 'composition', 'kotei', 'placement'] as const;

/** A child's process words when the Web sends them itself: the parent's record,
 *  "1" (on) as on and anything else, unrecorded included, as off (P9,
 *  2026-12-06), as a child's stroke limit reads the parent's `wild`. */
export function recordedKotei(options: RecordedDrawOptions | null | undefined): 'on' | 'off' {
	return options?.kotei === 'on' ? 'on' : 'off';
}

export function isImageTab(tab: DrawTab): boolean {
	return tab === 'image' || tab === 'batch_image';
}

export function copyDrawOptions(options: DrawOptions): DrawOptions {
	return { ...options, placement: options.placement ?? 'words', catalog: { ...options.catalog }, models: { ...options.models } };
}

export function copyDrawDefaults(defaults: DrawDefaults): DrawDefaults {
	return { describe: copyDrawOptions(defaults.describe), image: copyDrawOptions(defaults.image),
		batch_text: copyDrawOptions(defaults.batch_text), batch_image: copyDrawOptions(defaults.batch_image) };
}

/** The browser-only stroke-limit default of older builds. It is not carried
 *  into the drawing defaults; the page only removes it (author, 2026-11-05). */
export const LEGACY_WILD_DEFAULT_KEY = 'inku-wild-default';

/** How a row names a value the work recorded; ids are shown only when nothing else names them. */
export type DrawOptionNames = {
	catalog?: (id: string) => string;
	canvas?: (id: string) => string;
	model?: (ref: string) => string;
};

/** The displayed work follows input panel order, with its recorded position
 *  notation beside composition. Only Settings can change this preference. */
export const INPUT_PANEL_ORDER = ['canvas_aspect', 'models', 'catalog', 'route', 'sketch', 'composition', 'placement', 'wild'] as const satisfies readonly (typeof DRAW_OPTIONS[number])[];

/** How the strip and the record name a recorded catalog's mode: an automatic
 *  choice that fell back to the default says so, for a description and an
 *  image alike (I-730, 2026-12-07). */
export function catalogModeText(catalog: NonNullable<RecordedDrawOptions['catalog']>, labels: import('../i18n/types.ts').LangPack): string {
	if (catalog.mode === 'auto') return catalog.fallback ? labels.colorCatalogAutoFailed : labels.colorCatalogAuto;
	return catalog.mode === 'fixed' ? labels.drawDefaultsFixed : labels.drawOptionsUnavailable;
}

/** The record's note after the catalog when its automatic choice fell back:
 *  the description's or the image's (author, 2026-12-07). Null otherwise.
 *  The work information writes it as "name — note" (`catalogFallbackRecord`);
 *  "(auto failed, default)" is the strip's alone. */
export function catalogFallbackNote(options: RecordedDrawOptions | null | undefined, image: boolean,
	labels: import('../i18n/types.ts').LangPack): string | null {
	const catalog = options?.catalog;
	if (!catalog || catalog.mode !== 'auto' || catalog.fallback !== true) return null;
	return image ? labels.colorCatalogAutoFailedImage : labels.colorCatalogAutoFailedDescription;
}

/** The work information's color catalog row for a work whose automatic choice
 *  fell back, in the author's sample form "inku Default — automatic selection
 *  from the description failed, so the default was used" (2026-12-07, I-730).
 *  Null when the work is not marked; the row is then the strip's text. */
export function catalogFallbackRecord(options: RecordedDrawOptions | null | undefined, image: boolean,
	labels: import('../i18n/types.ts').LangPack, catalogName: (id: string) => string): string | null {
	const note = catalogFallbackNote(options, image, labels);
	const id = options?.catalog?.id;
	return note ? `${id ? catalogName(id) : labels.drawOptionsUnavailable} — ${note}` : null;
}

/** The strip's own, shorter word for how the catalog was chosen; a failed
 *  choice keeps the whole sentence, and the hover text has it in full. */
export function stripCatalogMode(catalog: NonNullable<RecordedDrawOptions['catalog']>, labels: import('../i18n/types.ts').LangPack): string {
	return catalog.mode === 'auto' && !catalog.fallback ? labels.stripCatalogAuto : catalogModeText(catalog, labels);
}

/** A value the strip above the canvas can say by itself: "Off" beside an icon
 *  names nothing. Null where the row's own text already reads alone, "N/A"
 *  included. The sketch has its own words (`sketchStateShort`). */
export function stripOptionText(key: typeof DRAW_OPTIONS[number], options: RecordedDrawOptions | null | undefined,
	labels: import('../i18n/types.ts').LangPack): string | null {
	const value = options?.[key];
	if (key === 'composition') return value === 'on' ? labels.stripCompositionOn : value === 'off' ? labels.stripCompositionOff : null;
	// The option lifts the limit: on means there is none.
	if (key === 'wild') return value === 'on' ? labels.stripStrokeUnlimited : value === 'off' ? labels.stripStrokeLimited : null;
	if (key === 'placement') return value === 'words' ? labels.stripPlacementWords : value === 'numbers' ? labels.stripPlacementNumbers : null;
	return null;
}

export function drawOptionRows<K extends typeof DRAW_OPTIONS[number] = typeof DRAW_OPTIONS[number]>(
	options: RecordedDrawOptions | null | undefined, labels: import('../i18n/types.ts').LangPack,
	view: { image?: boolean; names?: DrawOptionNames; order?: readonly K[] } = {}) {
	const names = { placement: labels.drawDefaultsPlacement, route: labels.drawDefaultsRoute, sketch: labels.sketchLabel, composition: labels.drawDefaultsComposition, kotei: labels.drawDefaultsKotei,
		wild: labels.wildButton, catalog: labels.colorCatalogButton, canvas_aspect: labels.drawDefaultsCanvas,
		models: view.image ? labels.drawDefaultsVision : labels.drawDefaultsModel };
	const model = (ref: string | null | undefined) => (ref ? (view.names?.model?.(ref) ?? ref) : labels.drawOptionsUnavailable);
	const keys = ((view.order ?? DRAW_OPTIONS) as readonly K[]).filter((key) =>
		(!view.image || !(TEXT_ONLY_OPTIONS as readonly string[]).includes(key)) &&
		(key !== 'placement' || (options?.route === 'read_and_draw' && (options.placement === 'words' || options.placement === 'numbers'))));
	return keys.map((key) => {
		const value = options?.[key];
		let text = labels.drawOptionsUnavailable;
		if (key === 'placement') {
			text = value === 'words' ? labels.placementWords : labels.placementNumbers;
		} else if (key === 'canvas_aspect' && typeof value === 'string') {
			text = view.names?.canvas?.(value) ?? value;
		} else if (typeof value === 'string') {
			text = value === 'on' ? labels.drawDefaultsOn : value === 'off' ? labels.drawDefaultsOff
				: value === 'read_and_draw' ? labels.drawDefaultsRead : value === 'stages' ? labels.drawDefaultsStages : value;
		} else if (key === 'catalog' && options?.catalog) {
			const catalog = options.catalog;
			const name = catalog.id ? (view.names?.catalog?.(catalog.id) ?? catalog.id) : labels.drawOptionsUnavailable;
			text = `${name} (${catalogModeText(catalog, labels)})`;
		} else if (key === 'models' && options?.models) {
			const models = options.models;
			text = models.vision ? model(models.vision)
				: models.stage1 === models.stage2 ? model(models.stage1)
					: `${model(models.stage1)} / ${model(models.stage2)}`;
		}
		return { key, label: names[key], text };
	});
}
