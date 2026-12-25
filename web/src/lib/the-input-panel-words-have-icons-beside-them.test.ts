// Run with: npm run test:unit  (node:test, no test dependency)
//
// The input panel's tab names, the describe tab's labels and its buttons carry a
// decorative icon at their left (the author, 2026-12-06). There is no component
// renderer here, so this reads the sources: the shape table has every name, the
// icon is hidden from assistive technology, and each named place has its icon
// while its word (and aria-label) stays.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';
import { INKU_ICON_SHAPES } from './icons/inkuIconShapes';
import { ja } from './i18n/ja';
import { en } from './i18n/en';

const read = (path: string) => fs.readFileSync(new URL(path, import.meta.url), 'utf8');
const ICON = read('./components/InkuIcon.svelte');

const NAMES = [
	// the status line's nine and the two route buttons
	'canvas', 'drawing-model', 'color-catalog', 'draw-route', 'sketch', 'composition', 'lift-stroke-limit', 'svg-size', 'created', 'route-in-words', 'route-with-plan',
	// the tabs
	'tab-describe', 'tab-image', 'tab-batch',
	// the labels
	'label-steps', 'label-flow', 'label-comp-form', 'label-main-law', 'label-laws', 'label-color-scheme', 'label-reason', 'label-things', 'label-ddl',
	// the buttons
	'btn-new', 'btn-change', 'btn-paint', 'btn-change-comp', 'btn-change-layout', 'btn-ddl-new', 'btn-ddl-editor', 'btn-discard', 'btn-replay-ddl',
	// canvas, history strip and lineage tab (extra-icons-v1)
	'btn-refine', 'btn-history', 'btn-star', 'btn-star-filled', 'btn-share', 'btn-lineage-vertical', 'btn-lineage-horizontal', 'btn-lineage-map', 'btn-okugaki', 'btn-new-root', 'btn-card-detail',
	// the refine menu's two new ones (extra-v2)
	'menu-ground', 'menu-tool',
	// the library toolbar's four new ones (extra-v3)
	'lib-thumbs', 'lib-list', 'lib-chronological', 'lib-import-pack',
	// the settings dialog's tabs and buttons (settings-v1)
	'set-display', 'set-batch-retry', 'set-demo', 'set-chatgpt', 'set-file-save', 'set-clipboard', 'set-users', 'set-db', 'set-server', 'set-logs', 'set-limits', 'set-plugins', 'set-unread',
	'btn-refresh', 'btn-save', 'btn-unlink',
	// the app rail (2026-12-07-rail-v1)
	'rail-expand', 'rail-collapse', 'rail-user', 'rail-ui-mode-simple', 'rail-ui-mode-custom', 'rail-ui-mode-full',
	'rail-tooltips-on', 'rail-tooltips-off', 'rail-settings', 'rail-theme-light', 'rail-theme-dark',
	// the app rail's help button (2026-12-10-rail-v4)
	'rail-help',
	// the history strip's open / close button (2026-12-07-rail-v2)
	'history-expand', 'history-collapse',
	// the screens' buttons and the canvas tabs (2026-12-07-extra-v4)
	'btn-choose-image', 'btn-close', 'btn-save-child', 'nav-chevron-left', 'nav-chevron-right',
	'btn-select-all', 'btn-delete-all', 'nav-arrow-left', 'nav-arrow-right', 'tab-work',
	// the phone apps' camera (2026-12-07-extra-v5): Android and iOS only, not drawn on any Web screen
	'btn-camera',
	// the phone apps' controls and the lineage's kinds of change (2026-12-09-extra-v6): in the table, not yet drawn on any Web screen
	'btn-filter', 'btn-filter-active', 'btn-more', 'btn-export', 'btn-presentation', 'btn-caption',
	'change-reinterpretation', 'change-language', 'change-canvas-fit', 'change-chunk-move', 'change-render-engine',
	'change-seed', 'change-renga', 'change-variation', 'change-origin', 'change-unknown',
	// the saijiki's category headings (2026-12-10-saijiki-v2); tezawari and ji reuse menu-tool and menu-ground
	'saijiki-katachi', 'saijiki-katamuki', 'saijiki-tsuranari', 'saijiki-omote', 'saijiki-sabaki', 'saijiki-kime',
	'saijiki-iro', 'saijiki-yuragi', 'saijiki-basho', 'saijiki-ugoki', 'saijiki-jun', 'saijiki-wariai',
	'saijiki-futosa', 'saijiki-ookisa', 'saijiki-kotei', 'saijiki-aida',
	// Onpu playback controls (2026-12-13-extra-v7).
	'btn-onpu-play', 'btn-onpu-pause', 'btn-onpu-forward-10', 'btn-onpu-last-10',
	'btn-placement', 'btn-caption-horizontal', 'btn-caption-vertical', 'btn-exhibit',
	// the revision mark and the delete that cannot be undone (the author, 2026-12-24)
	'btn-flag', 'btn-flag-filled', 'btn-delete-permanent',
	// moving the things of a picture (the author, 2026-12-25)
	'btn-grab', 'btn-examples'
];

