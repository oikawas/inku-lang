import { readFile, writeFile } from 'node:fs/promises';
import { stripTypeScriptTypes } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const resources = path.join(root, 'apple/Sources/InkuUI/Resources');
const args = process.argv.slice(2);
if (args.length && (args.length !== 2 || args[0] !== '--source-root')) throw new Error('usage: export-web-reference.mjs [--source-root PRODUCT]');
const sourceRoot = args.length ? path.resolve(args[1]) : root;
const sourceDigests = {};
async function sourceFile(name) {
  const data = await readFile(path.join(sourceRoot, name));
  sourceDigests[name] = createHash('sha256').update(data).digest('hex');
  return data.toString('utf8');
}

const PROCESS_WARNING_KINDS = ['process_scrape_residue_small', 'process_reserve_unused', 'process_reserve_covers', 'process_dropped_on_arc_pair', 'process_reserve_too_complex', 'process_scrape_kept', 'process_reserve_kept'];
const SCORE_WARNING_KINDS = ['newer_score_version', 'unsupported_score_version', 'score_version_mismatch'];
const RENDER_NOTICE_KINDS = ['newer_score_version', 'unsupported_score_version'];

function script(source) {
  return stripTypeScriptTypes(source, { mode: 'strip' })
    .replace(/^import\s[^;]*;\s*$/gm, '')
    .replace(/^export\s+/gm, '');
}

