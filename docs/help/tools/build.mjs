#!/usr/bin/env node
// Builds the user help (docs/help) into static HTML with the Node standard library only.
//
//   node docs/help/tools/build.mjs --out <dir>
//
// Inputs, all under docs/help/:
//   src/pages.yml                 which sections each page shows, in order (a small YAML subset)
//   src/<shared|web|...>/<lang>/  one Markdown file per section (a small Markdown subset)
//   src/help.css                  the one stylesheet every page shares
//   src/help.js                   the one small script every page loads (defer, no dependencies)
//   captures/captures.json        the ledger of screen captures (empty until the screens are shot)
//   web/src/lib/icons/inkuIconShapes.ts   the inku logo (rail-logo-inku), read as the app draws it
//   the app's screen words: web/src/lib/i18n, android/.../strings.xml, apple/.../*.strings,
//   apple/Sources/InkuUI/Resources/ui-reference.json and apple/Sources/InkuUI/ServerTips.swift
//
// Body text names a screen word by its i18n key, {{ui:web:<key>}}, and the build writes the word
// the app shows in that language as a framed chip, <span class="ui">; a key that is missing, or
// whose value is not a plain string, stops the build, and so does a chip written inside 「」 or
// ** (the chip is the mark; a second mark around it is not written). {{ui:"<words>"}} is the same
// chip with the words written out: for a screen word no Web i18n key holds (a page that core
// serves, a provider's name, the seal on a card) and for the platform-neutral shared/ sections.
// {{ui:apple:<key>}} is read the way the Apple app reads its words: a .strings key (the app's
// Japanese sentence), or a Web i18n key the app shows from ui-reference.json through webCopy
// (apple/Sources/InkuUI/ServerTips.swift). {{capture:<screen>}} on a line of its own becomes the screen's picture when the
// ledger has it, and nothing when it does not. The picture is a link to #<screen>, an overlay that
// help.css shows with :target over a dark backdrop at the picture's own size; the backdrop and the
// close button link back to the picture, and the browser's Back closes it too; the ledger's alt is
// also the caption under the picture. help.js only marks the section being read in the contents and
// opens the contents behind ☰ on a narrow screen; without it every page and its contents still read.
// Anything outside the supported Markdown stops the build rather than being drawn wrongly.
//
// Output: <out>/index.html, <out>/<lang>/<page>.html, <out>/help.css, <out>/help.js, <out>/captures/...
// The output directory is cleared only when it holds the marker this script writes.

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const HELP_DIR = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const REPO_ROOT = path.resolve(HELP_DIR, '..', '..');
export const LANGS = ['ja', 'en'];
const MARKER = '.inku-help-build';

export class HelpError extends Error {
	constructor(message) {
		super(message);
		this.name = 'HelpError';
	}
}

function fail(where, message) {
	throw new HelpError(`${where}: ${message}`);
}

const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

// ── pages.yml: block mappings, block sequences, plain or quoted scalars, # comments ──────────

function stripYamlComment(line) {
	let quote = null;
	for (let i = 0; i < line.length; i++) {
		const c = line[i];
		if (quote) {
			if (c === '\\' && quote === '"') i++;
			else if (c === quote) quote = null;
		} else if (c === '"' || c === "'") quote = c;
		else if (c === '#' && (i === 0 || /\s/.test(line[i - 1]))) return line.slice(0, i);
	}
	return line;
}