test('the shape table has every name, once, with a shape inside', () => {
	assert.equal(NAMES.length, 135);
	assert.deepEqual(Object.keys(INKU_ICON_SHAPES).sort(), [...NAMES].sort());
	for (const [name, inner] of Object.entries(INKU_ICON_SHAPES)) assert.match(inner, /^<(?:path|rect|circle|line|polyline|ellipse|polygon) /, `${name} has no shape`);
});

test('the icon is decorative, 16 x 16, and drawn in the repository\'s inline svg form', () => {
	assert.match(ICON, /<svg class="inku-icon" class:dim class:heading class:rail use:snapToDevicePixel viewBox=\{heading \? '0 0 22 22' : '0 0 16 16'\} fill="none" stroke="currentColor" stroke-width=\{heading \? '2' : '1\.4'\} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">/);
	assert.match(ICON, /\.inku-icon \{[^}]*flex: none; width: calc\(16px \* var\(--ui-text-scale\)\); height: calc\(16px \* var\(--ui-text-scale\)\);/);
	// The app rail's buttons alone take 20px (the author, 2026-12-24).
	assert.match(ICON, /\.inku-icon\.rail \{ width: calc\(20px \* var\(--ui-text-scale\)\); height: calc\(20px \* var\(--ui-text-scale\)\); \}/);
	// Thin words (fg3 alone) take the status line's halfway colour; theme tokens only.
	assert.match(ICON, /\.inku-icon\.dim \{ color: color-mix\(in srgb, var\(--fg2\) 50%, var\(--fg3\)\); \}/);
	assert.doesNotMatch(ICON.slice(ICON.indexOf('<style>')), /#[0-9a-fA-F]{3,8}\b|rgb\(/);
	assert.doesNotMatch(ICON.slice(ICON.indexOf('</script>')), /role=|aria-label/);
});

// [file, the markup that must stay, the icon that must come before it]
const PLACES: [string, RegExp][] = [
	['./components/InputPanel.svelte', /<InkuIcon name=\{TAB_ICON\[item\.mode\]\} dim=\{[^}]*\} \/><span class="tab-label">\{item\.label\}<\/span>/],
	['./components/InputPanel.svelte', /<InkuIcon name="tab-describe" \/>\{t\(\)\.inputSectionLabel\}/],
	['./components/InputPanel.svelte', /<InkuIcon name="drawing-model" dim \/>\{t\(\)\.modelButton\}/],
	['./components/InputPanel.svelte', /<InkuIcon name="color-catalog" dim \/>\{t\(\)\.colorCatalogButton\}/],
	['./components/InputPanel.svelte', /<InkuIcon name="btn-change" \/>\{t\(\)\.editButton\}<\/button>/],
	['./components/InputPanel.svelte', /<InkuIcon name="btn-examples" \/>\{t\(\)\.examplesTitle\}/],
	['./components/InputPanel.svelte', /<InkuIcon name="btn-new" \/>\{t\(\)\.clearInputBtn\}/],
	['./components/CanvasAspectPlugin.svelte', /<InkuIcon name="canvas" dim \/>\{t\(\)\.canvasAspectButton\}/],
	['./components/CanvasAspectPlugin.svelte', /\{#if row\}<InkuIcon name="btn-change" \/>\{\/if\}<span>\{row \? t\(\)\.editButton/],
	['./components/DrawConditions.svelte', /<InkuIcon name="draw-route" dim \/>\{isJapanese \? '描き方' : 'Drawing'\}/],
	['./components/DrawConditions.svelte', /<InkuIcon name="label-steps" dim \/>\{isJapanese \? '通す段' : 'Steps'\}/],
	['./components/DrawConditions.svelte', /<InkuIcon name="label-flow" dim \/>\{isJapanese \? '流れ' : 'Flow'\}/],
	['./components/DrawConditions.svelte', /<InkuIcon name=\{ROUTE_ICON\[option\]\} \/>\{drawRouteLabel\(option, isJapanese\)\}/],
	['./components/DrawConditions.svelte', /read_and_draw: 'route-in-words', stages: 'route-with-plan'/],
	['./components/PaintButton.svelte', /<InkuIcon name="btn-paint" \/>\s*<span>\{@render children\(\)\}<\/span>/],
	['./features/composition-record/CompositionSection.svelte', /<InkuIcon name="btn-change-comp" \/>\{t\(\)\.workActionComposition\}/],
	['./features/composition-record/CompositionSection.svelte', /<InkuIcon name="btn-change-layout" \/>\{t\(\)\.canvasVaryComposition\}/],
	['./features/composition-record/CompositionSection.svelte', /<dt><InkuIcon name="label-comp-form" dim \/>\{t\(\)\.compositionFormTerm\}<\/dt>/],
	['./features/composition-record/CompositionSection.svelte', /<dt><InkuIcon name="label-main-law" dim \/>\{t\(\)\.compositionMainLawTerm\}<\/dt>/],
	['./features/composition-record/CompositionSection.svelte', /<dt><InkuIcon name="label-laws" dim \/>\{t\(\)\.compositionLawsTerm\}<\/dt>/],
	['./features/composition-record/CompositionSection.svelte', /<dt><InkuIcon name="label-color-scheme" dim \/>\{t\(\)\.compositionColorsTerm\}<\/dt>/],
	['./features/composition-record/CompositionSection.svelte', /<dt><InkuIcon name="label-reason" dim \/>\{t\(\)\.compositionReasonTerm\}<\/dt>/],
	['./features/composition-record/CompositionSection.svelte', /<InkuIcon name="label-things" dim \/>\{t\(\)\.compositionThingsHead\}/],
	['./components/DdlViewer.svelte', /<span class="ddl-viewer-label"><InkuIcon name="label-ddl" \/>\{primaryLabel\}<\/span>/],
	['./components/DdlViewer.svelte', /<InkuIcon name="btn-ddl-editor" \/>\{t\(\)\.ddlEditButton\}/],
	['./components/DdlViewer.svelte', /<InkuIcon name="btn-discard" \/>\{t\(\)\.ddlDiscardEdits\}/],
	['./components/DdlViewer.svelte', /<InkuIcon name="btn-replay-ddl" \/>\{t\(\)\.replayFromDdlButton\}/],
	['./components/DdlEditorDialog.svelte', /class="ddled-save"[^>]*><InkuIcon name="btn-save" \/>\{t\(\)\.ddlSaveDraft\}<\/button>/],
	['../routes/+page.svelte', /<InkuIcon name="btn-ddl-new" \/>\{t\(\)\.ddlNewButton\}/],
	['./components/WorkActionMenu.svelte', /<InkuIcon name="btn-refine" \/><span>\{t\(\)\.workActionRefine\}<\/span>/],
	['./components/HistoryStrip.svelte', /<InkuIcon name="btn-history" \/><span>\{t\(\)\.historyTitle\} /],
	['./components/HistoryStrip.svelte', /<InkuIcon name=\{historyStarredOnly \? 'btn-star-filled' : 'btn-star'\} \/>\{t\(\)\.historyStarredOnly\}/],
	['./components/HistoryStrip.svelte', /<InkuIcon name="btn-flag" \/>\{t\(\)\.historyForRevisionOnly\}/],
	['./components/HistoryStrip.svelte', /<InkuIcon name="btn-share" \/>\{t\(\)\.historyForShareOnly\}/],
	['./components/HistoryManager.svelte', /<InkuIcon name=\{historyManagerStarredOnly \? 'btn-star-filled' : 'btn-star'\} \/><span class="bar-word">\{t\(\)\.historyStarredOnly\}<\/span>/],
	['./components/HistoryManager.svelte', /<InkuIcon name="btn-flag" \/><span class="bar-word">\{t\(\)\.historyForRevisionOnly\}<\/span>/],
	['./components/HistoryManager.svelte', /<InkuIcon name="btn-share" \/><span class="bar-word">\{t\(\)\.historyForShareOnly\}<\/span>/],
	['./components/LineagePanel.svelte', /<InkuIcon name="btn-lineage-vertical" \/>\{isJapanese \? '縦' : 'Vertical'\}/],
	['./components/LineagePanel.svelte', /<InkuIcon name="btn-lineage-horizontal" \/>\{isJapanese \? '横' : 'Horizontal'\}/],
	// 'Close map' left the header for the map's corner × (2026-12-07):
	// the-lineage-map-closes-from-its-corner.test.ts reads it there.
	['./components/LineagePanel.svelte', /<InkuIcon name="btn-lineage-map" \/>\{isJapanese \? '全体図' : 'Map'\}/],
	['./components/LineagePanel.svelte', /<InkuIcon name="btn-okugaki" \/>\{t\(\)\.okugakiRead\}/],
	['./components/LineagePanel.svelte', /<InkuIcon name="btn-new-root" \/>\{isJapanese \? '新しい起点にする' : 'Start a new origin'\}/],
	['./components/LineagePanel.svelte', /<InkuIcon name="btn-card-detail" \/>\{isJapanese \? '詳細' : 'Details'\}/]
];

test('every named place has its icon in front of its word', () => {
	for (const [file, pattern] of PLACES) assert.match(read(file), pattern, `${file}: ${pattern}`);
});

test('the words, aria-labels and tooltips stay where they were', () => {
	const panel = read('./components/InputPanel.svelte');
	assert.match(panel, /aria-label=\{pictureConditions \? t\(\)\.modelSelectionVisionHint : t\(\)\.tooltipInputModel\}/);
	assert.match(panel, /aria-label=\{t\(\)\.tooltipInputCatalog\}/);
	assert.match(panel, /<Tooltip placement=\{item\.mode === 'single' \? 'bottom-right' : 'bottom-left'\}|<Tooltip\s+placement=\{item\.mode === 'single'/);
	assert.match(read('./components/DrawConditions.svelte'), /aria-label=\{isJapanese \? '描き方' : 'Drawing'\}/);
	assert.doesNotMatch(read('./components/PaintButton.svelte'), /▶/);
});

test('a ghost button with an icon lines it up with its word', () => {
	assert.match(read('../routes/+page.svelte'), /:global\(\.ghost-btn\.has-icon\) \{ display: inline-flex; align-items: center; justify-content: center; gap: 5px; \}/);
});

test('the replay button no longer begins with the arrow that the icon replaces', () => {
	assert.doesNotMatch(ja.replayFromDdlButton, /↺/);
	assert.doesNotMatch(en.replayFromDdlButton, /↺/);
	assert.equal(ja.replayFromDdlButton, '指示書から描画');
	assert.equal(en.replayFromDdlButton, 'Paint from instructions');
});

test('the history filters show their state by shape and background, not by a check mark', () => {
	const strip = read('./components/HistoryStrip.svelte');
	assert.doesNotMatch(strip, /history-filter-check|✓/);
	assert.equal((strip.match(/aria-pressed=\{history(?:StarredOnly|ForRevisionOnly|ForShareOnly)\}/g) ?? []).length, 3);
	assert.equal((strip.match(/class:ghost-active=/g) ?? []).length, 3);
});

// The library's three filters take the history strip's design (the author,
// 2026-12-06): the same icons, no check mark, and the same button rules.
test('the library filters look like the history strip filters, without a check mark', () => {
	const strip = read('./components/HistoryStrip.svelte');
	const manager = read('./components/HistoryManager.svelte');
	assert.doesNotMatch(manager, /history-filter-check|✓/);
	assert.doesNotMatch(manager, /\.history-filter-btn::after/);
	assert.equal((manager.match(/aria-pressed=\{historyManager(?:StarredOnly|ForRevisionOnly|ForShareOnly)\}/g) ?? []).length, 3);
	const group = manager.slice(manager.indexOf('<div class="history-filter-group"'), manager.indexOf('</div>', manager.indexOf('<div class="history-filter-group"')));
	assert.equal((group.match(/<Tooltip placement="bottom-right" text=\{t\(\)\.tooltipHistory(?:StarredOnly|ForRevisionOnly|ForShareOnly)\}>/g) ?? []).length, 3);
	assert.equal((group.match(/class:ghost-active=\{historyManager(?:StarredOnly|ForRevisionOnly|ForShareOnly)\}/g) ?? []).length, 3);
	assert.match(group, /\{#if !singleUserMode\}[\s\S]*historyForShareOnly/);
	const rules = (source: string) => {
		const style = source.slice(source.indexOf('<style>'));
		return ['.history-filter-btn {', '.history-filter-btn.ghost-active {', '.history-filter-btn.ghost-active:hover:not(:disabled) {', '.history-filter-btn:focus-visible {'].map((head) => {
			const start = style.indexOf(`\t${head}`);
			assert.ok(start >= 0, `${head} is missing`);
			// The Library's are narrower, for its two rows at 1280 (2026-12-24).
			return style.slice(start, style.indexOf('}', start) + 1).replace(/\t\t(?:min-width|padding):[^\n]*\n/g, '');
		});
	};
	assert.deepEqual(rules(manager), rules(strip));
});

test('the round star button draws the star icon (outline off, filled on) and keeps its names', () => {
	const canvas = read('./features/canvas/CanvasArtworkWorkspace.svelte');
	const start = canvas.indexOf('canvas-icon-btn canvas-star-btn');
	const button = canvas.slice(start, canvas.indexOf('</button>', start));
	assert.match(button, /<InkuIcon name=\{statusHistoryItem\?\.starred \? 'btn-star-filled' : 'btn-star'\} \/>/);
	assert.doesNotMatch(button, /★/);
	assert.match(button, /aria-pressed=\{!!statusHistoryItem\?\.starred\}/);
	assert.match(button, /aria-label=\{statusHistoryItem\?\.starred \? t\(\)\.starOn : t\(\)\.starOff\}/);
});

test('all eleven refine menu choices carry an icon decided by the WorkAction, with the word kept', () => {
	const menu = read('./components/WorkActionMenu.svelte');
	const expected: Record<string, string> = {
		'color-catalog': 'color-catalog', 'color-arrangement': 'label-color-scheme', ground: 'menu-ground', tool: 'menu-tool',
		grab: 'btn-grab', layout: 'btn-change-layout', instructions: 'btn-ddl-editor', description: 'tab-describe',
		'composition-form': 'btn-change-comp', 'sketch-grain': 'sketch', models: 'drawing-model'
	};
	const map = menu.slice(menu.indexOf('const ACTION_ICON = {'), menu.indexOf('} as const satisfies'));
	for (const [action, icon] of Object.entries(expected)) {
		assert.match(map, new RegExp(`'?${action}'?: '${icon}'`), `${action} -> ${icon}`);
		assert.ok(icon in INKU_ICON_SHAPES, `${icon} is in the table`);
		assert.match(menu, new RegExp(`select\\('${action}', event\\)\\}><InkuIcon name=\\{ACTION_ICON\\['${action}'\\]\\} /><span class="work-action-label">\\{t\\(\\)\\.\\w+\\}</span>`), `${action} keeps its word beside the icon`);
	}
	assert.equal((menu.match(/role="menuitem"/g) ?? []).length, 15);
	assert.equal((menu.match(/<InkuIcon name=\{ACTION_ICON\[/g) ?? []).length, 11);
	// the LLM mark stays at the right edge; the word takes the room (flex: 1)
	assert.match(menu, /\.work-action-label \{ flex: 1;/);
});

test('the small star on a lineage member card draws the star icon, with no star character, and keeps its names', () => {
	const manager = read('./components/HistoryManager.svelte');
	const start = manager.indexOf('onclick={(event) => toggleLineageMemberStar(it, event)}');
	const open = manager.lastIndexOf('<button', start);
	const button = manager.slice(open, manager.indexOf('</button>', start));
	assert.match(button, /<InkuIcon name=\{it\.starred \? 'btn-star-filled' : 'btn-star'\} \/>/);
	assert.doesNotMatch(button, /★|☆/);
	assert.match(manager.slice(0, open), /<Tooltip placement="top" text=\{it\.starred \? t\(\)\.starOn : t\(\)\.starOff\}>\s*$/);
	assert.match(button, /aria-label=\{it\.starred \? t\(\)\.starOn : t\(\)\.starOff\}/);
	assert.match(button, /class:starred=\{!!it\.starred\}/);
});

test('the star on a lineage tab card draws the star icon, with no star character, and keeps its names', () => {
	const panel = read('./components/LineagePanel.svelte');
	const start = panel.indexOf('class="card-star"');
	const button = panel.slice(panel.lastIndexOf('<button', start), panel.indexOf('</button>', start));
	assert.match(button, /<InkuIcon name=\{node\.history\.starred \? 'btn-star-filled' : 'btn-star'\} \/>/);
	assert.doesNotMatch(button, /★|☆/);
	assert.match(button, /aria-label=\{node\.history\.starred \? t\(\)\.starOn : t\(\)\.starOff\}/);
	assert.match(button, /aria-pressed=\{!!node\.history\.starred\}/);
	assert.match(panel, /\.card-star \{[^}]*display: inline-flex; align-items: center; justify-content: center;/);
	assert.doesNotMatch(panel.match(/\.card-star \{[^}]*\}/)![0], /font-size/);
});

test('the history strip, the history manager and the presentation star buttons draw the star icon, with no star character, and keep their names', () => {
	const slice = (src: string, marker: string) => {
		const start = src.indexOf(marker);
		assert.notEqual(start, -1, marker);
		return src.slice(src.lastIndexOf('<button', start), src.indexOf('</button>', start));
	};
	const strip = read('./components/HistoryStrip.svelte');
	const manager = read('./components/HistoryManager.svelte');
	const overlay = read('./features/canvas/CanvasPresentationOverlay.svelte');
	const buttons = [
		[slice(strip, 'class="thumb-star"'), 'it'],
		[slice(manager, 'class="hash-row-star"\n'), 'it'],
		[slice(manager, 'class="thumb-star mini-star"'), 'it'],
		[slice(overlay, 'presentation-star-btn"'), 'workMark?']
	] as const;
	for (const [button, v] of buttons) {
		const q = v.replace('?', '\\?');
		assert.doesNotMatch(button, /★|☆/);
		assert.match(button, new RegExp(`<InkuIcon name=\\{${q}\\.starred \\? 'btn-star-filled' : 'btn-star'\\} />`));
		assert.match(button, new RegExp(`aria-label=\\{${q}\\.starred \\? t\\(\\)\\.starOn : t\\(\\)\\.starOff\\}`));
	}
	for (const src of [strip, manager]) assert.doesNotMatch(src, />★</);
	assert.doesNotMatch(overlay, /★/);
	assert.match(buttons[3][0], /disabled=\{!workMark\?\.id\}/);
});

test('the library toolbar\'s six buttons carry their icon before the word, with the tooltips kept and the order tabs left plain', () => {
	const manager = read('./components/HistoryManager.svelte');
	const tabs: [string, string, string][] = [
		['thumbs', 'lib-thumbs', 'historyThumbsTab'],
		['list', 'lib-list', 'historyListTab'],
		['chronological', 'lib-chronological', 'historyChronologicalMode'],
		['lineage', 'btn-lineage-vertical', 'historyLineageMode'],
		['description', 'tab-describe', 'historyDescriptionMode']
	];
	for (const [value, icon, word] of tabs) {
		assert.ok(icon in INKU_ICON_SHAPES, `${icon} is in the table`);
		assert.match(manager, new RegExp(`class:selected=\\{history(?:ManagerTab|DisplayMode) === '${value}'\\} aria-pressed=\\{history(?:ManagerTab|DisplayMode) === '${value}'\\} onclick=\\{[^}]*\\} aria-label=\\{t\\(\\)\\.${word}\\}><InkuIcon name="${icon}" /><span class="bar-(?:mode|word)">\\{t\\(\\)\\.${word}\\}</span></button>`), `${value} -> ${icon}`);
	}
	for (const tip of ['tooltipHistoryThumbsTab', 'tooltipHistoryListTab', 'tooltipHistoryChronological', 'tooltipHistoryLineageGrouped', 'tooltipHistoryDescriptionGrouped']) {
		assert.match(manager, new RegExp(`<Tooltip placement="bottom-right" text=\\{t\\(\\)\\.${tip}\\}>`), tip);
	}
	// The switches are drawn as the 描き方 segments (2026-12-06): every segment button lays its icon beside its word.
	assert.match(manager, /\.library-segments button \{\n\t\tdisplay: inline-flex;\n\t\talign-items: center;\n\t\tjustify-content: center;\n\t\tgap: 5px;/);
	// the description order tabs have no icon: only one of them would have had a shape
	for (const order of ['historyOrderComposition', 'historyOrderModel', 'historyOrderChronological']) {
		assert.match(manager, new RegExp(`\\)\\}>\\{t\\(\\)\\.${order}\\}</button>`), `${order} stays plain`);
	}
	assert.equal((manager.match(/<InkuIcon name="(?:lib-|btn-lineage-vertical|tab-describe)/g) ?? []).length, 5);

	const pack = read('./components/WorkPackImport.svelte');
	assert.ok('lib-import-pack' in INKU_ICON_SHAPES);
	// The icon alone, named for a screen reader and by its tooltip (2026-12-24).
	assert.match(pack, /<Tooltip [^\n]*text=\{t\(\)\.historyWorkPackImport\}>\s*<button [^\n]*aria-label=\{t\(\)\.historyWorkPackImport\}[^\n]*><InkuIcon name="lib-import-pack" \/><\/button>/);
	// its close button takes btn-close (2026-12-07-extra-v4)
	assert.match(pack, /<button type="button" class="ghost-btn has-icon" disabled=\{busy\} onclick=\{[^\n]*\}><InkuIcon name="btn-close" \/>\{t\(\)\.historyWorkPackClose\}<\/button>/);
});

test('the history strip opens and closes by an icon, its aria-label and title kept', () => {
	const strip = read('./components/HistoryStrip.svelte');
	assert.match(strip, /aria-label=\{historyCollapsed \? t\(\)\.historyExpand : t\(\)\.historyCollapse\}\s*title=\{historyCollapsed \? t\(\)\.historyExpand : t\(\)\.historyCollapse\}\s*>\s*<InkuIcon name=\{historyCollapsed \? 'history-expand' : 'history-collapse'\} \/>\s*<\/button>/);
	assert.doesNotMatch(strip, /[⌄⌃]/);
});

// extra-v4 (2026-12-07): the screens' buttons and the canvas tabs. Each word, aria-label and
// tooltip stays; the icon is added in front of the word, or takes the place of a drawn mark.
test('the picture, replay, library and canvas buttons carry their extra-v4 icon in front of the word', () => {
	const places: [string, RegExp][] = [
		['./components/InputPanel.svelte', /class="ghost-btn has-icon image-pick-button"[^\n]*><InkuIcon name="btn-choose-image" \/>\{t\(\)\.imageChooseButton\}<\/button>/],
		['./components/ReplayComparisonModal.svelte', /class="save-child-btn has-icon"[^\n]*>\s*<InkuIcon name="btn-save-child" \/>\{saving \? t\(\)\.replayComparisonSaving : t\(\)\.replayComparisonSaveChild\}/],
		['./components/HistoryManager.svelte', /<button class="ghost-btn has-icon" aria-label=\{t\(\)\.historySelectAll\} onclick=\{selectAllVisible\}><InkuIcon name="btn-select-all" \/><span class="bar-word">\{t\(\)\.historySelectAll\}<\/span><\/button>/],
		['./components/CanvasPanel.svelte', /<button class="rtab" role="tab"[^\n]*><InkuIcon name="tab-work" \/>\{t\(\)\.tabCanvas\}(?:<\/button>|\{#if grab\.open)/],
		['./components/CanvasPanel.svelte', /<button class="rtab lineage-tab" role="tab"[^\n]*><InkuIcon name="btn-lineage-vertical" \/>\{lineageTab\.label\}<\/button>/]
	];
	for (const [file, pattern] of places) assert.match(read(file), pattern, `${file}: ${pattern}`);
	assert.match(read('./components/ReplayComparisonModal.svelte'), /\.save-child-btn\.has-icon \{ display: inline-flex; align-items: center; justify-content: center; gap: 5px; \}/);
	// the tab keeps its height: the icon sits beside the word in the row the padding already gives
	assert.match(read('./components/CanvasPanel.svelte'), /\t\.rtab \{\n\t\tdisplay: flex;\n\t\talign-items: center;\n\t\tgap: 6px;\n\t\tpadding: 9px 16px;/);
});

test('the library and lineage trash buttons draw btn-delete-all in place of their own trash drawing', () => {
	for (const file of ['./components/HistoryManager.svelte', './components/LineagePanel.svelte']) {
		const src = read(file);
		const start = src.indexOf('class="ghost-btn bulk-trash"') >= 0 ? src.indexOf('class="ghost-btn bulk-trash"') : src.indexOf('class="bulk-trash"');
		const button = src.slice(start, src.indexOf('</button>', start));
		assert.match(button, /<InkuIcon name="btn-delete-all" \/>/, file);
		assert.doesNotMatch(button, /<svg/, file);
		assert.match(button, /aria-label=/, file);
		assert.doesNotMatch(src, /\.bulk-trash svg/, file);
	}
});

test('the canvas arrows draw the chevron icons, centred in their round button, and are named', () => {
	const canvas = read('./components/CanvasPanel.svelte');
	assert.match(canvas, /<button class="nav-circle" onclick=\{onGotoNext\}[^\n]*aria-label=\{t\(\)\.tooltipCanvasNavNewer\}><InkuIcon name="nav-chevron-left" \/><\/button>/);
	assert.match(canvas, /<button class="nav-circle" onclick=\{onGotoPrev\}[^\n]*aria-label=\{t\(\)\.tooltipCanvasNavOlder\}><InkuIcon name="nav-chevron-right" \/><\/button>/);
	assert.doesNotMatch(canvas, /nav-circle[^\n]*>[‹›]</);
	assert.match(canvas, /\.nav-circle \{\n\t\twidth: 38px;\n\t\theight: 38px;[\s\S]*?display: flex;\n\t\talign-items: center;\n\t\tjustify-content: center;/);
});

test('the history strip page buttons draw their arrows as icons, and the words no longer carry an arrow', () => {
	const strip = read('./components/HistoryStrip.svelte');
	assert.match(strip, /<button class="ghost-btn has-icon history-nav-btn" onclick=\{onNewerPage\}[^\n]*><InkuIcon name="nav-arrow-left" \/>\{t\(\)\.historyNewerPage\(historyNavSpan\)\}<\/button>/);
	assert.match(strip, /<button class="ghost-btn has-icon history-nav-btn" onclick=\{onOlderPage\}[^\n]*>\{t\(\)\.historyOlderPage\(historyNavSpan\)\}<InkuIcon name="nav-arrow-right" \/><\/button>/);
	assert.equal(ja.historyNewerPage(21), '新しい21件');
	assert.equal(ja.historyOlderPage(21), '古い21件');
	assert.equal(en.historyNewerPage(21), 'Newer 21');
	assert.equal(en.historyOlderPage(21), 'Older 21');
});

// Every close button of the Web draws btn-close: the worded ones in front of the word, the
// × ones in place of the character or the drawn cross, in a button of the same size.
test('every close button draws btn-close, and keeps its name', () => {
	const worded: [string, string][] = [
		['./components/ReplayComparisonModal.svelte', '<button type="button" class="ghost-btn has-icon" onclick={close} disabled={saving}><InkuIcon name="btn-close" />{t().closeLabel}</button>'],
		['./components/ShareModal.svelte', '<button class="action-btn has-icon" type="button" onclick={onClose}><InkuIcon name="btn-close" />{t().closeLabel}</button>'],
		['./components/HistoryManager.svelte', '<button class="ghost-btn has-icon" type="button" onclick={() => clearPreview(true)}><InkuIcon name="btn-close" />{t().closeLabel}</button>'],
		['./components/ProfileModal.svelte', '<button class="ghost-btn has-icon" type="button" onclick={onClose}><InkuIcon name="btn-close" />{t().closeLabel}</button>'],
		['./components/AnimationExportModal.svelte', '<button type="button" class="has-icon" onclick={close} disabled={busy}><InkuIcon name="btn-close" />{t().closeLabel}</button>'],
		['./components/ThirdPartyNoticesDialog.svelte', '<button type="button" class="ghost-btn has-icon" bind:this={closeButton} onclick={onClose}><InkuIcon name="btn-close" />{t().appInfoClose}</button>']
	];
	for (const [file, markup] of worded) assert.ok(read(file).includes(markup), `${file}: ${markup}`);
	const marks: [string, number][] = [
		['./features/settings/ModelAdministrationSettings.svelte', 4],
		['./components/SettingsModal.svelte', 1],
		['./components/ColorCatalogModal.svelte', 1],
		['./components/SaijikiDrawer.svelte', 1],
		['../routes/+page.svelte', 1],
		['./features/canvas/CanvasGenerationInfo.svelte', 1],
		['./components/DdlEditorDialog.svelte', 1],
		['./features/canvas/CanvasRefinementWorkspace.svelte', 1],
		['./components/WorkEditDialog.svelte', 1],
		['./components/ModelCardPicker.svelte', 1],
		['./components/LineagePanel.svelte', 3],
		['./features/canvas/CanvasPresentationOverlay.svelte', 1]
	];
	for (const [file, count] of marks) {
		const src = read(file);
		// a button whose whole content is the icon (arrow functions in its attributes hold a '>')
		const buttons = src.split('<button').slice(1).map((rest) => rest.slice(0, rest.indexOf('</button>'))).filter((button) => /<InkuIcon name="btn-close" \/>\s*$/.test(button) && !/\}>\s*\S[^<]*<InkuIcon/.test(button));
		assert.equal(buttons.length, count, file);
		for (const button of buttons) assert.match(button, /aria-label=\{/, `${file}: ${button}`);
		assert.doesNotMatch(src, /aria-label=\{[^}]*(?:closeLabel|appInfoClose|'閉じる')[^}]*\}[^>]*>(?:×|&times;)<\/button>/, file);
	}
	// one size and look for all but the round ones that float over a picture
	for (const [file] of marks) {
		for (const button of read(file).split('<button').slice(1).map((rest) => rest.slice(0, rest.indexOf('</button>')))) {
			if (/\}>\s*<InkuIcon name="btn-close" \/>\s*$/.test(button)) assert.match(button, /class="(?:close-btn|overview-close-btn|presentation-icon-btn)"/, `${file}: ${button}`);
		}
	}
	// the okugaki dialog's × had no name; it takes the shared one
	assert.match(read('./components/LineagePanel.svelte'), /disabled=\{okugakiGenerating\} aria-label=\{t\(\)\.closeLabel\} onclick=\{\(\) => \(okugakiOpen = false\)\}><InkuIcon name="btn-close" \/><\/button>/);
});

// The delete that cannot be undone has a shape of its own (the author, 2026-12-24), so that it is
// not taken for the move to the trash, nor the other way round.
test('every permanent delete button shows btn-delete-permanent before its word, and every move to the trash btn-delete-all', () => {
	const manager = read('./components/HistoryManager.svelte');
	const buttons = manager.match(/<button class="danger-btn[^"]*"[^\n]*?<\/button>/g) ?? [];
	assert.equal(buttons.length, 3);
	for (const button of buttons) assert.match(button, /^<button class="danger-btn has-icon"[^\n]*><InkuIcon name="btn-delete-permanent" \/>(?:<span class="bar-word">)?\{t\(\)\.historyPermanentDelete\}(?:<\/span>)?<\/button>$/, button);
	assert.match(manager, /\.danger-btn\.has-icon \{ display: inline-flex; align-items: center; justify-content: center; gap: 5px; \}/);
	assert.doesNotMatch(read('./components/LineagePanel.svelte'), /historyPermanentDelete/);
	assert.match(manager, /class="ghost-btn bulk-trash"/);
	const handlers = (name: string) => manager.split('<button').slice(1).map((rest) => rest.slice(0, rest.indexOf('</button>'))).filter((button) => button.includes(`${name}(`));
	assert.equal(handlers('onAskPermanentDelete').length, 3);
	for (const button of handlers('onAskPermanentDelete')) assert.match(button, /name="btn-delete-permanent"/);
	assert.equal(handlers('onAskTrash').length, 3);
	for (const button of handlers('onAskTrash')) assert.match(button, /<InkuIcon name="btn-delete-all" \/>\s*$/);
	assert.notEqual(INKU_ICON_SHAPES['btn-delete-permanent'], INKU_ICON_SHAPES['btn-delete-all']);
});

test('the revision mark is a flag, filled on a marked work, and Refine keeps its own icon', () => {
	const places: [string, string, number][] = [
		['./features/canvas/CanvasArtworkWorkspace.svelte', 'onToggleForRevision(', 1],
		['./components/LineagePanel.svelte', 'onToggleForRevision(', 1],
		['./components/HistoryManager.svelte', 'orRevision(it, event)', 3]
	];
	for (const [file, handler, count] of places) {
		const src = read(file);
		const buttons = src.split('<button').slice(1).map((rest) => rest.slice(0, rest.indexOf('</button>'))).filter((button) => button.includes(handler));
		assert.equal(buttons.length, count, file);
		for (const button of buttons) {
			// The class, the name read aloud and the shape follow the same value.
			const marked = button.match(/class:marked=\{!!([\w.?]+for_revision)\}/)?.[1];
			assert.ok(marked, file);
			assert.ok(button.includes(`<InkuIcon name={${marked} ? 'btn-flag-filled' : 'btn-flag'} />`), file);
			assert.ok(button.includes(`aria-label={${marked} ? t().forRevisionOn : t().forRevisionOff}`), file);
		}
		assert.doesNotMatch(src, /⚑/, file);
	}
	assert.equal(INKU_ICON_SHAPES['btn-flag-filled'], INKU_ICON_SHAPES['btn-flag'].replace(/ \/>$/, ' fill="currentColor" />'));
	// The gem is the Refine action alone, never the mark.
	for (const file of ['./components/HistoryStrip.svelte', './components/HistoryManager.svelte']) assert.doesNotMatch(read(file), /btn-refine/, file);
});

test('the presentation arrows draw the chevron icons and keep their names', () => {
	const overlay = read('./features/canvas/CanvasPresentationOverlay.svelte');
	assert.match(overlay, /onclick=\{onGotoNext\}[^\n]*aria-label=\{t\(\)\.tooltipCanvasNavNewer\}>\s*<InkuIcon name="nav-chevron-left" \/>\s*<\/button>/);
	assert.match(overlay, /onclick=\{onGotoPrev\}[^\n]*aria-label=\{t\(\)\.tooltipCanvasNavOlder\}>\s*<InkuIcon name="nav-chevron-right" \/>\s*<\/button>/);
	assert.doesNotMatch(overlay, /[‹›]/);
});

test('the library page buttons take the history strip\'s arrows, and their words lose the arrow characters', () => {
	const manager = read('./components/HistoryManager.svelte');
	for (const word of ['historyNewer', 'historyOlder']) assert.equal((manager.match(new RegExp(`history-nav-btn" aria-label=\\{t\\(\\)\\.${word}\\}`, 'g')) ?? []).length, 2, 'named when the word is hidden');
	assert.equal((manager.match(/<button class="ghost-btn has-icon history-nav-btn"[^\n]*><InkuIcon name="nav-arrow-left" \/><span class="bar-word">\{t\(\)\.historyNewer\}<\/span><\/button>/g) ?? []).length, 2);
	assert.equal((manager.match(/<button class="ghost-btn has-icon history-nav-btn"[^\n]*><span class="bar-word">\{t\(\)\.historyOlder\}<\/span><InkuIcon name="nav-arrow-right" \/><\/button>/g) ?? []).length, 2);
	assert.doesNotMatch(manager, /class="ghost-btn history-nav-btn"/);
	for (const pack of [ja, en]) for (const word of [pack.historyNewer, pack.historyOlder]) assert.doesNotMatch(word, /[←→]/);
});
