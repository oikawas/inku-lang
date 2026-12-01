/** Read DDL files through the Server's shared core boundary. */
import type { ApiFetch } from '../../transport/api-fetch';

export type ImportedPlugin = { definition: Record<string, unknown>; note: string };
export type DdlImport = { ddl: string; plugins: ImportedPlugin[]; names: string[] };

export async function parseDdlImport(text: string, language: 'ja' | 'en', apiFetch: ApiFetch): Promise<DdlImport & { edits: number | null }> {
	const response = await apiFetch('/api/ddl-export/import', {
		method: 'POST', headers: { 'Content-Type': 'application/json' },
		body: JSON.stringify({ text, language })
	});
	if (!response.ok) {
		const body = await response.json().catch(() => ({}));
		throw new Error(typeof body.detail === 'string' ? body.detail : 'ddl_export_invalid');
	}
	const answer = await response.json();
	if (answer.outcome !== 'ok' || (answer.ddl !== null && typeof answer.ddl !== 'string') || !Array.isArray(answer.plugins) || !Array.isArray(answer.names)
		|| (answer.migrated_edits !== null && (!Number.isSafeInteger(answer.migrated_edits) || answer.migrated_edits < 0))) {
		throw new Error('ddl_export_invalid');
	}
	return { ddl: answer.ddl ?? '', plugins: answer.plugins, names: answer.names, edits: answer.migrated_edits };
}

export async function importDdl(text: string, language: 'ja' | 'en', apiFetch: ApiFetch): Promise<DdlImport & { edits: number | null }> {
	return parseDdlImport(text, language, apiFetch);
}
