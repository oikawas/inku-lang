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

function sanitizeAuthor(value: string): string {
	// Strip lone UTF-16 surrogates and truncate by Unicode code points (never bisecting surrogate pairs).
	const cleaned = value.replace(/[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/g, '');
	return Array.from(cleaned.trim()).slice(0, 120).join('');
}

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
		author: typeof raw.author === 'string' ? sanitizeAuthor(raw.author) : DEFAULT_WATERMARK_SETTINGS.author,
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
	// Never upload a saved work's full SVG in JSON (may exceed the 16 MiB body cap);
	// send only its id so the Server reads it from the database.
	const payload = body.id
		? {
				id: body.id,
				profile: body.profile ?? 'display',
				...(body.description ? { description: body.description } : {}),
				watermark: normalizeWatermarkSettings(body.watermark)
			}
		: {
				svg: body.svg ?? '',
				profile: body.profile ?? 'display',
				...(body.description ? { description: body.description } : {}),
				watermark: normalizeWatermarkSettings(body.watermark)
			};
	const response = await apiFetch('/api/history/export-svg', {
		method: 'POST',
		headers: { 'Content-Type': 'application/json' },
		body: JSON.stringify(payload)
	});
	if (!response.ok) throw await responseError(response);
	return response.text();
}

const PNG_SIGNATURE = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];

function base64ToBytes(b64: string): Uint8Array {
	const binary = atob(b64);
	const out = new Uint8Array(binary.length);
	for (let i = 0; i < binary.length; i += 1) out[i] = binary.charCodeAt(i);
	return out;
}

const IHDR_TYPE = [0x49, 0x48, 0x44, 0x52]; // "IHDR"

function asciiSlice(bytes: Uint8Array, start: number, end: number): string {
	let out = '';
	for (let i = start; i < end; i += 1) out += String.fromCharCode(bytes[i]);
	return out;
}

function chunkKeyword(bytes: Uint8Array, dataStart: number, dataEnd: number): string | null {
	let nul = -1;
	for (let i = dataStart; i < dataEnd; i += 1) {
		if (bytes[i] === 0) {
			nul = i;
			break;
		}
	}
	return nul < 0 ? null : asciiSlice(bytes, dataStart, nul);
}

/**
 * Splice raw PNG chunks produced by core immediately after IHDR without touching
 * pixel data or round-tripping large PNGs over HTTP. Validates IHDR and strips
 * any prior `iTXt` `inku:watermark` chunk for idempotency.
 */
export async function splicePngChunksAfterIhdr(png: Blob, chunks: Uint8Array): Promise<Blob> {
	if (chunks.length === 0) return png;
	const source = new Uint8Array(await png.arrayBuffer());
	if (source.length < 8 + 25 || PNG_SIGNATURE.some((byte, i) => source[i] !== byte)) return png;
	const view = new DataView(source.buffer, source.byteOffset, source.byteLength);
	const ihdrLength = view.getUint32(8);
	if (ihdrLength !== 13 || IHDR_TYPE.some((byte, i) => source[12 + i] !== byte)) return png;
	const insertAt = 8 + 12 + ihdrLength;
	if (insertAt > source.length) return png;

	// Strip any prior inku:watermark iTXt chunk for idempotency.
	const keptTail: Uint8Array[] = [];
	let tailLen = 0;
	let cursor = insertAt;
	while (cursor + 12 <= source.length) {
		const len = view.getUint32(cursor);
		const end = cursor + 12 + len;
		if (end > source.length) return png;
		const type = asciiSlice(source, cursor + 4, cursor + 8);
		const isOldWatermark =
			type === 'iTXt' && chunkKeyword(source, cursor + 8, cursor + 8 + len) === 'inku:watermark';
		if (!isOldWatermark) {
			const slice = source.subarray(cursor, end);
			keptTail.push(slice);
			tailLen += slice.length;
		}
		cursor = end;
		if (type === 'IEND') break;
	}

	const out = new Uint8Array(insertAt + chunks.length + tailLen);
	out.set(source.subarray(0, insertAt), 0);
	out.set(chunks, insertAt);
	let offset = insertAt + chunks.length;
	for (const part of keptTail) {
		out.set(part, offset);
		offset += part.length;
	}
	return new Blob([out], { type: 'image/png' });
}

export async function stampPngWithWatermark(
	apiFetch: ApiFetch,
	png: Blob,
	opts: {
		id?: string | null;
		render_hash?: string | null;
		created_at_ms?: number | null;
		export_kind?: string;
		watermark: WatermarkSettings;
	}
): Promise<Blob> {
	const settings = normalizeWatermarkSettings(opts.watermark);
	if (!settings.enabled) return png;
	const response = await apiFetch('/api/history/watermark-chunks', {
		method: 'POST',
		headers: { 'Content-Type': 'application/json' },
		body: JSON.stringify({
			...(opts.id ? { id: opts.id } : {}),
			...(opts.render_hash ? { render_hash: opts.render_hash } : {}),
			...(opts.created_at_ms != null ? { created_at_ms: opts.created_at_ms } : {}),
			export_kind: opts.export_kind ?? 'png',
			watermark: settings
		})
	});
	if (!response.ok) throw await responseError(response);
	const data = (await response.json()) as { applied?: boolean; chunks_base64?: string };
	if (!data?.applied || !data.chunks_base64) return png;
	return splicePngChunksAfterIhdr(png, base64ToBytes(data.chunks_base64));
}