async function copyFor(language) {
  const source = await sourceFile(`web/src/lib/i18n/${language}.ts`);
  const context = vm.createContext({});
  // Only the versioned locale object is evaluated; no app runtime is imported.
  vm.runInContext(`${script(source)}\nglobalThis.pack = ${language};`, context, { timeout: 5000 });
  const pack = context.pack;
  const texts = Object.fromEntries(Object.entries(pack).filter(([key, value]) =>
    typeof value === 'string'));
  // Export the keyed diagnostic vocabularies, including every key in Web, rather than the unknown-key fallback.
  for (const [functionName, argument, prefix] of [
    ['pipelineDiagnosticReason', 'reason', 'diagnosticReason.'],
    ['pipelineDiagnosticPart', 'kind', 'diagnosticPart.'],
    ['placeRefused', 'reason', 'placeRefused.'],
    ['renderRefusalReason', 'code', 'renderRefusalReason.'],
    ['grabNotice', 'kind', 'grabNotice.'],
  ]) {
    const pattern = new RegExp(`${functionName}:\\s*\\(${argument}\\)\\s*=>\\s*\\((\\{[\\s\\S]*?\\})\\s*\\)?\\[${argument}\\]`);
    const matched = script(source).match(pattern);
    if (!matched) throw new Error(`diagnostic vocabulary missing: ${functionName}`);
    const vocabulary = vm.runInContext(`(${matched[1]})`, context, { timeout: 5000 });
    for (const key of Object.keys(vocabulary)) texts[prefix + key] = pack[functionName](key);
  }
  // The reasons a description is held return four texts each: `descriptionHeldBy.<by>.<mark|reason|note|fork>`.
  const heldBy = (await sourceFile('web/src/lib/i18n/types.ts')).match(/descriptionHeldBy: \(by: ([^)]*)\)/)?.[1].match(/'[^']+'/g);
  if (!heldBy) throw new Error('descriptionHeldBy reasons missing');
  for (const by of heldBy.map((quoted) => quoted.slice(1, -1))) {
    for (const [part, text] of Object.entries(pack.descriptionHeldBy(by))) texts[`descriptionHeldBy.${by}.${part}`] = text;
  }
  for (const reason of ['plugin_not_installed', 'plugin_disabled', 'plugin_name_mismatch', 'plugin_version_mismatch', 'plugin_count_out_of_range']) {
    texts['diagnosticPlugin.' + reason] = pack.pipelinePluginDiagnostic(reason, '%@', null);
    if (reason === 'plugin_name_mismatch') texts['diagnosticPlugin.suggestion'] = pack.pipelinePluginDiagnostic(reason, '%@', '%@');
  }
  texts['diagnosticWarning.invalid_color'] = pack.pipelineRenderWarning('invalid_color', '%@');
  texts['diagnosticWarning.other'] = pack.pipelineRenderWarning('%@', null);
  for (const kind of PROCESS_WARNING_KINDS) texts['diagnosticWarning.' + kind] = pack.pipelineRenderWarning(kind, null);
  for (const kind of SCORE_WARNING_KINDS) texts['diagnosticWarning.' + kind] = pack.pipelineRenderWarning(kind, '%@');
  for (const kind of RENDER_NOTICE_KINDS) texts['diagnosticNotice.' + kind] = pack.pipelineRenderNotice(kind);
  texts['diagnosticOmitted.noIndex'] = pack.pipelineDiagnosticOmitted('%@', null);
  for (const move of ['omit', 'simplify', 'place', 'break', 'repeat', 'merge']) texts['chunkMove.' + move] = pack.aiRefineChunkMoveName(move);
  const dynamicTexts = {};
  const dynamicKeys = [];
  for (const [key, value] of Object.entries(pack)) {
    if (typeof value !== 'function') continue;
    dynamicKeys.push(key);
    try {
      const template = value(...Array(value.length).fill('%@'));
      if (typeof template === 'string' && !/NaN|undefined/.test(template)) dynamicTexts[key] = template;
    } catch { /* The manifest retains non-scalar functions for consumer review. */ }
  }
  // A string placeholder always reads as the plural. `<key>.one` keeps the singular where it differs, from
  // the argument that counts: the only one, or the one named here.
  const counted = { batchResumeKnown: 1, runFinishedComposition: 0 };
  for (const key of Object.keys(dynamicTexts)) {
    const value = pack[key];
    if (value.length !== 1 && !(key in counted)) continue;
    const reads = (count) => {
      const args = Array(value.length).fill('%@');
      args[counted[key] ?? 0] = count;
      let text;
      try { text = value(...args); } catch { return null; }
      return typeof text === 'string' && text.split(String(count)).length === 2 ? text.replace(String(count), '%@') : null;
    };
    const singular = reads(1);
    if (singular && singular !== reads(2)) dynamicTexts[key + '.one'] = singular;
  }
  // A moved thing without a name.
  dynamicTexts['grabMoved.unnamed'] = pack.grabMoved('');
  dynamicTexts['grabMovedTo.unnamed'] = pack.grabMovedTo('', '%@');
  // Lists of names: the sentence around one name, and what joins the names.
  for (const key of ['leaveWritingUndrawn', 'leaveWritingMessage']) {
    dynamicTexts[key] = pack[key](['%@']);
    const [before, after] = dynamicTexts[key].split('%@');
    texts[key + '.separator'] = pack[key](['%@', '%@']).slice(before.length + 2, after.length ? -after.length - 2 : -2);
  }
  for (const reason of ['stage1_failed', 'hole_completion_failed', 'description_ddl_failed', 'description_ddl_undrawable',
    'hole_completion_context_limit', 'patch_declined', 'hole_request_unavailable', 'compiler_diagnostics',
    'host_commit_failed', 'compiler_boundary_failed']) {
    const prefix = language === 'ja' ? '理由: ' : 'Reason: ';
    const value = pack.pipelineAttentionReason(reason);
    if (!value.startsWith(prefix) || value === prefix + reason) throw new Error(`pipelineAttentionReason missing: ${language} ${reason}`);
    texts['attentionReason.' + reason] = value.slice(prefix.length);
  }
  for (const [key, reason] of Object.entries({ descriptionDdlFailed: 'description_ddl_failed', descriptionDdlUndrawable: 'description_ddl_undrawable' })) {
    const prefix = language === 'ja' ? '理由: ' : 'Reason: ';
    const value = pack.pipelineAttentionReason(reason);
    if (!value.startsWith(prefix)) throw new Error(`pipelineAttentionReason prefix changed: ${language}`);
    texts[key] = value.slice(prefix.length);
  }
  texts.limitWeightFormat = pack.settingsRenderLimitsWeight('%@', '%@');
  // Lists read by position (composition-form.ts pairs COMPOSITION_FORMS with them): `<key>.<index>`.
  for (const key of ['compositionFormNames', 'compositionFormDescriptions']) {
    const list = pack[key];
    if (!Array.isArray(list) || !list.every((item) => typeof item === 'string')) throw new Error(`string list missing: ${language} ${key}`);
    list.forEach((item, index) => { texts[`${key}.${index}`] = item; });
  }
  return {
    texts,
    dynamicTexts,
    dynamicKeys,
    vocabulary: pack.appInfoVocabRows,
    limitLabels: pack.settingsRenderLimitLabels,
    limitHints: pack.settingsRenderLimitHints,
    limitGroups: pack.settingsRenderLimitGroups,
    limitGroupSummaries: pack.settingsRenderLimitGroupSummaries ?? {},
    limitGroupTooltips: pack.settingsRenderLimitGroupTooltips,
    limitUnits: pack.settingsRenderLimitUnits ?? {},
  };
}

const canvasSource = await sourceFile('web/src/lib/plugins/system/canvas-aspect/index.ts');
const metadata = canvasSource.match(/^const DISPLAY_METADATA[^=]*= \{[\s\S]*?^\};/m)?.[0];
if (!metadata) throw new Error('canvas_display_metadata_unavailable');
const canvasContext = vm.createContext({});
vm.runInContext(`${script(metadata)}\nglobalThis.metadata = DISPLAY_METADATA;`, canvasContext, { timeout: 5000 });

