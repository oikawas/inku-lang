/**
 * What the client asks for when a work leaves as one sheet.
 *
 * Kept apart from the download itself so the request body can be driven
 * directly: the seal is chosen in the UI and honoured by the server, and a card
 * that always sends the same constant would look correct in the picture and be
 * wrong in the other setting.
 *
 * The card takes its shape from the work (2026-11-28), so there is no page
 * shape to choose. A `layout` left in stored settings is dropped on reading.
 */

export type CardExportSettings = {
	seal: boolean;
};

export type CardExportRequestBody = {
	id: string;
	seal: boolean;
	/** The bitmap's height in pixels; absent keeps the card's own size. */
	height?: number;
};

// The seal is on by default. A card that carries no mark of where it came from
// is the honest option to offer, not the one to make people opt into.
export const DEFAULT_CARD_EXPORT_SETTINGS: CardExportSettings = {
	seal: true
};

export function normalizeCardExportSettings(value: unknown): CardExportSettings {
	const raw = value && typeof value === 'object' ? value as Partial<CardExportSettings> : {};
	return {
		// Only an explicit false turns the seal off, so a stored setting written
		// before this flag existed keeps the default rather than reading as off.
		seal: raw.seal === false ? false : DEFAULT_CARD_EXPORT_SETTINGS.seal
	};
}

export function parseCardExportSettings(value: string | null): CardExportSettings {
	if (!value) return { ...DEFAULT_CARD_EXPORT_SETTINGS };
	try {
		return normalizeCardExportSettings(JSON.parse(value));
	} catch {
		return { ...DEFAULT_CARD_EXPORT_SETTINGS };
	}
}

export function cardExportRequestBody(
	id: string,
	settings: CardExportSettings,
	height?: number
): CardExportRequestBody {
	const body: CardExportRequestBody = { id, seal: settings.seal };
	if (height !== undefined) body.height = height;
	return body;
}
