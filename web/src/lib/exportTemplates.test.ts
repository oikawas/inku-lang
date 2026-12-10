import assert from 'node:assert/strict';
import { test } from 'node:test';
import { newPngTemplate, patchExportTemplate, pngTemplateDescription, readExportTemplates, writeExportTemplates } from './exportTemplates';

test('export templates use the Server response on read and save', async () => {
	const sent = [{ id: 'custom', name: ' Poster ', description: ' x ', y_px: 1200 }];
	const normalized = [{ id: 'custom', name: 'Poster', description: 'x', y_px: 1200 }];
	const requests: Array<{ path: string; init?: RequestInit }> = [];
	const api = async (path: string, init?: RequestInit) => {
		requests.push({ path, init });
		return Response.json({ templates: normalized });
	};
	assert.deepEqual(await readExportTemplates(api), normalized);
	assert.deepEqual(await writeExportTemplates(api, sent, () => ''), normalized);
	assert.deepEqual(JSON.parse(String(requests[1].init?.body)), { templates: sent });
});

const ja = (px: number) => `PNG / Y軸 ${px}px`;
const en = (px: number) => `PNG / Y-axis ${px}px`;

test('an automatic PNG description follows the reader language', () => {
	for (const description of ['PNG / Y軸 1080px', 'PNG / Y-axis 1080px', '']) {
		const template = { id: 'png-1080', name: 'PNG 1080px', description, y_px: 1080 };
		assert.equal(pngTemplateDescription(template, en), 'PNG / Y-axis 1080px');
		assert.equal(pngTemplateDescription(template, ja), 'PNG / Y軸 1080px');
	}
	const added = { id: 'png-x', name: 'PNG 512px', description: 'PNG / Y軸 512px', y_px: 512 };
	assert.equal(pngTemplateDescription(added, en), 'PNG / Y-axis 512px');
});

test('a description the user wrote is shown as written', () => {
	const written = { id: 'poster', name: 'Poster', description: 'A2 poster', y_px: 7016 };
	assert.equal(pngTemplateDescription(written, en), 'A2 poster');
	// The automatic shape naming another height is not the automatic one for this template.
	const other = { id: 'png-x', name: 'PNG', description: 'PNG / Y軸 3000px', y_px: 512 };
	assert.equal(pngTemplateDescription(other, en), 'PNG / Y軸 3000px');
});

test('a new template stores no Japanese description', () => {
	const template = newPngTemplate('png-new');
	assert.equal(template.description, '');
	assert.equal(template.y_px, 3000);
	assert.equal(pngTemplateDescription(template, en), 'PNG / Y-axis 3000px');
});

test('changing the height clears an automatic description and keeps a written one', () => {
	const auto = { id: 'png-x', name: 'PNG 3000px', description: 'PNG / Y軸 3000px', y_px: 3000 };
	const moved = patchExportTemplate(auto, { ...auto, y_px: 512 });
	assert.equal(moved.description, '');
	assert.equal(pngTemplateDescription(moved, en), 'PNG / Y-axis 512px');
	const written = { ...auto, description: 'Print' };
	assert.equal(patchExportTemplate(written, { ...written, y_px: 512 }).description, 'Print');
	assert.equal(patchExportTemplate(auto, { ...auto, y_px: 512, description: 'Mine' }).description, 'Mine');
	assert.equal(patchExportTemplate(auto, { name: 'Renamed' }).description, 'PNG / Y軸 3000px');
});