const page = await sourceFile('web/src/routes/+page.svelte');
const preview = page.match(/^\tfunction saijikiPreview\([\s\S]*?^\t\}/m)?.[0];
if (!preview) throw new Error('saijiki_preview_unavailable');
const surface = await sourceFile('web/src/lib/saijiki-surface.ts');
const languageSource = await sourceFile('web/src/lib/instructionLang.ts');
const generatedPreviews = JSON.parse(await sourceFile('core/crates/inku-app-logic/data/saijiki-previews.generated.json'));
const vocabulary = JSON.parse(await readFile(path.join(resources, 'saijiki.json'), 'utf8'));
const previewContext = vm.createContext({ uiLanguage: 'ja', saijikiPreviewEntry: (word) => generatedPreviews[word] });
vm.runInContext(script(languageSource) + '\n' + script(surface) + '\n' +
  'function getLang() { return globalThis.uiLanguage; }\n' + script(preview) +
  '\nglobalThis.previewFor = saijikiPreview;', previewContext, { timeout: 5000 });

const saijikiPreviews = {};
for (const category of vocabulary.categories) {
  for (const word of category.words.filter(item => item.display)) {
    previewContext.uiLanguage = 'ja';
    const japanese = previewContext.previewFor(category.key, word.surface_ja, word.surface_ja, 'ja');
    previewContext.uiLanguage = 'en';
    const english = previewContext.previewFor(category.key, word.surface_ja, word.surface_en ?? word.surface_ja, 'en');
    saijikiPreviews[`${category.key}:${word.surface_ja}`] = {
      svg: japanese.svg, effectJa: word.description?.ja ?? japanese.effect, effectEn: word.description?.en ?? english.effect,
      exampleJa: japanese.example, exampleEn: english.example,
    };
  }
}
for (const word of vocabulary.relations) {
  if (!generatedPreviews[word.surface_ja]) continue;
  previewContext.uiLanguage = 'ja';
  const japanese = previewContext.previewFor('aida', word.surface_ja, word.surface_ja, 'ja');
  previewContext.uiLanguage = 'en';
  const english = previewContext.previewFor('aida', word.surface_ja, word.surface_en ?? word.surface_ja, 'en');
  saijikiPreviews[`aida:${word.surface_ja}`] = {
    svg: japanese.svg, effectJa: word.description?.ja ?? japanese.effect, effectEn: word.description?.en ?? english.effect,
    exampleJa: japanese.example, exampleEn: english.example,
  };
}

const figuresSource = await sourceFile('web/src/lib/features/composition-record/figures.ts');
const figuresContext = vm.createContext({});
vm.runInContext(`${script(figuresSource)}\nglobalThis.figures = FIGURES;`, figuresContext, { timeout: 5000 });
if (Object.keys(figuresContext.figures).length !== 26) throw new Error('composition_figures_count_changed');
await writeFile(path.join(resources, 'composition-figures.json'), JSON.stringify(figuresContext.figures, null, 2) + '\n');

const reference = {
  schema: 'inku.apple-ui-reference.v1',
  version: (await sourceFile('web/APP_VERSION')).trim(),
  build: (await sourceFile('web/BUILD_NUMBER')).trim(),
  buildDate: new Date().toISOString(),
  versions: {
    ddlSpec: (await sourceFile('server/src/inku_server/layer_versions.py'))
      .match(/^DDL_VERSION = "([^"]+)"/m)?.[1],
    ddlEngine: (await sourceFile('server/src/inku_server/layer_versions.py'))
      .match(/^DDL_ENGINE_VERSION = "([^"]+)"/m)?.[1],
    renderEngine: (await sourceFile('core/crates/inku-render/src/lib.rs'))
      .match(/pub const RENDER_ENGINE_VERSION: &str = "([^"]+)"/)?.[1],
  },
  canvasMetadata: canvasContext.metadata,
  copy: { ja: await copyFor('ja'), en: await copyFor('en') },
  saijikiPreviews,
};
if (Object.values(reference.versions).some(value => !value)) throw new Error('product_layer_versions_unavailable');
reference.source = {
  commit: execFileSync('git', ['-C', sourceRoot, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim(),
  files: sourceDigests,
  tooltipKeys: Object.keys(reference.copy.ja.texts).filter(key => /^tooltips?/.test(key)).sort(),
};
await writeFile(path.join(resources, 'ui-reference.json'), JSON.stringify(reference, null, 2) + '\n');
console.log(`Generated Web reference copy, canvas metadata and ${Object.keys(saijikiPreviews).length} Saijiki previews.`);