function yamlScalar(raw, where) {
	const v = raw.trim();
	if (v.startsWith('"')) {
		if (!/^"(?:[^"\\]|\\.)*"$/.test(v)) fail(where, `unclosed or trailing text after a quoted string: ${v}`);
		return JSON.parse(v);
	}
	if (v.startsWith("'")) {
		if (!/^'(?:[^']|'')*'$/.test(v)) fail(where, `unclosed or trailing text after a quoted string: ${v}`);
		return v.slice(1, -1).replace(/''/g, "'");
	}
	if (/^[[{&*!|>%@`]/.test(v)) fail(where, `flow collections, anchors, tags and block scalars are not supported: ${v}`);
	if (/:\s/.test(v) || v.endsWith(':')) fail(where, `a plain value may not contain ": " (quote it): ${v}`);
	return v;
}

export function parseYamlSubset(text, where = 'pages.yml') {
	const lines = [];
	text.split('\n').forEach((raw, index) => {
		const line = raw.replace(/\r$/, '');
		const lead = line.match(/^[ \t]*/)[0];
		if (lead.includes('\t')) fail(`${where}:${index + 1}`, 'indent with spaces, not tabs');
		const content = stripYamlComment(line);
		if (!content.trim()) return;
		if (content.trim() === '---' || content.trim() === '...') fail(`${where}:${index + 1}`, 'document markers are not supported');
		lines.push({ indent: lead.length, text: content.trim(), n: index + 1 });
	});
	let pos = 0;
	const isEntry = (s) => /^[A-Za-z0-9_-]+:(\s|$)/.test(s);
	const isItem = (s) => s === '-' || s.startsWith('- ');

	function block(indent) {
		return isItem(lines[pos].text) ? sequence(indent) : mapping(indent);
	}
	function sequence(indent) {
		const out = [];
		while (pos < lines.length && lines[pos].indent === indent && isItem(lines[pos].text)) {
			const line = lines[pos];
			const rest = line.text.slice(1).trim();
			if (!rest) fail(`${where}:${line.n}`, 'an empty "-" item is not supported; write the item on the same line');
			if (isEntry(rest)) {
				lines[pos] = { indent: indent + 2, text: rest, n: line.n };
				out.push(mapping(indent + 2));
			} else {
				pos++;
				out.push(yamlScalar(rest, `${where}:${line.n}`));
			}
		}
		if (pos < lines.length && lines[pos].indent > indent) fail(`${where}:${lines[pos].n}`, 'unexpected indentation');
		return out;
	}
	function mapping(indent) {
		const out = {};
		while (pos < lines.length && lines[pos].indent === indent) {
			const line = lines[pos];
			const m = line.text.match(/^([A-Za-z0-9_-]+):(?:\s+(.*))?$/);
			if (!m) fail(`${where}:${line.n}`, `expected "key: value": ${line.text}`);
			if (Object.hasOwn(out, m[1])) fail(`${where}:${line.n}`, `${m[1]} appears twice`);
			pos++;
			if (m[2] !== undefined && m[2] !== '') {
				out[m[1]] = yamlScalar(m[2], `${where}:${line.n}`);
			} else {
				if (pos >= lines.length || lines[pos].indent <= indent) fail(`${where}:${line.n}`, `${m[1]} has no value (indent its block under it)`);
				out[m[1]] = block(lines[pos].indent);
			}
		}
		if (pos < lines.length && lines[pos].indent > indent) fail(`${where}:${lines[pos].n}`, 'unexpected indentation');
		return out;
	}
	if (!lines.length) fail(where, 'empty');
	if (lines[0].indent !== 0) fail(`${where}:${lines[0].n}`, 'the top level must not be indented');
	const doc = block(0);
	if (pos < lines.length) fail(`${where}:${lines[pos].n}`, 'unexpected text after the document');
	return doc;
}

// ── the screen words: Web i18n, Android strings.xml, Apple .strings ─────────────────────────

function unescapeJs(body, where) {
	return body.replace(/\\(u\{[0-9a-fA-F]+\}|u[0-9a-fA-F]{4}|x[0-9a-fA-F]{2}|[\s\S])/g, (_, e) => {
		if (e.startsWith('u{')) return String.fromCodePoint(parseInt(e.slice(2, -1), 16));
		if (e.length === 5 && e[0] === 'u') return String.fromCharCode(parseInt(e.slice(1), 16));
		if (e.length === 3 && e[0] === 'x') return String.fromCharCode(parseInt(e.slice(1), 16));
		if (e === 'n') return '\n';
		if (e === 't') return '\t';
		if (e === 'r') return '\r';
		if (e === '\n') fail(where, 'a line continuation inside a string is not supported');
		return e;
	});
}

/** The top-level `key: value` lines of web/src/lib/i18n/<lang>.ts. A value is usable only when it
 *  is one plain string literal on its line; functions, nested objects and templates with ${...}
 *  are recorded with the reason they cannot be used. */
export function parseWebPack(text, where) {
	const pack = new Map();
	text.split('\n').forEach((line, index) => {
		const m = line.match(/^\t([A-Za-z_$][\w$]*):\s*(.*)$/);
		if (!m) return;
		const at = `${where}:${index + 1}`;
		const value = m[2];
		const q = value[0];
		if (q === "'" || q === '"' || q === '`') {
			let i = 1;
			while (i < value.length && value[i] !== q) i += value[i] === '\\' ? 2 : 1;
			if (i >= value.length) {
				pack.set(m[1], { error: 'the string does not end on its line' });
				return;
			}
			const rest = value.slice(i + 1);
			if (!/^\s*,?\s*(\/\/.*)?$/.test(rest)) {
				pack.set(m[1], { error: 'the value is not one plain string' });
				return;
			}
			const body = value.slice(1, i);
			if (q === '`' && body.includes('${')) {
				pack.set(m[1], { error: 'the value is a template with arguments' });
				return;
			}
			pack.set(m[1], { value: unescapeJs(body, at) });
		} else if (/^\(|^[A-Za-z_$][\w$]*\s*=>|^function\b|^async\b/.test(value)) {
			pack.set(m[1], { error: 'the value is a function (it takes arguments)' });
		} else if (value.startsWith('{') || value.startsWith('[')) {
			pack.set(m[1], { error: 'the value is a nested object' });
		} else {
			pack.set(m[1], { error: 'the value is not a string literal' });
		}
	});
	return pack;
}

function decodeXmlText(s) {
	return s
		.replace(/&lt;/g, '<')
		.replace(/&gt;/g, '>')
		.replace(/&quot;/g, '"')
		.replace(/&apos;/g, "'")
		.replace(/&#x([0-9a-fA-F]+);/g, (_, h) => String.fromCodePoint(parseInt(h, 16)))
		.replace(/&#([0-9]+);/g, (_, d) => String.fromCodePoint(parseInt(d, 10)))
		.replace(/&amp;/g, '&');
}

/** android/app/src/main/res/values{,-ja}/strings.xml */
export function parseAndroidStrings(text) {
	const out = new Map();
	for (const m of text.matchAll(/<string\s+name="([^"]+)"([^>]*)>([\s\S]*?)<\/string>/g)) {
		const translatable = !/translatable\s*=\s*"false"/.test(m[2]);
		let raw = m[3];
		if (/</.test(raw)) {
			out.set(m[1], { translatable, error: 'the value holds markup' });
			continue;
		}
		raw = decodeXmlText(raw.trim());
		if (raw.startsWith('"') && raw.endsWith('"') && raw.length >= 2) raw = raw.slice(1, -1);
		const value = raw.replace(/\\([\s\S])/g, (_, c) => (c === 'n' ? '\n' : c === 't' ? '\t' : c));
		if (/%(\d+\$)?[-#+ 0,(]*\d*(\.\d+)?[sdfxc]/.test(value)) out.set(m[1], { translatable, error: 'the value takes arguments' });
		else out.set(m[1], { translatable, value });
	}
	return out;
}

/** Apple .strings: "key" = "value"; with C comments */
export function parseAppleStrings(text) {
	const out = new Map();
	const body = text.replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '');
	const unescape = (s) =>
		s.replace(/\\(U[0-9a-fA-F]{4}|u[0-9a-fA-F]{4}|[\s\S])/g, (_, e) =>
			e.length === 5 ? String.fromCharCode(parseInt(e.slice(1), 16)) : e === 'n' ? '\n' : e === 't' ? '\t' : e
		);
	for (const m of body.matchAll(/"((?:[^"\\]|\\.)*)"\s*=\s*"((?:[^"\\]|\\.)*)"\s*;/g)) {
		const key = unescape(m[1]);
		const value = unescape(m[2]);
		if (/%(\d+\$)?(@|l{0,2}[duxf]|s)/.test(value)) out.set(key, { error: 'the value takes arguments' });
		else out.set(key, { value });
	}
	return out;
}

export const APPLE_REFERENCE = 'apple/Sources/InkuUI/Resources/ui-reference.json';
export const APPLE_SERVER_TIPS = 'apple/Sources/InkuUI/ServerTips.swift';

/** The string literals of `static let <name>: <type> = [ ... ]` in a Swift file: a Set or Array of
 *  strings, or a [String: String] dictionary read as [key, value] pairs. Anything else in the
 *  literal stops the build, so a change in its form is not read wrongly. */
export function readSwiftStringCollection(text, name, where) {
	const m = text.match(new RegExp(`static let ${name}: ([^=\\n]+)= \\[`));
	if (!m) fail(where, `${name} is not found as "static let ${name}: ... = [" (the help build reads it to show the words the app shows)`);
	const isDictionary = /^\[\s*String\s*:\s*String\s*\]\s*$/.test(m[1]);
	const items = [];
	let colons = 0;
	let i = m.index + m[0].length;
	while (i < text.length) {
		const c = text[i];
		if (c === '"') {
			let j = i + 1;
			while (j < text.length && text[j] !== '"' && text[j] !== '\n') j += text[j] === '\\' ? 2 : 1;
			if (text[j] !== '"') fail(where, `${name}: a string does not end on its line`);
			const literal = text.slice(i, j + 1);
			if (/\\[^"\\nt]/.test(literal)) fail(where, `${name}: the escape in ${literal} is not read by the help build`);
			items.push(JSON.parse(literal));
			i = j + 1;
		} else if (c === ']') {
			if (!isDictionary) return items;
			if (items.length % 2 || colons !== items.length / 2) fail(where, `${name}: expected "key": "value" pairs`);
			const pairs = [];
			for (let k = 0; k < items.length; k += 2) pairs.push([items[k], items[k + 1]]);
			return pairs;
		} else if (c === ':' && isDictionary) {
			colons++;
			i++;
		} else if (c === ',' || /\s/.test(c)) i++;
		else if (text.startsWith('//', i)) i = text.indexOf('\n', i) < 0 ? text.length : text.indexOf('\n', i);
		else fail(where, `${name}: holds something other than string literals (${JSON.stringify(text.slice(i, i + 20))})`);
	}
	fail(where, `${name}: the literal does not end`);
}

const graphemes = (() => {
	const segmenter = new Intl.Segmenter('und', { granularity: 'grapheme' });
	return (s) => [...segmenter.segment(s)].length;
})();

/**
 * What the Apple app shows for its Web copy, read the way the app reads it (ServerTips.swift):
 * `webCopy(key, fallback)` shows `ServerTips.text(key)`, which is nil for `excludedKeys`, the
 * native sentence for `adaptedKeys` and otherwise ui-reference.json's `copy.<lang>.texts[key]`.
 * In English, `InkuLocalization.string` shows `ServerTips.localizedCopy` (the Web's English for a
 * Japanese sentence the Web copy holds once) before the .strings value.
 */
export function makeAppleWebCopy(referenceText, serverTipsText) {
	let reference;
	try {
		reference = JSON.parse(referenceText);
	} catch (error) {
		fail(APPLE_REFERENCE, error.message);
	}
	const copy = reference?.copy;
	if (!copy?.ja?.texts || !copy?.en?.texts) fail(APPLE_REFERENCE, 'expected copy.ja.texts and copy.en.texts');
	const excluded = new Set(readSwiftStringCollection(serverTipsText, 'excludedKeys', APPLE_SERVER_TIPS));
	const adapted = new Map(readSwiftStringCollection(serverTipsText, 'adaptedKeys', APPLE_SERVER_TIPS));
	const sharedLabels = new Set(readSwiftStringCollection(serverTipsText, 'sharedLabels', APPLE_SERVER_TIPS));
	// ServerTips.englishCopy
	const japanese = copy.ja.texts;
	const english = copy.en.texts;
	const groups = new Map();
	for (const [key, value] of Object.entries(japanese)) {
		if (excluded.has(key) || adapted.has(key) || !value) continue;
		if (graphemes(value) < 8 && !sharedLabels.has(value)) continue;
		if (!groups.has(value)) groups.set(value, []);
		groups.get(value).push(key);
	}
	const englishCopy = new Map();
	for (const [value, keys] of groups) {
		const values = new Set(keys.filter((k) => Object.hasOwn(english, k)).map((k) => english[k]));
		if (values.size === 1) englishCopy.set(value, [...values][0]);
	}
	const localized = (lang) => copy[lang] ?? copy.ja;
	return {
		/** Whether the key names Web copy (a plain text, or a text that takes arguments). */
		has: (key) => Object.hasOwn(japanese, key) || Object.hasOwn(copy.ja.dynamicTexts ?? {}, key) || (copy.ja.dynamicKeys ?? []).includes(key),
		/** { value } or { error }, or { adapted: <the native sentence to look up in .strings> }. */
		text(key, lang) {
			const c = localized(lang);
			if (excluded.has(key)) return { error: `the app shows its own words for it (excludedKeys in ${APPLE_SERVER_TIPS}); name its .strings key instead` };
			if (adapted.has(key)) return { adapted: adapted.get(key) };
			if (Object.hasOwn(c.texts, key)) {
				if (/%(\d+\$)?(@|l{0,2}[duxf]|s)/.test(c.texts[key])) return { error: 'the value takes arguments' };
				return { value: c.texts[key] };
			}
			if (Object.hasOwn(c.dynamicTexts ?? {}, key) || (c.dynamicKeys ?? []).includes(key)) return { error: 'the value takes arguments (a function in the Web copy)' };
			return null;
		},
		/** ServerTips.localizedCopy: the English the app shows for a Japanese sentence, when it has one. */
		englishFor: (sentence) => englishCopy.get(sentence)
	};
}

export function makeUiResolver(root = REPO_ROOT) {
	const cache = new Map();
	const once = (name, load) => {
		if (!cache.has(name)) cache.set(name, load());
		return cache.get(name);
	};
	const readRel = (rel) => {
		const file = path.join(root, rel);
		if (!fs.existsSync(file)) throw new HelpError(`${rel}: not found (the help build reads the app's screen words from it)`);
		return fs.readFileSync(file, 'utf8');
	};
	const sources = {
		web(lang) {
			const rel = `web/src/lib/i18n/${lang}.ts`;
			return { name: rel, table: once(rel, () => parseWebPack(readRel(rel), rel)) };
		},
		android(lang) {
			const rel = `android/app/src/main/res/${lang === 'en' ? 'values' : `values-${lang}`}/strings.xml`;
			const base = 'android/app/src/main/res/values/strings.xml';
			return {
				name: rel,
				table: once(rel, () => parseAndroidStrings(readRel(rel))),
				fallback: lang === 'en' ? null : once(base, () => parseAndroidStrings(readRel(base)))
			};
		},
		apple(lang) {
			const dirs = [`apple/Sources/InkuUI/Resources/Localization/${lang}.lproj`, `apple/Resources/iOS/Localization/${lang}.lproj`];
			return {
				name: dirs.join(' and '),
				tables: once(`apple:${lang}`, () =>
					dirs.flatMap((dir) => {
						const abs = path.join(root, dir);
						if (!fs.existsSync(abs)) throw new HelpError(`${dir}: not found (the help build reads the app's screen words from it)`);
						return fs
							.readdirSync(abs)
							.filter((f) => f.endsWith('.strings'))
							.sort()
							.map((f) => ({ name: `${dir}/${f}`, table: parseAppleStrings(fs.readFileSync(path.join(abs, f), 'utf8')) }));
					})
				),
				webCopy: once(APPLE_REFERENCE, () => makeAppleWebCopy(readRel(APPLE_REFERENCE), readRel(APPLE_SERVER_TIPS)))
			};
		}
	};
	/** A .strings key (the app's Japanese sentence) as the app shows it in `lang`. */
	const appleStrings = (s, key, lang, where) => {
		const found = s.tables.filter((t) => t.table.has(key));
		const values = new Set(found.map((t) => JSON.stringify(t.table.get(key))));
		if (values.size > 1) fail(where, `{{ui:apple:${key}}} has different values in ${found.map((t) => t.name).join(', ')}`);
		const hit = found[0]?.table.get(key);
		const shared = lang === 'en' ? s.webCopy.englishFor(key) : undefined;
		return shared !== undefined ? { value: shared } : hit;
	};
	return function resolve(platform, key, lang, where) {
		const source = sources[platform];
		if (!source) fail(where, `unknown platform "${platform}" in {{ui:...}} (web, android or apple)`);
		const s = source(lang);
		let hit;
		if (platform === 'apple') {
			// A key is either a .strings key (a Japanese sentence) or a Web i18n key the app reads from
			// ui-reference.json with webCopy("key", ...); a key that is both would be ambiguous.
			const inStrings = sources.apple('ja').tables.some((t) => t.table.has(key)) || s.tables.some((t) => t.table.has(key));
			if (inStrings && s.webCopy.has(key)) fail(where, `{{ui:apple:${key}}} is both a .strings key and a Web copy key in ${APPLE_REFERENCE}`);
			if (inStrings) hit = appleStrings(s, key, lang, where);
			else {
				hit = s.webCopy.text(key, lang);
				if (hit?.error) fail(where, `{{ui:apple:${key}}} in ${APPLE_REFERENCE} cannot be used: ${hit.error}`);
				if (hit?.adapted !== undefined) {
					const native = appleStrings(s, hit.adapted, lang, where);
					// InkuLocalization.string falls back to the sentence itself.
					hit = native ?? { value: hit.adapted };
				}
			}
			if (!hit) fail(where, `{{ui:apple:${key}}} is not in ${s.name} or ${APPLE_REFERENCE}`);
		} else {
			hit = s.table.get(key);
			if (!hit && s.fallback?.get(key)?.translatable === false) hit = s.fallback.get(key);
		}
		if (!hit) fail(where, `{{ui:${platform}:${key}}} is not in ${s.name}`);
		if (hit.error) fail(where, `{{ui:${platform}:${key}}} in ${s.name} cannot be used: ${hit.error}`);
		return hit.value;
	};
}

// ── Markdown subset ─────────────────────────────────────────────────────────────────────────

const LIST_MARKER = /^([-*+]|\d+[.)])\s+/;
const CALLOUTS = new Map([
	['注意', 'warn'],
	['Caution', 'warn'],
	['ヒント', 'tip'],
	['Tip', 'tip'],
	['メモ', 'note'],
	['Note', 'note']
]);

function startsBlock(line) {
	return /^```/.test(line) || /^#/.test(line) || /^\{\{(capture|include):/.test(line) || /^\|/.test(line) || /^>/.test(line) || LIST_MARKER.test(line) || /^(-{3,}|\*{3,}|_{3,}|={3,})\s*$/.test(line);
}

function checkUrl(url, where, kind) {
	if (url.includes('')) fail(where, `{{...}} inside a ${kind} address is not supported`);
	if (/^#[A-Za-z0-9_-]+$/.test(url)) return;
	if (/^https:\/\/[^\s]+$/.test(url)) return;
	if (/^http:\/\/(localhost|127\.0\.0\.1)(:\d+)?(\/[^\s]*)?$/.test(url)) return;
	fail(where, `the ${kind} address "${url}" is not allowed: use https://, an http://localhost address, or #section (a repository file is linked by its GitHub https URL)`);
}

/** Renders inline text: **bold**, `code`, [link](url), ![image](assets/...), {{ui:...}}. */
function renderInline(text, ctx, where) {
	if ((text.match(/`/g) || []).length % 2) fail(where, 'an unclosed ` code span');
	return text
		.split(/(`[^`]*`)/)
		.map((part, index) => {
			if (index % 2) {
				const code = part.slice(1, -1);
				if (!code) fail(where, 'an empty code span');
				if (code.includes('{{')) fail(where, '{{...}} inside a code span is not expanded; move it out of the backticks');
				return `<code>${esc(code)}</code>`;
			}
			return renderInlineText(part, ctx, where);
		})
		.join('');
}

/** A screen word is shown as a chip, so 「」 or ** written right around it would mark it twice. */
function checkUiWrapping(raw, where) {
	const m = raw.match(/「\{\{ui:[^{}]*\}\}|\{\{ui:[^{}]*\}\}」|\*\*\{\{ui:[^{}]*\}\}|\{\{ui:[^{}]*\}\}\*\*/);
	if (m) fail(where, `${m[0]}: a screen word is shown as a chip; write {{ui:...}} without 「」 or ** right around it`);
}

function renderInlineText(raw, ctx, where) {
	checkUiWrapping(raw, where);
	const values = [];
	let s = raw.replace(/\{\{([^{}]*)\}\}/g, (all, body) => {
		const literal = body.match(/^ui:"(.*)"$/);
		if (literal) {
			const words = literal[1];
			if (!words.trim() || words !== words.trim() || /["`\n]/.test(words)) fail(where, `${all}: the words of {{ui:"<words>"}} are one line without " or \`, and without spaces at either end`);
			values.push(words);
			return `${values.length - 1}`;
		}
		const m = body.match(/^ui:([a-z]+):([^{}]+)$/);
		if (!m) fail(where, `${all} is not a supported placeholder here ({{ui:<platform>:<key>}} or {{ui:"<words>"}} inline, {{capture:<screen>}} on its own line)`);
		values.push(ctx.ui(m[1], m[2], where));
		return `${values.length - 1}`;
	});
	if (/\{\{|\}\}/.test(s)) fail(where, 'an unclosed {{ or a stray }}');
	if (/<[A-Za-z/!?]/.test(s)) fail(where, 'raw HTML and <autolinks> are not supported; write [text](url)');
	if (/(^|[^\\])\\[\\`*_{}[\]()#+\-.!]/.test(s)) fail(where, 'backslash escapes are not supported');
	s = esc(s);
	s = s.replace(/!\[([^\]]*)\]\(([^)\s]+)\)/g, (_, alt, url) => {
		const src = url.replace(/&amp;/g, '&');
		if (!alt.trim()) fail(where, `the image ${src} has no alternative text`);
		if (!/^assets\/[A-Za-z0-9._/-]+$/.test(src) || src.includes('..')) fail(where, `the image "${src}" must be a file under docs/help/assets/`);
		ctx.asset(src, where);
		return `<img src="${esc(ctx.assetHref(src))}" alt="${alt}">`;
	});
	s = s.replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (_, label, url) => {
		const href = url.replace(/&amp;/g, '&');
		checkUrl(href, where, 'link');
		if (href.startsWith('#')) ctx.anchor(href.slice(1), where);
		return `<a href="${esc(href)}">${label}</a>`;
	});
	s = s.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
	if (s.includes('*')) fail(where, 'single * emphasis and unpaired ** are not supported');
	if (/\]\(|!\[/.test(s)) fail(where, 'a link or image that could not be read');
	return s.replace(/(\d+)/g, (_, n) => `<span class="ui">${esc(values[Number(n)])}</span>`);
}

function splitRow(line, where) {
	const t = line.trim();
	if (!t.startsWith('|') || !t.endsWith('|')) fail(where, 'a table row must start and end with |');
	return t
		.slice(1, -1)
		.split('|')
		.map((c) => c.trim());
}

/** Renders a list of Markdown lines as HTML blocks. `line0` is the 1-based file line of lines[0]. */
function renderBlocks(lines, ctx, line0) {
	const out = [];
	const at = (k) => `${ctx.file}:${line0 + k}`;
	let i = 0;
	while (i < lines.length) {
		const line = lines[i];
		if (!line.trim()) {
			i++;
			continue;
		}
		let m;
		if (/^\s/.test(line)) fail(at(i), 'indented text outside a list item (indented code is not supported; use a ``` fence)');
		if ((m = line.match(/^```([A-Za-z0-9_-]*)\s*$/))) {
			const start = i;
			const body = [];
			i++;
			while (i < lines.length && !/^```\s*$/.test(lines[i])) body.push(lines[i++]);
			if (i >= lines.length) fail(at(start), 'an unclosed ``` fence');
			i++;
			if (body.some((l) => l.includes('{{'))) fail(at(start), '{{...}} inside a code fence is not expanded');
			out.push(`<pre><code${m[1] ? ` class="language-${m[1]}"` : ''}>${esc(body.join('\n'))}</code></pre>`);
			continue;
		}
		if (/^```/.test(line)) fail(at(i), 'a ``` fence may name only a language');
		if ((m = line.match(/^(#{1,6})\s+(\S.*?)\s*$/))) {
			out.push(ctx.heading(m[1].length, m[2], at(i)));
			i++;
			continue;
		}
		if (/^#/.test(line)) fail(at(i), 'a heading needs a space after its #');
		if ((m = line.match(/^\{\{capture:([^{}]*)\}\}\s*$/))) {
			out.push(ctx.capture(m[1], at(i)));
			i++;
			continue;
		}
		if (/^\{\{capture:/.test(line)) fail(at(i), '{{capture:<screen>}} must stand alone on its line');
		if ((m = line.match(/^\{\{include:([^{}]*)\}\}\s*$/))) {
			out.push(ctx.include(m[1], at(i)));
			i++;
			continue;
		}
		if (/^\{\{include:/.test(line)) fail(at(i), '{{include:<folder>/<name>}} must stand alone on its line');
		if (/^(-{3,}|\*{3,}|_{3,}|={3,})\s*$/.test(line)) fail(at(i), 'horizontal rules and underlined headings are not supported');
		if (/^\s*<|^<!--/.test(line)) fail(at(i), 'raw HTML is not supported');
		if (line.startsWith('|')) {
			const start = i;
			const rows = [];
			while (i < lines.length && lines[i].startsWith('|')) rows.push(lines[i++]);
			if (rows.length < 2) fail(at(start), 'a table needs a header row and a | --- | row');
			const head = splitRow(rows[0], at(start));
			const rule = splitRow(rows[1], at(start + 1));
			if (rule.length !== head.length || !rule.every((c) => /^:?-{3,}:?$/.test(c))) fail(at(start + 1), 'the second row of a table must be | --- | with one cell per column');
			const align = rule.map((c) => (c.startsWith(':') && c.endsWith(':') ? 'center' : c.endsWith(':') ? 'right' : ''));
			const cell = (tag, text, k, where) => `<${tag}${align[k] ? ` style="text-align:${align[k]}"` : ''}>${renderInline(text, ctx, where)}</${tag}>`;
			const body = rows.slice(2).map((row, r) => {
				const cells = splitRow(row, at(start + 2 + r));
				if (cells.length !== head.length) fail(at(start + 2 + r), `this row has ${cells.length} cells; the header has ${head.length}`);
				return `<tr>${cells.map((c, k) => cell('td', c, k, at(start + 2 + r))).join('')}</tr>`;
			});
			out.push(`<div class="table-wrap"><table><thead><tr>${head.map((c, k) => cell('th', c, k, at(start))).join('')}</tr></thead><tbody>${body.join('')}</tbody></table></div>`);
			continue;
		}
		if (line.startsWith('>')) {
			const start = i;
			const body = [];
			while (i < lines.length && lines[i].startsWith('>')) body.push(lines[i++].replace(/^> ?/, ''));
			const head = body[0].match(/^\*\*([^*]+)\*\*\s*(.*)$/);
			if (!head || !CALLOUTS.has(head[1])) fail(at(start), `a > block must be a callout that starts with **${[...CALLOUTS.keys()].join('**, **')}**`);
			body[0] = head[2];
			out.push(`<aside class="callout callout-${CALLOUTS.get(head[1])}"><p class="callout-label">${esc(head[1])}</p>${renderBlocks(body, ctx, line0 + start)}</aside>`);
			continue;
		}
		if ((m = line.match(LIST_MARKER))) {
			const ordered = /\d/.test(m[1]);
			const itemRe = ordered ? /^(\d+)[.)]\s+/ : /^[-*+]\s+/;
			const startNumber = ordered ? Number(m[1].replace(/\D/g, '')) : 1;
			const items = [];
			while (i < lines.length) {
				const head = lines[i].match(itemRe);
				if (!head) {
					if (LIST_MARKER.test(lines[i])) fail(at(i), 'an ordered and an unordered list touch; put a blank line or text between them');
					break;
				}
				const width = head[0].length;
				const itemStart = i;
				const body = [lines[i].slice(width)];
				i++;
				while (i < lines.length) {
					const l = lines[i];
					if (!l.trim()) {
						let j = i;
						while (j < lines.length && !lines[j].trim()) j++;
						if (j < lines.length && lines[j].match(/^ */)[0].length >= width) {
							while (i < j) {
								body.push('');
								i++;
							}
							continue;
						}
						break;
					}
					const indent = l.match(/^ */)[0].length;
					if (indent >= width) body.push(l.slice(width));
					else if (indent > 0) fail(at(i), `the content of a list item must be indented by ${width} spaces`);
					else if (!startsBlock(l) && !itemRe.test(l)) fail(at(i), `a continuation line of a list item must be indented by ${width} spaces`);
					else break;
					i++;
				}
				items.push(`<li>${renderBlocks(body, ctx, line0 + itemStart).replace(/^<p>([\s\S]*?)<\/p>$/, '$1')}</li>`);
				let j = i;
				while (j < lines.length && !lines[j].trim()) j++;
				if (j > i && j < lines.length && itemRe.test(lines[j])) i = j;
			}
			const tag = ordered ? 'ol' : 'ul';
			out.push(`<${tag}${ordered && startNumber !== 1 ? ` start="${startNumber}"` : ''}>${items.join('')}</${tag}>`);
			continue;
		}
		const start = i;
		const para = [];
		while (i < lines.length && lines[i].trim() && !/^\s/.test(lines[i]) && !startsBlock(lines[i])) para.push(lines[i++].trim());
		out.push(`<p>${renderInline(para.join('\n'), ctx, at(start))}</p>`);
	}
	return out.join('\n');
}

/** Renders one section file. The file opens with exactly one "## " heading; the rest use ### and ####.
 *  A line {{include:<folder>/<name>}} puts a shared fragment (a file without a "## " heading, in the
 *  same language) at that place, so a platform's section can carry text every platform shares. */
export function renderSection(text, { file, id, lang, ui, capture, asset, assetHref, readInclude, version, versionFor = 'web' }) {
	const headings = [];
	const anchors = [];
	const captures = [];
	const includes = [];
	let sub = 0;
	const withVersion = (body, where) => {
		if (!body.includes('{{version}}')) return body;
		if (versionFor !== 'web') fail(where, `{{version}} is the Web release (web/APP_VERSION); the ${versionFor} page does not use it`);
		if (!version) fail(where, '{{version}} needs the app version (web/APP_VERSION)');
		return body.replaceAll('{{version}}', version);
	};
	const lines = withVersion(text, file).replace(/\r\n/g, '\n').split('\n');
	const firstText = lines.findIndex((l) => l.trim());
	if (firstText < 0) fail(file, 'empty section');
	if (!/^## \S/.test(lines[firstText])) fail(`${file}:${firstText + 1}`, 'a section starts with one "## " heading');
	const ctx = {
		file,
		ui: (platform, key, where) => ui(platform, key, lang, where),
		anchor: (target, where) => anchors.push({ target, where }),
		asset: (src, where) => asset(src, where),
		assetHref,
		include(ref, where) {
			if (ctx.including) fail(where, 'an included fragment may not include another');
			if (!/^[a-z0-9-]+\/[a-z0-9-]+$/.test(ref)) fail(where, `"${ref}" is not <folder>/<name>`);
			if (!readInclude) fail(where, 'includes are not available here');
			const fragment = readInclude(ref, where);
			includes.push(ref);
			const outer = ctx.file;
			ctx.file = fragment.file;
			ctx.including = true;
			try {
				const lines = withVersion(fragment.text, fragment.file).replace(/\r\n/g, '\n').split('\n');
				if (!lines.some((l) => l.trim())) fail(fragment.file, 'empty fragment');
				return renderBlocks(lines, ctx, 1);
			} finally {
				ctx.file = outer;
				ctx.including = false;
			}
		},
		capture: (name, where) => {
			if (!/^[a-z0-9][a-z0-9-]*$/.test(name)) fail(where, `"${name}" is not a screen name (lowercase letters, digits and -)`);
			captures.push(name);
			return capture(name, where);
		},
		heading(level, raw, where) {
			if (level === 2) {
				if (ctx.including) fail(where, 'an included fragment has no "## " heading; it sits inside a section');
				if (headings.length) fail(where, 'a section has only one "## " heading; use ### below it');
				const html = renderInline(raw, ctx, where);
				headings.push({ level, id, html });
				return `<h2 id="${id}">${html}</h2>`;
			}
			if (level !== 3 && level !== 4) fail(where, `level ${level} headings are not supported in a section (## once, then ### and ####)`);
			sub++;
			const hid = `${id}-${sub}`;
			const html = renderInline(raw, ctx, where);
			headings.push({ level, id: hid, html });
			return `<h${level} id="${hid}">${html}</h${level}>`;
		}
	};
	const html = renderBlocks(lines, ctx, 1);
	return { id, html, headings, anchors, captures, includes };
}

/** web/APP_VERSION without its leading v: the release this help is built with. {{version}} in the
 *  text becomes it, so a command can name the same release's files and images (a pinned version). */
export function readAppVersion(root = REPO_ROOT) {
	const file = path.join(root, 'web', 'APP_VERSION');
	if (!fs.existsSync(file)) return null;
	const raw = fs.readFileSync(file, 'utf8').trim();
	const m = raw.match(/^v?(\d+\.\d+\.\d+)$/);
	if (!m) throw new HelpError(`web/APP_VERSION: "${raw}" is not a version like v2.15.600`);
	return m[1];
}

// ── pages and the captures ledger ───────────────────────────────────────────────────────────

function readJson(file) {
	try {
		return JSON.parse(fs.readFileSync(file, 'utf8'));
	} catch (error) {
		throw new HelpError(`${path.relative(REPO_ROOT, file)}: ${error.message}`);
	}
}

export function loadPages(helpDir = HELP_DIR) {
	const where = 'docs/help/src/pages.yml';
	const doc = parseYamlSubset(fs.readFileSync(path.join(helpDir, 'src', 'pages.yml'), 'utf8'), where);
	if (!doc || Array.isArray(doc) || typeof doc !== 'object') fail(where, 'expected a mapping with platforms and pages');
	const { platforms, pages } = doc;
	if (!Array.isArray(platforms) || !platforms.length) fail(where, 'platforms: must list the platforms');
	if (!Array.isArray(pages) || !pages.length) fail(where, 'pages: must list the pages');
	const named = (o, key, w) => {
		if (!o[key] || typeof o[key] !== 'object' || LANGS.some((l) => typeof o[key][l] !== 'string' || !o[key][l])) fail(w, `${key} needs ${LANGS.join(' and ')}`);
	};
	const ids = new Set();
	for (const p of platforms) {
		if (!p || typeof p.id !== 'string' || !/^[a-z0-9-]+$/.test(p.id)) fail(where, 'every platform needs an id');
		if (ids.has(p.id)) fail(where, `platform ${p.id} appears twice`);
		ids.add(p.id);
		named(p, 'name', `${where} (platform ${p.id})`);
		if (p.status !== 'ready' && p.status !== 'soon') fail(where, `platform ${p.id}: status is ready or soon`);
	}
	const pageIds = new Set();
	for (const page of pages) {
		const w = `${where} (page ${page?.id})`;
		if (!page || typeof page.id !== 'string' || !/^[a-z0-9-]+$/.test(page.id)) fail(where, 'every page needs an id');
		if (pageIds.has(page.id)) fail(w, 'the page id appears twice');
		pageIds.add(page.id);
		if (!ids.has(page.platform)) fail(w, `platform "${page.platform}" is not listed under platforms`);
		named(page, 'title', w);
		// The opening card: a small line above the title, a line or two under it, and the flow of the page.
		named(page, 'eyebrow', w);
		named(page, 'lead', w);
		if (!page.flow || typeof page.flow !== 'object' || LANGS.some((l) => !Array.isArray(page.flow[l]) || !page.flow[l].length || page.flow[l].some((x) => typeof x !== 'string' || !x)))
			fail(w, `flow needs a list of steps in ${LANGS.join(' and ')}`);
		if (new Set(LANGS.map((l) => page.flow[l].length)).size !== 1) fail(w, 'flow has a different number of steps in each language');
		// The public release the page's screens stand for ("macOS 1.2.0"), when it is not the version they were shot on:
		// the version line names it, and captures.json keeps the version and build each screen was shot on.
		if (page.screensRelease !== undefined && (typeof page.screensRelease !== 'string' || !/^(\S+ )+\d+\.\d+\.\d+$/.test(page.screensRelease)))
			fail(w, `screensRelease is a name and a version, like "macOS 1.2.0": ${JSON.stringify(page.screensRelease)}`);
		if (!Array.isArray(page.sections) || !page.sections.length) fail(w, 'sections: must list the sections');
		// Each section is { section: <folder>/<name>, eyebrow: <the small English line above its heading> };
		// the page keeps the section names in `sections` and the lines in `eyebrows`, in the same order.
		const sectionIds = new Set();
		const eyebrows = [];
		page.sections = page.sections.map((entry) => {
			const s = entry?.section;
			if (!entry || typeof entry !== 'object' || Array.isArray(entry) || Object.keys(entry).some((k) => k !== 'section' && k !== 'eyebrow'))
				fail(w, `each section is "- section: <folder>/<name>" with "eyebrow: <words>" under it`);
			if (typeof s !== 'string' || !/^[a-z0-9-]+\/[a-z0-9-]+$/.test(s)) fail(w, `"${s}" is not <folder>/<name>`);
			if (typeof entry.eyebrow !== 'string' || !entry.eyebrow.trim()) fail(w, `section ${s} needs an eyebrow`);
			const sid = s.split('/')[1];
			if (sectionIds.has(sid)) fail(w, `two sections are named ${sid}`);
			sectionIds.add(sid);
			eyebrows.push(entry.eyebrow);
			return s;
		});
		page.eyebrows = eyebrows;
	}
	for (const p of platforms) if (p.status === 'ready' && !pages.some((page) => page.platform === p.id)) fail(where, `platform ${p.id} is ready but has no page`);
	return { platforms, pages };
}

export function sectionFile(helpDir, section, lang) {
	const [folder, name] = section.split('/');
	return path.join(helpDir, 'src', folder, lang, `${name}.md`);
}

export function loadLedger(helpDir = HELP_DIR) {
	const file = path.join(helpDir, 'captures', 'captures.json');
	const ledger = readJson(file);
	const where = 'docs/help/captures/captures.json';
	if (!ledger || typeof ledger !== 'object' || !Array.isArray(ledger.captures)) fail(where, 'expected { "captures": [...] }');
	const seen = new Set();
	for (const c of ledger.captures) {
		const w = `${where} (${c?.platform}/${c?.screen})`;
		if (!c || !/^[a-z0-9-]+$/.test(c.platform ?? '') || !/^[a-z0-9][a-z0-9-]*$/.test(c.screen ?? '')) fail(where, 'every capture needs a platform and a screen');
		if (seen.has(`${c.platform}/${c.screen}`)) fail(w, 'appears twice');
		seen.add(`${c.platform}/${c.screen}`);
		if (typeof c.version !== 'string' || !/^\d+\.\d+\.\d+$/.test(c.version)) fail(w, 'version is the app version the screen was shot on, like 2.15.600');
		// The build number, for an app whose version alone does not name the build (macOS: 1.1.675 / Build 696).
		if (c.build !== undefined && (typeof c.build !== 'string' || !/^\d+$/.test(c.build))) fail(w, 'build, when given, is the build number the screen was shot on, like "696"');
		if (!Array.isArray(c.langs) || !c.langs.length || c.langs.some((l) => !LANGS.includes(l))) fail(w, `langs lists ${LANGS.join(' and/or ')}`);
		for (const l of LANGS) if (c.alt !== undefined && c.langs.includes(l) && typeof c.alt?.[l] !== 'string') fail(w, `alt.${l} is missing`);
	}
	return ledger;
}

const compareVersions = (a, b) => {
	const x = a.split('.').map(Number);
	const y = b.split('.').map(Number);
	for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] - y[i];
	return 0;
};

/** A screen's version as "<version>" or "<version>+<build>"; sorted by the version, then the build. */
const shotKey = (entry) => (entry.build === undefined ? entry.version : `${entry.version}+${entry.build}`);
const compareShots = (a, b) => {
	const [va, ba] = a.split('+');
	const [vb, bb] = b.split('+');
	return compareVersions(va, vb) || Number(ba ?? -1) - Number(bb ?? -1);
};

// ── HTML ────────────────────────────────────────────────────────────────────────────────────

const CHROME = {
	ja: {
		help: '使い方',
		toc: '目次',
		home: '端末と言語を選ぶ',
		other: 'English',
		close: '閉じる',
		top: '先頭へ',
		chips: '画面の語は、アプリの表示のまま<span class="ui">このような札</span>で書く。',
		shot: (version, build) => (build === undefined ? `v${version}` : `v${version} / Build ${build}`),
		screens: (lo, hi) => (lo === hi ? `${lo} の画面` : `${lo}〜${hi} の画面`),
		source: 'このページの元',
		edit: 'GitHub の docs/help'
	},
	en: {
		help: 'Help',
		toc: 'Contents',
		home: 'Choose a platform and language',
		other: '日本語',
		close: 'Close',
		top: 'Back to top',
		chips: 'Words on the screen are written as the app shows them, <span class="ui">like this</span>.',
		shot: (version, build) => (build === undefined ? `v${version}` : `v${version} / Build ${build}`),
		screens: (lo, hi) => (lo === hi ? `Screens from ${lo}` : `Screens from ${lo} to ${hi}`),
		source: 'Source of this page',
		edit: 'docs/help on GitHub'
	}
};
/** Ids the page frame uses; no heading or picture may take them. */
const FRAME_IDS = new Set(['top', 'nav']);

/** Width and height from a PNG's IHDR, or null when the file is not a PNG. */
function pngSize(file) {
	const head = Buffer.alloc(24);
	const fd = fs.openSync(file, 'r');
	try {
		if (fs.readSync(fd, head, 0, 24, 0) < 24) return null;
	} finally {
		fs.closeSync(fd);
	}
	if (head.readUInt32BE(0) !== 0x89504e47 || head.toString('latin1', 12, 16) !== 'IHDR') return null;
	return { width: head.readUInt32BE(16), height: head.readUInt32BE(20) };
}

/**
 * A screen picture in the text, and the overlay that shows it large. The overlay sits in the
 * figure, hidden until its id is the URL's fragment. A picture taller than wide (a share card)
 * is marked so help.css keeps it narrower in the text. The caption, when given, is under it.
 */
export function captureHtml({ src, alt, overlayId, figureId, size, close, caption }) {
	const dims = size ? ` width="${size.width}" height="${size.height}"` : '';
	const tall = size && size.height > size.width ? ' capture-tall' : '';
	return `<figure class="capture${tall}" id="${figureId}">
<a class="capture-open" href="#${overlayId}"><img src="${esc(src)}" alt="${esc(alt)}"${dims} loading="lazy"></a>
<div class="lightbox" id="${overlayId}"><a class="lightbox-backdrop" href="#${figureId}" tabindex="-1" aria-hidden="true"></a><img src="${esc(src)}" alt="${esc(alt)}"${dims} loading="lazy"><a class="lightbox-close" href="#${figureId}" aria-label="${esc(close)}">×</a></div>${caption ? `\n<figcaption>${esc(caption)}</figcaption>` : ''}
</figure>`;
}

const SOURCE_URL = 'https://github.com/oikawas/inku-lang/tree/main/docs/help';
export const LOGO_SOURCE = 'web/src/lib/icons/inkuIconShapes.ts';

/** The inku logo as the app's rail draws it: the rects of rail-logo-inku on a 22 x 22 grid, read
 *  from the app's icon table at build time so the help never keeps a copy that can drift. */
export function readLogoShape(root = REPO_ROOT) {
	const file = path.join(root, LOGO_SOURCE);
	if (!fs.existsSync(file)) fail(LOGO_SOURCE, 'not found (the help build reads the inku logo, rail-logo-inku, from it)');
	const m = fs.readFileSync(file, 'utf8').match(/^\s*"rail-logo-inku":\s*("(?:[^"\\]|\\.)*")\s*,?\s*$/m);
	if (!m) fail(LOGO_SOURCE, 'rail-logo-inku is not one string on its line');
	const shape = JSON.parse(m[1]);
	if (!/^(?:<rect [^<>]*\/>)+$/.test(shape)) fail(LOGO_SOURCE, 'rail-logo-inku is no longer only <rect .../> parts');
	return shape;
}

const logoSvg = (shape, cls) => `<svg class="${cls}" viewBox="0 0 22 22" aria-hidden="true" focusable="false">${shape}</svg>`;

function head(lang, title, css, js) {
	return `<!DOCTYPE html>
<html lang="${lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="dark">
<title>${esc(title)}</title>
<link rel="stylesheet" href="${css}">
<script src="${js}" defer></script>
</head>`;
}

const twoDigits = (k) => String(k + 1).padStart(2, '0');

function pageHtml({ lang, page, otherLang, sections, versions, logo }) {
	const c = CHROME[lang];
	const title = page.title[lang];
	const sorted = [...versions].sort(compareShots);
	const label = (key) => c.shot(...key.split('+'));
	// A page that names its public release (pages.yml screensRelease) shows it instead of the versions the screens were shot on.
	const [lo, hi] = page.screensRelease ? [page.screensRelease, page.screensRelease] : [sorted[0], sorted[sorted.length - 1]].map((key) => key && label(key));
	const versionLine = sorted.length ? `<p class="screens-version">${esc(c.screens(lo, hi))}</p>` : '';
	const en = lang === 'en' ? '' : ' lang="en"';
	const toc = sections
		.map((s, k) => `<li><a href="#${s.id}"><span class="nav-num" aria-hidden="true">${twoDigits(k)}</span><span>${s.headings[0].html}</span></a></li>`)
		.join('\n');
	const flow = page.flow[lang].map((step) => `<span>${esc(step)}</span>`).join('<i aria-hidden="true">→</i>');
	const body = sections
		.map((s, k) => {
			const h2 = s.html.replace(/^<h2 id="([^"]+)">/, (_, id) => `<h2 id="${id}"><span class="num" aria-hidden="true">${twoDigits(k)}</span>`);
			return `<section aria-labelledby="${s.id}">\n<p class="eyebrow"${en}>${esc(page.eyebrows[k])}</p>\n${h2}\n</section>`;
		})
		.join('\n');
	return `${head(lang, `${title} — inku-lang`, '../help.css', '../help.js')}
<body class="no-js">
<div class="topbar">
<button class="nav-toggle" type="button" aria-controls="nav" aria-expanded="false" aria-label="${esc(c.toc)}">☰</button>
<a class="topbar-brand" href="../index.html" title="${esc(c.home)}">${logoSvg(logo, 'topbar-logo')}<b>inku-lang</b><span>${esc(c.help)}</span></a>
<a class="topbar-lang" href="../${otherLang}/${page.id}.html" hreflang="${otherLang}" lang="${otherLang}">${esc(c.other)}</a>
</div>
<nav class="nav" id="nav" aria-label="${esc(c.toc)}">
<a class="brand" href="../index.html" title="${esc(c.home)}">${logoSvg(logo, 'brand-logo')}<span class="brand-text"><b>inku-lang</b><span>${esc(c.help)}</span></span></a>
<ol class="nav-list">
${toc}
</ol>
<div class="nav-foot">
<p class="lang-switch"><a href="../${otherLang}/${page.id}.html" hreflang="${otherLang}" lang="${otherLang}">${esc(c.other)}</a></p>
<p>${c.chips}</p>
</div>
</nav>
<main id="top">
<div class="content">
<header class="hero">
${logoSvg(logo, 'hero-logo')}
<p class="eyebrow"${en}>${esc(page.eyebrow[lang])}</p>
<h1>${esc(title)}</h1>
<p class="hero-lead">${esc(page.lead[lang])}</p>
<p class="flow">${flow}</p>
${versionLine}
</header>
${body}
<footer class="site-footer"><a href="../index.html">${esc(c.home)}</a> · ${esc(c.source)}: <a href="${SOURCE_URL}">${esc(c.edit)}</a></footer>
</div>
</main>
<a class="back-top" href="#top" aria-label="${esc(c.top)}">↑</a>
</body>
</html>
`;
}

function indexHtml(platforms, pages, logo) {
	const cards = platforms
		.map((p) => {
			const page = pages.find((pg) => pg.platform === p.id);
			const body =
				p.status === 'ready' && page
					? `<p class="choices"><a href="ja/${page.id}.html" hreflang="ja" lang="ja">日本語</a><a href="en/${page.id}.html" hreflang="en" lang="en">English</a></p>`
					: `<p class="soon"><span lang="ja">準備中</span> · <span lang="en">Coming soon</span></p>`;
			return `<li class="platform${p.status === 'ready' ? '' : ' is-soon'}"><h2><span lang="ja">${esc(p.name.ja)}</span>${p.name.en !== p.name.ja ? ` <span lang="en" class="sub">${esc(p.name.en)}</span>` : ''}</h2>${body}</li>`;
		})
		.join('\n');
	return `${head('ja', 'inku-lang 使い方 / Help', 'help.css', 'help.js')}
<body class="index no-js">
<main id="top">
<div class="content">
<p class="brand">${logoSvg(logo, 'brand-logo')}<span class="brand-text"><b>inku-lang</b><span>使い方 · <span lang="en">Help</span></span></span></p>
<header class="hero">
${logoSvg(logo, 'hero-logo')}
<p class="eyebrow" lang="en">Help · Platforms</p>
<h1><span lang="ja">端末と言語を選ぶ</span><span class="sub" lang="en">Choose a platform and language</span></h1>
</header>
<ul class="platforms">
${cards}
</ul>
<footer class="site-footer"><a href="${SOURCE_URL}">docs/help on GitHub</a></footer>
</div>
</main>
</body>
</html>
`;
}

// ── the build ───────────────────────────────────────────────────────────────────────────────

function prepareOut(outDir) {
	if (fs.existsSync(outDir)) {
		const entries = fs.readdirSync(outDir);
		if (entries.length && !entries.includes(MARKER)) throw new HelpError(`${outDir}: not empty and not written by this build; refusing to clear it`);
		fs.rmSync(outDir, { recursive: true, force: true });
	}
	fs.mkdirSync(outDir, { recursive: true });
	fs.writeFileSync(path.join(outDir, MARKER), 'Written by docs/help/tools/build.mjs; the whole folder is replaced on every build.\n');
}

/** Renders every page in memory. Throws HelpError on the first problem. */
export function render({ root = REPO_ROOT, helpDir = HELP_DIR, ledger = loadLedger(helpDir) } = {}) {
	const { platforms, pages } = loadPages(helpDir);
	const ui = makeUiResolver(root);
	const version = readAppVersion(root);
	const logo = readLogoShape(root);
	const files = new Map(); // output path -> string or { copy: absolute path }
	const rendered = [];
	for (const page of pages) {
		for (const lang of LANGS) {
			const versions = new Set();
			const shownIds = new Map(); // screen -> how many times this page has shown it
			const overlayIds = [];
			const sections = page.sections.map((section) => {
				const file = sectionFile(helpDir, section, lang);
				const rel = path.relative(root, file);
				if (!fs.existsSync(file)) fail(rel, `listed in pages.yml (page ${page.id}) but missing`);
				return renderSection(fs.readFileSync(file, 'utf8'), {
					file: rel,
					id: section.split('/')[1],
					lang,
					ui,
					// {{version}} is the Web release; another platform's page has its own releases.
					version: page.platform === 'web' ? version : null,
					versionFor: page.platform,
					asset(src, where) {
						const abs = path.join(helpDir, src);
						if (!fs.existsSync(abs)) fail(where, `the image docs/help/${src} is missing`);
						files.set(src, { copy: abs });
					},
					assetHref: (src) => `../${src}`,
					readInclude(ref, where) {
						const fragment = sectionFile(helpDir, ref, lang);
						if (!fs.existsSync(fragment)) fail(where, `the fragment ${path.relative(root, fragment)} is missing`);
						return { file: path.relative(root, fragment), text: fs.readFileSync(fragment, 'utf8') };
					},
					capture(name, where) {
						const entry = ledger.captures.find((c) => c.platform === page.platform && c.screen === name);
						if (!entry || !entry.langs.includes(lang)) return '';
						const out = `captures/${page.platform}/${name}.${lang}.png`;
						const abs = path.join(helpDir, out);
						if (!fs.existsSync(abs)) fail(where, `captures.json lists ${page.platform}/${name} in ${lang} but docs/help/${out} is missing`);
						files.set(out, { copy: abs });
						versions.add(shotKey(entry));
						const alt = entry.alt?.[lang] ?? name;
						const n = (shownIds.get(name) ?? 0) + 1;
						shownIds.set(name, n);
						const overlayId = n === 1 ? name : `${name}-${n}`;
						overlayIds.push({ overlayId, figureId: `capture-${overlayId}`, where });
						return captureHtml({ src: `../${out}`, alt, overlayId, figureId: `capture-${overlayId}`, size: pngSize(abs), close: CHROME[lang].close, caption: entry.alt?.[lang] });
					}
				});
			});
			const ids = new Set(sections.flatMap((s) => s.headings.map((h) => h.id)));
			for (const s of sections) for (const a of s.anchors) if (!ids.has(a.target)) fail(a.where, `#${a.target} is not a heading on this page`);
			for (const s of sections) for (const h of s.headings) if (FRAME_IDS.has(h.id)) fail(s.headings[0].id, `the heading id #${h.id} is kept for the page frame`);
			for (const o of overlayIds) for (const id of [o.overlayId, o.figureId]) if (ids.has(id) || FRAME_IDS.has(id)) fail(o.where, `the picture's id #${id} is also a heading's or the page frame's id on this page`);
			const otherLang = LANGS.find((l) => l !== lang);
			const out = `${lang}/${page.id}.html`;
			files.set(out, pageHtml({ lang, page, otherLang, sections, versions, logo }));
			rendered.push({ page: page.id, platform: page.platform, lang, out, sections, versions: [...new Set([...versions].map((v) => v.split('+')[0]))] });
		}
	}
	files.set('index.html', indexHtml(platforms, pages, logo));
	files.set('help.css', { copy: path.join(helpDir, 'src', 'help.css') });
	files.set('help.js', { copy: path.join(helpDir, 'src', 'help.js') });
	return { platforms, pages, rendered, files };
}

export function build({ outDir, root = REPO_ROOT, helpDir = HELP_DIR, ledger } = {}) {
	if (!outDir) throw new HelpError('--out <dir> is required');
	const result = render({ root, helpDir, ...(ledger ? { ledger } : {}) });
	prepareOut(outDir);
	for (const [rel, content] of result.files) {
		const target = path.join(outDir, rel);
		fs.mkdirSync(path.dirname(target), { recursive: true });
		if (typeof content === 'string') fs.writeFileSync(target, content);
		else fs.copyFileSync(content.copy, target);
	}
	return result;
}

function main(argv) {
	const at = argv.indexOf('--out');
	if (at < 0 || !argv[at + 1]) {
		console.error('usage: node docs/help/tools/build.mjs --out <dir>');
		process.exit(2);
	}
	const outDir = path.resolve(argv[at + 1]);
	try {
		const result = build({ outDir });
		console.log(`help: ${result.rendered.length} pages, ${result.files.size} files -> ${path.relative(process.cwd(), outDir) || '.'}`);
	} catch (error) {
		if (error instanceof HelpError) {
			console.error(`help build failed: ${error.message}`);
			process.exit(1);
		}
		throw error;
	}
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main(process.argv.slice(2));
