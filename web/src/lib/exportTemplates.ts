export type ExportTemplate = {
	id: string;
	name: string;
	description: string;
	y_px: number;
};

type ApiFetch = (path: string, init?: RequestInit) => Promise<Response>;

export async function readExportTemplates(apiFetch: ApiFetch): Promise<ExportTemplate[]> {
	const response = await apiFetch('/api/auth/me/export-templates', { cache: 'no-store' });
	if (!response.ok) throw new Error(`HTTP ${response.status}`);
	return ((await response.json()) as { templates: ExportTemplate[] }).templates;
}
export async function writeExportTemplates(
	apiFetch: ApiFetch, templates: ExportTemplate[], describeError: (detail: unknown, status: number) => string
): Promise<ExportTemplate[]> {
	const response = await apiFetch('/api/auth/me/export-templates', {
		method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ templates })
	});
	if (!response.ok) {
		const data = await response.json().catch(() => ({})) as { detail?: unknown };
		throw new Error(describeError(data.detail, response.status));
	}
	return ((await response.json()) as { templates: ExportTemplate[] }).templates;
}
