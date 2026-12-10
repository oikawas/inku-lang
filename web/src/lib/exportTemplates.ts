export type ExportTemplate = {
	id: string;
	name: string;
	description: string;
	y_px: number;
};

// The description a PNG template gets when nobody wrote one: "PNG / Y-axis
// <n>px" in the reader's language. The shared defaults store it as Japanese
// text, and older Web builds saved new templates with it, so a stored text of
// that shape whose number is the template's own height is read as this
// automatic description rather than as words the user wrote. An empty
// description is the automatic one too, and is what new templates now store.
const AUTO_PNG_DESCRIPTION = /^PNG \/ (?:Y軸|Y-axis) (\d+)px$/;

export function isAutoPngDescription(description: string, yPx: number): boolean {
	const text = description.trim();
	if (!text) return true;
	const match = AUTO_PNG_DESCRIPTION.exec(text);
	return match !== null && Number(match[1]) === yPx;
}

export function pngTemplateDescription(
	template: Pick<ExportTemplate, 'description' | 'y_px'>, describe: (yPx: number) => string
): string {
	return isAutoPngDescription(template.description, template.y_px) ? describe(template.y_px) : template.description;
}

// A new template stores no description, so the menu writes it in the reader's
// language and from its height, whatever either becomes later.
export function newPngTemplate(id: string, yPx = 3000): ExportTemplate {
	return { id, name: `PNG ${yPx}px`, description: '', y_px: yPx };
}

// An edit that changes the height and leaves an automatic description alone
// clears the description, so it does not keep naming the old height.
export function patchExportTemplate(template: ExportTemplate, patch: Partial<ExportTemplate>): ExportTemplate {
	const next = { ...template, ...patch };
	const heightChanged = patch.y_px !== undefined && patch.y_px !== template.y_px;
	const descriptionKept = patch.description === undefined || patch.description === template.description;
	if (heightChanged && descriptionKept && isAutoPngDescription(template.description, template.y_px)) next.description = '';
	return next;
}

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
