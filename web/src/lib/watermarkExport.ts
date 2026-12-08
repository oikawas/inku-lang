export type WatermarkSettings = {
	enabled: boolean;
	include_render_hash: boolean;
	include_work_id: boolean;
	include_created_at: boolean;
	include_export_kind: boolean;
	author: string;
	visible: boolean;
};

/**
 * Mirrors core's canonical watermark_defaults:
 * invisible metadata is on by default, while any field that could identify a
 * specific instance, host, or database record defaults to off.
 */
export const DEFAULT_WATERMARK_SETTINGS: WatermarkSettings = {
	enabled: true,
	include_render_hash: true,
	include_work_id: false,
	include_created_at: false,
	include_export_kind: false,
	author: '',
	visible: false
};

export function normalizeWatermarkSettings(value: unknown): WatermarkSettings {
	const raw = value && typeof value === 'object' ? (value as Record<string, unknown>) : {};
	return {
		enabled: typeof raw.enabled === 'boolean' ? raw.enabled : DEFAULT_WATERMARK_SETTINGS.enabled,
		include_render_hash:
			typeof raw.include_render_hash === 'boolean'
				? raw.include_render_hash
				: DEFAULT_WATERMARK_SETTINGS.include_render_hash,
		include_work_id:
			typeof raw.include_work_id === 'boolean'
				? raw.include_work_id
				: DEFAULT_WATERMARK_SETTINGS.include_work_id,
		include_created_at:
			typeof raw.include_created_at === 'boolean'
				? raw.include_created_at
				: DEFAULT_WATERMARK_SETTINGS.include_created_at,
		include_export_kind:
			typeof raw.include_export_kind === 'boolean'
				? raw.include_export_kind
				: DEFAULT_WATERMARK_SETTINGS.include_export_kind,
		author: typeof raw.author === 'string' ? raw.author.slice(0, 120) : DEFAULT_WATERMARK_SETTINGS.author,
		visible: typeof raw.visible === 'boolean' ? raw.visible : DEFAULT_WATERMARK_SETTINGS.visible
	};
}

export function parseWatermarkSettings(raw: string | null): WatermarkSettings {
	if (!raw) return { ...DEFAULT_WATERMARK_SETTINGS };
	try {
		return normalizeWatermarkSettings(JSON.parse(raw));
	} catch {
		return { ...DEFAULT_WATERMARK_SETTINGS };
	}
}

type ApiFetch = (path: string, init?: RequestInit) => Promise<Response>;

async function responseError(response: Response): Promise<Error> {
	const payload = (await response.json().catch(() => null)) as { detail?: unknown } | null;
	return new Error(typeof payload?.detail === 'string' ? payload.detail : `HTTP ${response.status}`);
}

export async function fetchWatermarkedSvg(
	apiFetch: ApiFetch,
	body: {
		id?: string | null;
		svg?: string | null;
		profile?: string;
		description?: string | null;
		watermark: WatermarkSettings;
	}
): Promise<string> {
	const response = await apiFetch('/api/history/export-svg', {
		method: 'POST',
		headers: { 'Content-Type': 'application/json' },
		body: JSON.stringify({
			...(body.id ? { id: body.id } : {}),
			...(body.svg ? { svg: body.svg } : {}),
			profile: body.profile ?? 'display',
			...(body.description ? { description: body.description } : {}),
			watermark: normalizeWatermarkSettings(body.watermark)
		})
	});
	if (!response.ok) throw await responseError(response);
	return response.text();
}

export async function fetchWatermarkedPng(
	apiFetch: ApiFetch,
	body: {
		id?: string | null;
		svg?: string | null;
		height: number;
		transparent: boolean;
		utc_offset_minutes?: number;
		export_kind?: string;
		watermark: WatermarkSettings;
	}
): Promise<Blob> {
	const response = await apiFetch('/api/history/export-png', {
		method: 'POST',
		headers: { 'Content-Type': 'application/json' },
		body: JSON.stringify({
			...(body.id ? { id: body.id } : { svg: body.svg ?? '' }),
			height: Math.max(16, Math.min(16384, Math.round(body.height))),
			transparent: body.transparent,
			utc_offset_minutes: body.utc_offset_minutes ?? -new Date().getTimezoneOffset(),
			export_kind: body.export_kind ?? 'png',
			watermark: normalizeWatermarkSettings(body.watermark)
		})
	});
	if (!response.ok) throw await responseError(response);
	const blob = await response.blob();
	return blob.type === 'image/png' ? blob : new Blob([blob], { type: 'image/png' });
}

function bytesToBase64(bytes: Uint8Array): string {
	let binary = '';
	const chunk = 0x8000;
	for (let i = 0; i < bytes.length; i += chunk) {
		binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
	}
	return btoa(binary);
}

export async function stampPngWithWatermark(
	apiFetch: ApiFetch,
	png: Blob,
	opts: {
		id?: string | null;
		export_kind?: string;
		watermark: WatermarkSettings;
	}
): Promise<Blob> {
	const settings = normalizeWatermarkSettings(opts.watermark);
	if (!settings.enabled) return png;
	const bytes = new Uint8Array(await png.arrayBuffer());
	const response = await apiFetch('/api/history/watermark-png', {
		method: 'POST',
		headers: { 'Content-Type': 'application/json' },
		body: JSON.stringify({
			png_base64: bytesToBase64(bytes),
			...(opts.id ? { id: opts.id } : {}),
			export_kind: opts.export_kind ?? 'png',
			watermark: settings
		})
	});
	if (!response.ok) throw await responseError(response);
	const blob = await response.blob();
	return blob.type === 'image/png' ? blob : new Blob([blob], { type: 'image/png' });
}
