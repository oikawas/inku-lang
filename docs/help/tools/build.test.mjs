// Run with: node --test 'docs/help/tools/*.test.mjs'
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import {
	HELP_DIR,
	LANGS,
	REPO_ROOT,
	HelpError,
	build,
	loadPages,
	makeUiResolver,
	parseYamlSubset,
	render,
	renderSection,
	sectionFile,
	readAppVersion,
	readLogoShape,
	LOGO_SOURCE,
	APPLE_REFERENCE,
	readSwiftStringCollection
} from './build.mjs';

const tmp = (name) => fs.mkdtempSync(path.join(os.tmpdir(), `inku-help-${name}-`));
const SRC = path.join(HELP_DIR, 'src');
const mdFiles = () =>
	fs
		.readdirSync(SRC, { recursive: true })
		.filter((f) => f.endsWith('.md'))
		.map((f) => path.join(SRC, f));

function section(text, extra = {}) {
	return renderSection(text, {
		file: 'test.md',
		id: 's',
		lang: 'ja',
		ui: makeUiResolver(REPO_ROOT),
		capture: () => '',
		asset: () => {},
		assetHref: (s) => s,
		readInclude: () => ({ file: 'fragment.md', text: 'a fragment' }),
		...extra
	});
}

const built = (() => {
	const out = tmp('out');
	const result = build({ outDir: out });
	return { out, result };
})();

test('every {{ui:...}} key in every source file resolves in both languages', () => {
	const ui = makeUiResolver(REPO_ROOT);
	let count = 0;
	for (const file of mdFiles()) {
		const lang = path.basename(path.dirname(file));
		assert.ok(LANGS.includes(lang), `${file} is not under a language folder`);
		for (const m of fs.readFileSync(file, 'utf8').matchAll(/\{\{ui:([a-z]+):([^{}]+)\}\}/g)) {
			const value = ui(m[1], m[2], lang, file);
			assert.equal(typeof value, 'string');
			assert.ok(value.length > 0, `${m[0]} is empty in ${lang}`);
			count++;
		}
	}
	assert.ok(count > 40, `only ${count} screen words were found`);
});

test('every section in pages.yml exists in every language, and every source file is used', () => {
	const { pages } = loadPages();
	const used = new Set();
	for (const page of pages)
		for (const s of page.sections)
			for (const lang of LANGS) {
				const file = sectionFile(HELP_DIR, s, lang);
				assert.ok(fs.existsSync(file), `${s} is missing in ${lang}`);
				used.add(file);
			}
	for (const r of built.result.rendered) for (const s of r.sections) for (const ref of s.includes) used.add(sectionFile(HELP_DIR, ref, r.lang));
	assert.deepEqual(mdFiles().filter((f) => !used.has(f)), [], 'source files that no page uses');
});

test('Japanese and English pages have the same sections, headings, captures and fragments', () => {
	for (const page of built.result.pages) {
		const [ja, en] = LANGS.map((lang) => built.result.rendered.find((r) => r.page === page.id && r.lang === lang));
		assert.equal(ja.sections.length, en.sections.length);
		ja.sections.forEach((s, k) => {
			const t = en.sections[k];
			assert.equal(s.id, t.id);
			assert.deepEqual(s.headings.map((h) => `${h.level}:${h.id}`), t.headings.map((h) => `${h.level}:${h.id}`), `headings of ${s.id}`);
			assert.deepEqual(s.captures, t.captures, `captures of ${s.id}`);
			assert.deepEqual(s.includes, t.includes, `fragments of ${s.id}`);
		});
	}
});

function htmlFiles(dir) {
	return fs
		.readdirSync(dir, { recursive: true })
		.filter((f) => f.endsWith('.html'))
		.map((f) => path.join(dir, f));
}

test('the built pages link to nothing missing: pages, images, stylesheet and in-page anchors', () => {
	const files = htmlFiles(built.out);
	assert.deepEqual(
		files.map((f) => path.relative(built.out, f)).sort(),
		['en/macos.html', 'en/web.html', 'index.html', 'ja/macos.html', 'ja/web.html']
	);
	for (const file of files) {
		const html = fs.readFileSync(file, 'utf8');
		const ids = new Set([...html.matchAll(/\sid="([^"]+)"/g)].map((m) => m[1]));
		for (const m of html.matchAll(/\s(?:href|src)="([^"]+)"/g)) {
			const target = m[1].replace(/&amp;/g, '&');
			if (/^https:\/\/|^http:\/\/localhost/.test(target)) continue;
			if (target.startsWith('#')) {
				assert.ok(ids.has(target.slice(1)), `${path.relative(built.out, file)}: ${target} has no target`);
				continue;
			}
			assert.doesNotMatch(target, /^[a-z]+:/, `${file}: unexpected scheme in ${target}`);
			const resolved = path.resolve(path.dirname(file), target.split('#')[0]);
			assert.ok(fs.existsSync(resolved), `${path.relative(built.out, file)}: ${target} is missing`);
		}
	}
});

test('the Japanese and English pages link to each other, and the entry page to both', () => {
	const index = fs.readFileSync(path.join(built.out, 'index.html'), 'utf8');
	for (const page of ['web', 'macos']) {
		const ja = fs.readFileSync(path.join(built.out, `ja/${page}.html`), 'utf8');
		const en = fs.readFileSync(path.join(built.out, `en/${page}.html`), 'utf8');
		assert.match(ja, /<html lang="ja">/);
		assert.match(en, /<html lang="en">/);
		assert.ok(ja.includes(`href="../en/${page}.html" hreflang="en"`), page);
		assert.ok(en.includes(`href="../ja/${page}.html" hreflang="ja"`), page);
		assert.ok(index.includes(`href="ja/${page}.html"`), page);
		assert.ok(index.includes(`href="en/${page}.html"`), page);
	}
	// iOS and Android are listed as coming soon, with no page yet.
	assert.equal((index.match(/準備中/g) || []).length, 2);
});

test('the pages load nothing from outside, and their one script is the help\'s own help.js', () => {
	for (const file of [...htmlFiles(built.out), path.join(built.out, 'help.css'), path.join(built.out, 'help.js')]) {
		const text = fs.readFileSync(file, 'utf8');
		assert.doesNotMatch(text, /<iframe|@import|url\(\s*['"]?https?:/i, file);
		assert.doesNotMatch(text, /<(?:link|img|script)[^>]+(?:href|src)="https?:/i, file);
	}
	for (const file of htmlFiles(built.out)) {
		const html = fs.readFileSync(file, 'utf8');
		// One external script, deferred; no inline script and no inline handlers.
		const scripts = [...html.matchAll(/<script\b[^>]*>/gi)].map((m) => m[0]);
		assert.deepEqual(scripts, [`<script src="${file.endsWith('index.html') ? '' : '../'}help.js" defer>`], file);
		assert.match(html, /<script src="[^"]*help\.js" defer><\/script>/, file);
		assert.doesNotMatch(html, /\son[a-z]+=/i, file);
	}
	// The script fetches nothing and reaches nowhere outside the page.
	const js = fs.readFileSync(path.join(built.out, 'help.js'), 'utf8');
	assert.doesNotMatch(js, /\bfetch\b|XMLHttpRequest|\bimport\b|\beval\b|https?:|localStorage|document\.cookie/);
	const css = fs.readFileSync(path.join(built.out, 'help.css'), 'utf8');
	assert.match(css, /:root \{\s*color-scheme: dark;/);
	// Dark only (the author, 2026-12-11); paper gets the light colours.
	assert.doesNotMatch(css, /prefers-color-scheme/);
	assert.match(css, /@media print \{\s*:root \{/);
});

test('without pictures in the ledger the page shows no picture and no version line', () => {
	// A copy with an empty ledger, so the test holds whatever pictures the real ledger has.
	const helpDir = tmp('no-captures');
	fs.cpSync(HELP_DIR, helpDir, { recursive: true });
	fs.rmSync(path.join(helpDir, 'captures/web'), { recursive: true, force: true });
	fs.writeFileSync(path.join(helpDir, 'captures/captures.json'), JSON.stringify({ captures: [] }));
	const out = tmp('no-captures-out');
	const result = build({ outDir: out, helpDir });
	const ja = fs.readFileSync(path.join(out, 'ja/web.html'), 'utf8');
	assert.doesNotMatch(ja, /<img|screens-version/);
	assert.ok(result.rendered.every((r) => r.versions.length === 0));
	assert.ok(result.rendered.some((r) => r.sections.some((s) => s.captures.length)), 'the sections mark where pictures go');
});

test('a picture in the ledger is shown in its language with the version it was shot on', () => {
	const helpDir = tmp('captures');
	fs.cpSync(HELP_DIR, helpDir, { recursive: true });
	fs.mkdirSync(path.join(helpDir, 'captures/web'), { recursive: true });
	fs.writeFileSync(path.join(helpDir, 'captures/web/home.ja.png'), 'png');
	const ledger = {
		captures: [{ platform: 'web', screen: 'home', version: '2.15.600', langs: ['ja'], pages: ['web'], procedure: 'home', alt: { ja: '制作の画面' } }]
	};
	fs.writeFileSync(path.join(helpDir, 'captures/captures.json'), JSON.stringify(ledger));
	const out = tmp('captures-out');
	build({ outDir: out, helpDir });
	const ja = fs.readFileSync(path.join(out, 'ja/web.html'), 'utf8');
	const en = fs.readFileSync(path.join(out, 'en/web.html'), 'utf8');
	assert.match(ja, /<img src="\.\.\/captures\/web\/home\.ja\.png" alt="制作の画面"/);
	assert.match(ja, /<p class="screens-version">v2\.15\.600 の画面<\/p>/);
	assert.doesNotMatch(en, /<img|screens-version/);
	assert.ok(fs.existsSync(path.join(out, 'captures/web/home.ja.png')));

	fs.rmSync(path.join(helpDir, 'captures/web/home.ja.png'));
	assert.throws(() => render({ helpDir }), /home\.ja\.png is missing/);
});

/** A file with just a PNG signature and IHDR: enough for the build to read the size. */
function pngHeader(width, height) {
	const b = Buffer.alloc(33);
	Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]).copy(b, 0);
	b.writeUInt32BE(13, 8);
	b.write('IHDR', 12, 'latin1');
	b.writeUInt32BE(width, 16);
	b.writeUInt32BE(height, 20);
	return b;
}

function helpWithCaptures(name, captures) {
	const helpDir = tmp(name);
	fs.cpSync(HELP_DIR, helpDir, { recursive: true });
	fs.rmSync(path.join(helpDir, 'captures/web'), { recursive: true, force: true });
	fs.mkdirSync(path.join(helpDir, 'captures/web'), { recursive: true });
	for (const c of captures) for (const l of c.langs) fs.writeFileSync(path.join(helpDir, `captures/web/${c.screen}.${l}.png`), pngHeader(...c.size));
	const ledger = { captures: captures.map(({ size, ...c }) => ({ platform: 'web', version: '2.15.600', pages: ['web'], procedure: c.screen, ...c })) };
	fs.writeFileSync(path.join(helpDir, 'captures/captures.json'), JSON.stringify(ledger));
	return helpDir;
}

test('a picture opens large in the page with CSS only: a link to an overlay that links back', () => {
	const helpDir = helpWithCaptures('lightbox', [
		{ screen: 'home', langs: ['ja', 'en'], alt: { ja: '制作の画面', en: 'The drawing screen' }, size: [1200, 750] }
	]);
	const out = tmp('lightbox-out');
	build({ outDir: out, helpDir });
	for (const [lang, alt, close] of [['ja', '制作の画面', '閉じる'], ['en', 'The drawing screen', 'Close']]) {
		const html = fs.readFileSync(path.join(out, `${lang}/web.html`), 'utf8');
		const src = `\\.\\./captures/web/home\\.${lang}\\.png`;
		// The picture in the text is a link to the overlay, so a keyboard reaches it; alt stays.
		assert.match(html, new RegExp(`<figure class="capture" id="capture-home">\\n<a class="capture-open" href="#home"><img src="${src}" alt="${alt}" width="1200" height="750" loading="lazy"></a>`));
		// The overlay shows the same picture with its alt, and both ways out link back to the figure.
		assert.match(html, new RegExp(`<div class="lightbox" id="home"><a class="lightbox-backdrop" href="#capture-home" tabindex="-1" aria-hidden="true"></a><img src="${src}" alt="${alt}" width="1200" height="750" loading="lazy"><a class="lightbox-close" href="#capture-home" aria-label="${close}">×</a></div>`));
		// The ledger's alt is also the caption under the picture.
		assert.match(html, new RegExp(`aria-label="${close}">×</a></div>\\n<figcaption>${alt}</figcaption>\\n</figure>`));
		assert.doesNotMatch(html, /\son[a-z]+=/i);
	}
	// help.js does not open pictures: the large view stays CSS only.
	const js = fs.readFileSync(path.join(out, 'help.js'), 'utf8').replace(/^\s*\/\/.*$/gm, '');
	assert.doesNotMatch(js, /\bimg\b|\.capture|capture-open|:target/);
	const css = fs.readFileSync(path.join(out, 'help.css'), 'utf8');
	assert.match(css, /\.lightbox \{\s*display: none;/);
	assert.match(css, /\.lightbox:target \{[^}]*position: fixed;[^}]*display: flex;/);
	assert.match(css, /max-width: min\(100%, 1200px\);/);
	assert.doesNotMatch(css, /<script|javascript:/i);
});

test('the share card is shown after the steps of sharing, narrower in the text when tall', () => {
	for (const lang of LANGS) {
		const text = fs.readFileSync(sectionFile(HELP_DIR, 'web/share', lang), 'utf8');
		assert.match(text, /\{\{capture:export-menu\}\}\n\n\{\{capture:share-card\}\}\n/, `${lang}/share.md`);
	}
	const helpDir = helpWithCaptures('card', [
		{ screen: 'share-card', langs: ['ja', 'en'], alt: { ja: '題・日付・モデルを入れて作った共有カード', en: 'A share card made with the title, date and model' }, size: [778, 900] }
	]);
	const out = tmp('card-out');
	build({ outDir: out, helpDir });
	const ja = fs.readFileSync(path.join(out, 'ja/web.html'), 'utf8');
	assert.match(ja, /<figure class="capture capture-tall" id="capture-share-card">\n<a class="capture-open" href="#share-card"><img src="\.\.\/captures\/web\/share-card\.ja\.png" alt="題・日付・モデルを入れて作った共有カード" width="778" height="900"/);
	assert.ok(ja.indexOf('id="capture-share-card"') > ja.indexOf('id="share"'), 'in the sharing section');
	assert.ok(fs.existsSync(path.join(out, 'captures/web/share-card.en.png')));
	assert.match(fs.readFileSync(path.join(out, 'help.css'), 'utf8'), /\.capture-tall img \{\s*max-width: min\(100%, 460px\);/);
});

test('a picture shown twice on a page gets its own overlay each time', () => {
	const helpDir = helpWithCaptures('twice', [{ screen: 'home', langs: ['ja', 'en'], alt: { ja: 'a', en: 'a' }, size: [1200, 750] }]);
	for (const lang of LANGS) {
		const file = sectionFile(helpDir, 'web/share', lang);
		fs.writeFileSync(file, `${fs.readFileSync(file, 'utf8')}\n{{capture:home}}\n`);
	}
	const { files } = render({ helpDir });
	const ja = files.get('ja/web.html');
	assert.match(ja, /id="home"/);
	assert.match(ja, /<div class="lightbox" id="home-2">[^\n]*href="#capture-home-2"/);
});

test('Markdown outside the supported set stops the build', () => {
	const bad = [
		['## s\n\n*single emphasis*', /single \* emphasis/],
		['## s\n\n<b>raw</b>', /raw HTML/],
		['## s\n\nsee <https://example.com>', /raw HTML and <autolinks>/],
		['## s\n\n---', /horizontal rules/],
		['## s\n\nTitle\n===', /horizontal rules and underlined headings/],
		['## s\n\n    indented code', /indented/],
		['## s\n\n##### deep', /level 5 headings/],
		['## s\n\n# top', /level 1 headings/],
		['## s\n\n## twice', /only one "## " heading/],
		['plain first', /starts with one "## " heading/],
		['## s\n\n[a](../SETUP.md)', /not allowed/],
		['## s\n\n[a](http://example.com)', /not allowed/],
		['## s\n\n> quoted text', /callout/],
		['## s\n\n> **Warning** text', /callout/],
		['## s\n\n```sh\nunclosed', /unclosed ``` fence/],
		['## s\n\n- item\ncontinued', /continuation line/],
		['## s\n\n| a | b |\n| c | d |', /second row of a table/],
		['## s\n\n| a | b |\n| --- | --- |\n| c |', /1 cells/],
		['## s\n\ntext {{capture:home}}', /not a supported placeholder/],
		['## s\n\n{{unknown:x}}', /not a supported placeholder/],
		['## s\n\n`{{ui:web:submitBtn}}`', /inside a code span/],
		['## s\n\n```\n{{ui:web:submitBtn}}\n```', /inside a code fence/],
		['## s\n\n[jump](#nowhere)', null],
		['## s\n\n![](assets/x.png)', /no alternative text/],
		['## s\n\n![x](https://example.com/x.png)', /must be a file under docs\/help\/assets/],
		['## s\n\nan \\* escape', /backslash escapes/]
	];
	for (const [text, pattern] of bad) {
		if (pattern === null) {
			// An anchor is checked against the whole page, not the section.
			const r = section(text);
			assert.deepEqual(r.anchors.map((a) => a.target), ['nowhere']);
			continue;
		}
		assert.throws(() => section(text), (e) => e instanceof HelpError && pattern.test(e.message), `${JSON.stringify(text)} should fail with ${pattern}`);
	}
	assert.throws(
		() => section('## s\n\n{{include:shared/x}}', { readInclude: () => ({ file: 'f.md', text: '## heading' }) }),
		/has no "## " heading/
	);
	assert.throws(
		() => section('## s\n\n{{include:shared/x}}', { readInclude: () => ({ file: 'f.md', text: '{{include:shared/y}}' }) }),
		/may not include another/
	);
});

test('the supported Markdown renders', () => {
	const r = section(
		[
			'## 題 {{ui:web:submitBtn}}',
			'',
			'本文の **太字** と `code` と [リンク](https://example.com) と {{ui:web:settingsButton}}。',
			'',
			'1. 一',
			'2. 二',
			'   - 入れ子',
			'',
			'   ```sh',
			'   echo hi',
			'   ```',
			'',
			'| 列 | 列 |',
			'| --- | :---: |',
			'| a | b |',
			'',
			'> **注意**',
			'> 気を付ける。',
			'',
			'### 小見出し',
			'',
			'{{include:shared/x}}'
		].join('\n')
	);
	assert.match(r.html, /<h2 id="s">題 <span class="ui">描画する<\/span><\/h2>/);
	assert.match(r.html, /<strong>太字<\/strong> と <code>code<\/code> と <a href="https:\/\/example\.com">リンク<\/a> と <span class="ui">設定<\/span>。/);
	assert.match(r.html, /<ol><li>一<\/li><li><p>二<\/p>\n<ul><li>入れ子<\/li><\/ul>\n<pre><code class="language-sh">echo hi<\/code><\/pre><\/li><\/ol>/);
	assert.match(r.html, /<th>列<\/th><th style="text-align:center">列<\/th>/);
	assert.match(r.html, /<aside class="callout callout-warn"><p class="callout-label">注意<\/p><p>気を付ける。<\/p><\/aside>/);
	assert.match(r.html, /<h3 id="s-1">小見出し<\/h3>\n<p>a fragment<\/p>/);
	assert.deepEqual(r.includes, ['shared/x']);
});

test('a key that is missing, or whose value is not a plain string, stops the build', () => {
	const ui = makeUiResolver(REPO_ROOT);
	assert.throws(() => ui('web', 'noSuchKeyAnywhere', 'ja', 'x.md'), /is not in web\/src\/lib\/i18n\/ja\.ts/);
	assert.throws(() => ui('web', 'settingsDbVacuumResult', 'ja', 'x.md'), /a function/);
	assert.throws(() => ui('web', 'chatgpt_connected', 'en', 'x.md'), /is not in/); // nested, not top level
	assert.throws(() => ui('ios', 'x', 'ja', 'x.md'), /unknown platform/);
	assert.throws(() => section('## s\n\n{{ui:web:noSuchKeyAnywhere}}'), /noSuchKeyAnywhere/);
});

test('the Android and Apple screen words resolve too, for the later pages', () => {
	const ui = makeUiResolver(REPO_ROOT);
	assert.equal(ui('android', 'database_startup_retry', 'ja', 'x'), '再試行');
	assert.equal(ui('android', 'database_startup_retry', 'en', 'x'), 'Try again');
	assert.equal(ui('android', 'app_name', 'ja', 'x'), 'inku'); // translatable="false" falls back to values/
	assert.throws(() => ui('android', 'no_such_string', 'ja', 'x'), /is not in android/);
	assert.equal(ui('apple', '続きから描く', 'ja', 'x'), '続きから描く');
	assert.equal(typeof ui('apple', '続きから描く', 'en', 'x'), 'string');
	assert.notEqual(ui('apple', '続きから描く', 'en', 'x'), '続きから描く');
	assert.equal(ui('apple', 'NSCameraUsageDescription', 'ja', 'x'), '撮った写真から作品を描きます。');
	assert.throws(() => ui('apple', '存在しない語の鍵', 'ja', 'x'), /is not in apple/);
});

test('pages.yml is read with a strict YAML subset', () => {
	assert.deepEqual(parseYamlSubset('a: 1\nb:\n  - x\n  - k: v\n    l: "q: r"\n'), { a: '1', b: ['x', { k: 'v', l: 'q: r' }] });
	assert.throws(() => parseYamlSubset('a: [1, 2]'), /flow collections/);
	assert.throws(() => parseYamlSubset('a:\n\t- x'), /not tabs/);
	assert.throws(() => parseYamlSubset('a: 1\na: 2'), /appears twice/);
	assert.throws(() => parseYamlSubset('a: b: c'), /may not contain ": "/);
});

test('the build clears only a folder it wrote', () => {
	const foreign = tmp('foreign');
	fs.writeFileSync(path.join(foreign, 'keep.txt'), 'mine');
	assert.throws(() => build({ outDir: foreign }), /refusing to clear/);
	assert.ok(fs.existsSync(path.join(foreign, 'keep.txt')));
	build({ outDir: built.out }); // its own folder is replaced
	assert.ok(fs.existsSync(path.join(built.out, 'ja/web.html')));
});

test('{{version}} becomes the release in web/APP_VERSION, and the setup pins the same release', () => {
	const version = readAppVersion(REPO_ROOT);
	assert.match(version, /^\d+\.\d+\.\d+$/);
	assert.equal(section('## s\n\n```sh\necho {{version}}\n```', { version: '2.15.600' }).html.includes('echo 2.15.600'), true);
	assert.throws(() => section('## s\n\nv{{version}}'), /needs the app version/);
	for (const lang of LANGS) {
		const html = fs.readFileSync(path.join(built.out, `${lang}/web.html`), 'utf8');
		assert.ok(html.includes(`https://raw.githubusercontent.com/oikawas/inku-lang/v${version}/deploy/docker-desktop/compose.yaml`), lang);
		assert.ok(html.includes(`INKU_IMAGE_TAG=${version}`), lang);
		assert.doesNotMatch(html, /git clone|--build|inku ChatGPT/, lang);
		// The ChatGPT sign-in is one button in the settings: no PC-side sign-in tools (the author, 2026-12-10).
		assert.doesNotMatch(html, /inku-chatgpt recipient|\buv\b|\bRust\b/, lang);
		assert.ok(html.includes('INKU_CHATGPT_CALLBACK_PORT='), lang);
	}
	const compose = fs.readFileSync(path.join(REPO_ROOT, 'deploy/docker-desktop/compose.yaml'), 'utf8');
	assert.match(compose, /image: ghcr\.io\/oikawas\/inku-api:\$\{INKU_IMAGE_TAG:-latest\}/);
	assert.match(compose, /image: ghcr\.io\/oikawas\/inku-web:\$\{INKU_IMAGE_TAG:-latest\}/);
	assert.match(compose, /INKU_SINGLE_USER: "1"/);
	assert.match(compose, /"\$\{INKU_WEB_PORT:-127\.0\.0\.1:5173\}:5173"/);
	assert.doesNotMatch(compose, /^\s*build:/m);
	// The sign-in's return port, on this PC's loopback only, with the same number inside.
	assert.match(compose, /"127\.0\.0\.1:\$\{INKU_CHATGPT_CALLBACK_PORT:-18455\}:\$\{INKU_CHATGPT_CALLBACK_PORT:-18455\}"/);
});

test('a screen word is a chip, and 「」 or ** written right around it stops the build', () => {
	assert.match(section('## s\n\n左の{{ui:web:settingsButton}}を押す。').html, /左の<span class="ui">設定<\/span>を押す。/);
	assert.match(section('## s\n\n| a |\n| --- |\n| {{ui:web:settingsButton}} |').html, /<td><span class="ui">設定<\/span><\/td>/);
	for (const text of [
		'「{{ui:web:settingsButton}}」を押す。',
		'「{{ui:web:settingsButton}}を押す」',
		'「設定 {{ui:web:settingsButton}}」',
		'Press **{{ui:web:settingsButton}}**.',
		'Press **{{ui:web:settingsButton}} now**.',
		'1. 「{{ui:web:settingsButton}}」',
		'> **注意**\n> **{{ui:web:settingsButton}}**'
	])
		assert.throws(() => section(`## s\n\n${text}`), (e) => e instanceof HelpError && /a screen word is shown as a chip/.test(e.message), text);
	// The sources hold no such mark: the build of the real pages passed above, and no file has one.
	for (const file of mdFiles()) assert.doesNotMatch(fs.readFileSync(file, 'utf8'), /「\{\{ui:|\{\{ui:[^{}]*\}\}」|\*\*\{\{ui:|\{\{ui:[^{}]*\}\}\*\*/, file);
	const css = fs.readFileSync(path.join(built.out, 'help.css'), 'utf8');
	// A chip keeps to one line while it fits, and never widens the column.
	assert.match(css, /\n\.ui \{[^}]*display: inline-block;[^}]*max-width: 100%;[^}]*overflow-wrap: anywhere;/);
});

test('the page opens with a card from pages.yml, and its sections are numbered in the contents and on the headings', () => {
	const { pages } = loadPages();
	for (const page of pages)
		for (const lang of LANGS) {
			const html = fs.readFileSync(path.join(built.out, `${lang}/${page.id}.html`), 'utf8');
			const esc = (t) => t.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
			const hero = html.match(/<header class="hero">([\s\S]*?)<\/header>/)[1];
			assert.ok(hero.includes(`<p class="eyebrow"${lang === 'en' ? '' : ' lang="en"'}>${esc(page.eyebrow[lang])}</p>`), `${lang} eyebrow`);
			assert.ok(hero.includes(`<h1>${esc(page.title[lang])}</h1>`), `${lang} title`);
			assert.ok(hero.includes(`<p class="hero-lead">${esc(page.lead[lang])}</p>`), `${lang} lead`);
			assert.ok(hero.includes(`<p class="flow">${page.flow[lang].map((x) => `<span>${esc(x)}</span>`).join('<i aria-hidden="true">→</i>')}</p>`), `${lang} flow`);
			const ids = page.sections.map((s) => s.split('/')[1]);
			const nav = [...html.matchAll(/<li><a href="#([^"]+)"><span class="nav-num" aria-hidden="true">(\d\d)<\/span>/g)].map((m) => [m[1], m[2]]);
			const heads = [...html.matchAll(/<section aria-labelledby="([^"]+)">\n<p class="eyebrow"[^>]*>([^<]+)<\/p>\n<h2 id="\1"><span class="num" aria-hidden="true">(\d\d)<\/span>/g)].map((m) => [m[1], m[2], m[3]]);
			const expected = ids.map((id, k) => [id, String(k + 1).padStart(2, '0')]);
			assert.deepEqual(nav, expected, `${lang} contents`);
			assert.deepEqual(heads, ids.map((id, k) => [id, page.eyebrows[k], String(k + 1).padStart(2, '0')]), `${lang} headings`);
			// The frame: the ☰ button opens the contents, which carry the language switch and the chip line;
			// the no-js mark is what help.js takes away, and the page reads without it.
			assert.match(html, /<body class="no-js">\n<div class="topbar">\n<button class="nav-toggle" type="button" aria-controls="nav" aria-expanded="false"/);
			assert.match(html, /<nav class="nav" id="nav"[^>]*>[\s\S]*<p class="lang-switch">[\s\S]*<span class="ui">[^<]+<\/span>[\s\S]*<\/nav>/);
			assert.match(html, /<main id="top">[\s\S]*<a class="back-top" href="#top"/);
		}
	assert.equal(pages[0].eyebrows.length, pages[0].sections.length);
	const js = fs.readFileSync(path.join(built.out, 'help.js'), 'utf8');
	assert.equal(js, fs.readFileSync(path.join(HELP_DIR, 'src/help.js'), 'utf8'));
	assert.match(js, /classList\.remove\('no-js'\)/);
	assert.match(js, /aria-expanded/);
	assert.match(js, /aria-current/);
});

test('pages.yml must give the opening card and an eyebrow for every section', () => {
	const yml = fs.readFileSync(path.join(SRC, 'pages.yml'), 'utf8');
	const broken = [
		[yml.replace(/\n {4}lead:\n {6}ja: [^\n]*\n {6}en: [^\n]*/, ''), /lead needs ja and en/],
		[yml.replace(/\n {8}- Share\n/, '\n'), /different number of steps/],
		[yml.replace('      - section: web/setup\n        eyebrow: Setup\n', '      - web/setup\n'), /- section: <folder>\/<name>/],
		[yml.replace('        eyebrow: Setup\n', ''), /web\/setup needs an eyebrow/]
	];
	for (const [text, pattern] of broken) {
		assert.notEqual(text, yml, `the test's edit for ${pattern} found nothing to change`);
		const helpDir = tmp('pages');
		fs.mkdirSync(path.join(helpDir, 'src'), { recursive: true });
		fs.writeFileSync(path.join(helpDir, 'src/pages.yml'), text);
		assert.throws(() => loadPages(helpDir), (e) => e instanceof HelpError && pattern.test(e.message), String(pattern));
	}
});

test('the logo is the app rail\'s rail-logo-inku, read from the app at build time', () => {
	const shape = readLogoShape(REPO_ROOT);
	const ts = fs.readFileSync(path.join(REPO_ROOT, LOGO_SOURCE), 'utf8');
	assert.ok(ts.includes(`"rail-logo-inku": ${JSON.stringify(shape)}`));
	// 15 squares on the 22 grid, one of them the vermilion of the seal.
	assert.equal((shape.match(/<rect /g) || []).length, 15);
	assert.equal((shape.match(/fill="#c44536"/g) || []).length, 1);
	for (const file of htmlFiles(built.out)) {
		const html = fs.readFileSync(file, 'utf8');
		assert.ok(html.includes(`<svg class="brand-logo" viewBox="0 0 22 22" aria-hidden="true" focusable="false">${shape}</svg>`), file);
		assert.ok(html.includes(`<svg class="hero-logo" viewBox="0 0 22 22" aria-hidden="true" focusable="false">${shape}</svg>`), file);
	}
});

test('{{ui:"<words>"}} is the same chip with the words written out, for words no Web key holds and for shared/', () => {
	assert.match(section('## s\n\n{{ui:"接続済み"}}と出る。').html, /<p><span class="ui">接続済み<\/span>と出る。<\/p>/);
	assert.match(section('## s\n\nPress {{ui:"A & <B>"}} and {{ui:web:settingsButton}}.').html, /Press <span class="ui">A &amp; &lt;B&gt;<\/span> and <span class="ui">設定<\/span>\./);
	for (const [text, pattern] of [
		['「{{ui:"接続済み"}}」と出る。', /a screen word is shown as a chip/],
		['When **{{ui:"Connected"}}** appears', /a screen word is shown as a chip/],
		['{{ui:""}}', /the words of \{\{ui:"<words>"\}\}/],
		['{{ui:" Connected"}}', /the words of \{\{ui:"<words>"\}\}/],
		['{{ui:"a"b"}}', /the words of \{\{ui:"<words>"\}\}/],
		['{{ui:Connected}}', /not a supported placeholder/]
	])
		assert.throws(() => section(`## s\n\n${text}`), (e) => e instanceof HelpError && pattern.test(e.message), text);
	// shared/ sections are written for every platform, so they name no platform's key.
	const shared = mdFiles().filter((f) => f.includes(`${path.sep}shared${path.sep}`));
	assert.ok(shared.length > 0);
	for (const file of shared) assert.doesNotMatch(fs.readFileSync(file, 'utf8'), /\{\{ui:[a-z]+:/, file);
	// Every source file has as many chips in Japanese as in English.
	const chips = (file) => (fs.readFileSync(file, 'utf8').match(/\{\{ui:/g) || []).length;
	for (const file of mdFiles().filter((f) => f.includes(`${path.sep}ja${path.sep}`))) {
		const en = file.replace(`${path.sep}ja${path.sep}`, `${path.sep}en${path.sep}`);
		assert.equal(chips(file), chips(en), path.relative(SRC, file));
	}
});

/** A repository root with only the Apple screen words: .strings, ui-reference.json and ServerTips.swift. */
function appleRoot(name, { serverTips } = {}) {
	const root = tmp(name);
	const write = (rel, text) => {
		fs.mkdirSync(path.dirname(path.join(root, rel)), { recursive: true });
		fs.writeFileSync(path.join(root, rel), text);
	};
	const strings = (pairs) => Object.entries(pairs).map(([k, v]) => `"${k}" = "${v}";`).join('\n');
	write(
		'apple/Sources/InkuUI/Resources/Localization/ja.lproj/Localizable.strings',
		`/* the app's sentences */\n${strings({ 続きから描く: '続きから描く', モデル一覧を更新: 'モデル一覧を更新', 合計: '合計', 保存: '保存', 'このMacに保存します。': 'このMacに保存します。', 'Y軸 %@px': 'Y軸 %@px' })}`
	);
	write(
		'apple/Sources/InkuUI/Resources/Localization/en.lproj/Localizable.strings',
		strings({ 続きから描く: 'Continue painting', モデル一覧を更新: 'Refresh model list', 合計: 'Sum', 保存: 'Keep', 'このMacに保存します。': 'Saved on this Mac.', 'Y軸 %@px': 'Y %@px' })
	);
	write('apple/Resources/iOS/Localization/ja.lproj/InfoPlist.strings', strings({ NSCameraUsageDescription: '撮った写真から描きます。' }));
	write('apple/Resources/iOS/Localization/en.lproj/InfoPlist.strings', strings({ NSCameraUsageDescription: 'Draws from a photo.' }));
	const copy = (lang, texts, dynamicTexts) => ({ texts, dynamicTexts, dynamicKeys: Object.keys(dynamicTexts) });
	write(
		APPLE_REFERENCE,
		JSON.stringify({
			schema: 'inku.apple-ui-reference.v1',
			copy: {
				ja: copy(
					'ja',
					{ settingsButton: '設定', settingsModelRefresh: 'モデル一覧を更新', totalLabel: '合計', saveButton: '保存', settingsServerHint: 'サーバーの設定です。', settingsModelsHint: 'モデルを管理します。', pluginNote: 'プラグイン %@ は無効です。' },
					{ imageFolderRun: '描く（%@ 枚）' }
				),
				en: copy(
					'en',
					{ settingsButton: 'Settings', settingsModelRefresh: 'Refresh models', totalLabel: 'Total', saveButton: 'Save', settingsServerHint: 'Server settings.', settingsModelsHint: 'Manages models.', pluginNote: 'Plugin %@ is off.' },
					{ imageFolderRun: 'Paint (%@)' }
				)
			}
		})
	);
	write(
		'apple/Sources/InkuUI/ServerTips.swift',
		serverTips ??
			[
				'public enum ServerTips {',
				'    private static let excludedKeys: Set<String> = [',
				'        "settingsServerHint", // a server control',
				'    ]',
				'    private static let adaptedKeys: [String: String] = [',
				'        "settingsModelsHint": "このMacに保存します。",',
				'    ]',
				'    private static let sharedLabels: Set<String> = [',
				'        "指示書を編集", "合計",',
				'    ]',
				'}'
			].join('\n')
	);
	return root;
}

test('{{ui:apple:<key>}} reads a .strings sentence, or a Web copy key from ui-reference.json, as the app does', () => {
	const ui = makeUiResolver(appleRoot('apple-words'));
	// A .strings key: the app's own sentence.
	assert.equal(ui('apple', '続きから描く', 'ja', 'x'), '続きから描く');
	assert.equal(ui('apple', '続きから描く', 'en', 'x'), 'Continue painting');
	assert.equal(ui('apple', 'NSCameraUsageDescription', 'en', 'x'), 'Draws from a photo.');
	// A Web copy key the app shows with webCopy("key", ...): ui-reference.json's texts.
	assert.equal(ui('apple', 'settingsButton', 'ja', 'x'), '設定');
	assert.equal(ui('apple', 'settingsButton', 'en', 'x'), 'Settings');
	// In English, a sentence the Web copy holds once shows the Web's English (ServerTips.localizedCopy):
	// 8 characters or more, or one of sharedLabels; a short word keeps its .strings English.
	assert.equal(ui('apple', 'モデル一覧を更新', 'en', 'x'), 'Refresh models');
	assert.equal(ui('apple', '合計', 'en', 'x'), 'Total');
	assert.equal(ui('apple', '保存', 'en', 'x'), 'Keep');
	// adaptedKeys: the app shows its own sentence for the key.
	assert.equal(ui('apple', 'settingsModelsHint', 'ja', 'x'), 'このMacに保存します。');
	assert.equal(ui('apple', 'settingsModelsHint', 'en', 'x'), 'Saved on this Mac.');
	// Not usable: excludedKeys, values with arguments in either source, and a missing key.
	for (const [key, pattern] of [
		['settingsServerHint', /shows its own words for it \(excludedKeys/],
		['pluginNote', /ui-reference\.json cannot be used: the value takes arguments/],
		['imageFolderRun', /ui-reference\.json cannot be used: the value takes arguments \(a function/],
		['Y軸 %@px', /Localization\/ja\.lproj.* cannot be used: the value takes arguments/],
		['存在しない語の鍵', /is not in apple\/.*\.lproj or apple\/Sources\/InkuUI\/Resources\/ui-reference\.json/]
	])
		assert.throws(() => ui('apple', key, 'ja', 'x.md'), (e) => e instanceof HelpError && pattern.test(e.message), key);
});

test('{{ui:apple:<key>}} stops on a key in both sources, and on a ServerTips.swift it cannot read', () => {
	const both = appleRoot('apple-both');
	const file = path.join(both, APPLE_REFERENCE);
	const ref = JSON.parse(fs.readFileSync(file, 'utf8'));
	ref.copy.ja.texts['続きから描く'] = '続きから描く';
	ref.copy.en.texts['続きから描く'] = 'Continue';
	fs.writeFileSync(file, JSON.stringify(ref));
	assert.throws(() => makeUiResolver(both)('apple', '続きから描く', 'ja', 'x'), /both a \.strings key and a Web copy key/);
	const broken = appleRoot('apple-tips', { serverTips: 'public enum ServerTips {}' });
	assert.throws(() => makeUiResolver(broken)('apple', 'settingsButton', 'ja', 'x'), /excludedKeys is not found/);
	assert.throws(() => readSwiftStringCollection('static let xs: Set<String> = [\n  "a", other,\n]', 'xs', 'f'), /other than string literals/);
	assert.deepEqual(readSwiftStringCollection('static let m: [String: String] = [\n  "a": "b", // note\n  "c": "d",\n]', 'm', 'f'), [['a', 'b'], ['c', 'd']]);
});

test('the real Apple sources resolve both kinds of key, as ui-reference.json and the .strings hold them', () => {
	const ui = makeUiResolver(REPO_ROOT);
	const ref = JSON.parse(fs.readFileSync(path.join(REPO_ROOT, APPLE_REFERENCE), 'utf8'));
	for (const lang of LANGS) {
		assert.equal(ui('apple', 'settingsButton', lang, 'x'), ref.copy[lang].texts.settingsButton);
		assert.equal(ui('apple', 'submitBtn', lang, 'x'), ref.copy[lang].texts.submitBtn);
	}
	assert.throws(() => ui('apple', 'settingsDbVacuumResult', 'ja', 'x'), /takes arguments/);
	assert.throws(() => ui('apple', 'noSuchKeyAnywhere', 'en', 'x'), /is not in apple/);
	// The help is rebuilt when the words it reads from the Apple app change.
	const workflow = fs.readFileSync(path.join(REPO_ROOT, '.github/workflows/help-pages.yml'), 'utf8');
	for (const rel of [APPLE_REFERENCE, 'apple/Sources/InkuUI/ServerTips.swift']) assert.ok(workflow.includes(`- "${rel}"`), rel);
	// The Web image builds the same pages, so its build stage keeps the Apple files at their places.
	const dockerfile = fs.readFileSync(path.join(REPO_ROOT, 'web/Dockerfile'), 'utf8');
	for (const rel of ['apple/Sources/InkuUI/Resources/Localization', 'apple/Resources/iOS/Localization', APPLE_REFERENCE, 'apple/Sources/InkuUI/ServerTips.swift'])
		assert.ok(dockerfile.includes(`\nCOPY ${rel} /repo/${rel}\n`), `web/Dockerfile: ${rel}`);
});

/** A copy of the help with a ready macOS page of one section that shows the home screen. */
function helpWithMacPage(name, captures) {
	const helpDir = tmp(name);
	fs.cpSync(HELP_DIR, helpDir, { recursive: true });
	// Without the real macOS page, its sections and its pictures: the test page takes their place.
	fs.rmSync(path.join(helpDir, 'src/macos'), { recursive: true, force: true });
	fs.rmSync(path.join(helpDir, 'captures/macos'), { recursive: true, force: true });
	const realLedger = JSON.parse(fs.readFileSync(path.join(helpDir, 'captures/captures.json'), 'utf8'));
	realLedger.captures = realLedger.captures.filter((c) => c.platform !== 'macos');
	fs.writeFileSync(path.join(helpDir, 'captures/captures.json'), JSON.stringify(realLedger));
	const yml = path.join(helpDir, 'src/pages.yml');
	const real = fs.readFileSync(yml, 'utf8');
	const cut = real.indexOf('  - id: macos\n    platform: macos\n');
	if (cut >= 0) fs.writeFileSync(yml, real.slice(0, cut));
	const page = [
		'  - id: macos',
		'    platform: macos',
		'    title:',
		'      ja: macOS 版',
		'      en: macOS',
		'    eyebrow:',
		'      ja: macOS',
		'      en: macOS',
		'    lead:',
		'      ja: 導入の手順。',
		'      en: How to set it up.',
		'    flow:',
		'      ja:',
		'        - 描く',
		'      en:',
		'        - Paint',
		'    sections:',
		'      - section: macos/start',
		'        eyebrow: Start',
		''
	].join('\n');
	const text = fs.readFileSync(yml, 'utf8').replace('  - id: macos\n    status: soon', '  - id: macos\n    status: ready');
	fs.writeFileSync(yml, `${text}${page}`);
	for (const [lang, body] of [['ja', '## 始める\n\n{{ui:apple:settingsButton}}を開く。\n\n{{capture:home}}\n'], ['en', '## Start\n\nOpen {{ui:apple:settingsButton}}.\n\n{{capture:home}}\n']]) {
		fs.mkdirSync(path.join(helpDir, `src/macos/${lang}`), { recursive: true });
		fs.writeFileSync(path.join(helpDir, `src/macos/${lang}/start.md`), body);
	}
	fs.mkdirSync(path.join(helpDir, 'captures/macos'), { recursive: true });
	for (const c of captures) for (const l of c.langs) fs.writeFileSync(path.join(helpDir, `captures/macos/${c.screen}.${l}.png`), pngHeader(1320, 880));
	const ledger = JSON.parse(fs.readFileSync(path.join(helpDir, 'captures/captures.json'), 'utf8'));
	ledger.captures.push(...captures.map((c) => ({ platform: 'macos', pages: ['macos'], procedure: c.screen, ...c })));
	fs.writeFileSync(path.join(helpDir, 'captures/captures.json'), JSON.stringify(ledger));
	return helpDir;
}

test('a macOS page shows its pictures with the macOS version and build they were shot on', () => {
	const helpDir = helpWithMacPage('mac', [
		{ screen: 'home', version: '1.1.675', build: '696', langs: ['ja', 'en'], alt: { ja: '制作の画面', en: 'The drawing screen' } },
		{ screen: 'settings', version: '1.1.676', build: '697', langs: ['ja'], alt: { ja: '設定' } }
	]);
	const out = tmp('mac-out');
	const result = build({ outDir: out, helpDir });
	const ja = fs.readFileSync(path.join(out, 'ja/macos.html'), 'utf8');
	const en = fs.readFileSync(path.join(out, 'en/macos.html'), 'utf8');
	assert.match(ja, /<img src="\.\.\/captures\/macos\/home\.ja\.png" alt="制作の画面" width="1320" height="880"/);
	// Only the pictures the page shows count; the Web page keeps its own line.
	assert.match(ja, /<p class="screens-version">v1\.1\.675 \/ Build 696 の画面<\/p>/);
	assert.match(en, /<p class="screens-version">Screens from v1\.1\.675 \/ Build 696<\/p>/);
	assert.match(ja, /<span class="ui">設定<\/span>を開く。/);
	assert.match(en, /Open <span class="ui">Settings<\/span>\./);
	assert.deepEqual(result.rendered.find((r) => r.page === 'macos' && r.lang === 'ja').versions, ['1.1.675']);
	const web = fs.readFileSync(path.join(out, 'ja/web.html'), 'utf8');
	assert.match(web, /<p class="screens-version">v2\.15\.\d+(〜v2\.15\.\d+)? の画面<\/p>/);
	assert.ok(fs.existsSync(path.join(out, 'captures/macos/home.en.png')));
	assert.match(fs.readFileSync(path.join(out, 'index.html'), 'utf8'), /href="ja\/macos\.html"/);

	// Two builds on the page: the line spans them, sorted by version and then build.
	for (const lang of LANGS) {
		const file = path.join(helpDir, `src/macos/${lang}/start.md`);
		fs.writeFileSync(file, `${fs.readFileSync(file, 'utf8')}\n{{capture:settings}}\n`);
	}
	const { files } = render({ helpDir });
	assert.match(files.get('ja/macos.html'), /<p class="screens-version">v1\.1\.675 \/ Build 696〜v1\.1\.676 \/ Build 697 の画面<\/p>/);
	assert.match(files.get('en/macos.html'), /<p class="screens-version">Screens from v1\.1\.675 \/ Build 696<\/p>/);
});

test('the ledger takes a build only as digits, and {{version}} stays on the Web page', () => {
	const bad = helpWithMacPage('mac-bad', [{ screen: 'home', version: '1.1.675', build: 696, langs: ['ja', 'en'], alt: { ja: 'a', en: 'a' } }]);
	assert.throws(() => render({ helpDir: bad }), /\(macos\/home\): build, when given, is the build number/);
	const helpDir = helpWithMacPage('mac-version', []);
	fs.writeFileSync(path.join(helpDir, 'src/macos/ja/start.md'), '## 始める\n\nv{{version}} を入れる。\n');
	assert.throws(() => render({ helpDir }), /\{\{version\}\} is the Web release \(web\/APP_VERSION\); the macos page does not use it/);
});

test('a page that names its public release shows it in the version line, and the ledger keeps the shot version and build', () => {
	const helpDir = helpWithMacPage('mac-release', [{ screen: 'home', version: '1.1.675', build: '696', langs: ['ja', 'en'], alt: { ja: '制作の画面', en: 'The drawing screen' } }]);
	const yml = path.join(helpDir, 'src/pages.yml');
	const plain = fs.readFileSync(yml, 'utf8');
	fs.writeFileSync(yml, plain.replace('    sections:\n      - section: macos/start', '    screensRelease: macOS 1.2.0\n    sections:\n      - section: macos/start'));
	const { files, rendered } = render({ helpDir });
	assert.match(files.get('ja/macos.html'), /<p class="screens-version">macOS 1\.2\.0 の画面<\/p>/);
	assert.match(files.get('en/macos.html'), /<p class="screens-version">Screens from macOS 1\.2\.0<\/p>/);
	assert.doesNotMatch(files.get('ja/macos.html'), /Build 696/);
	assert.deepEqual(rendered.find((r) => r.page === 'macos' && r.lang === 'ja').versions, ['1.1.675']);
	assert.equal(JSON.parse(fs.readFileSync(path.join(helpDir, 'captures/captures.json'), 'utf8')).captures.find((c) => c.platform === 'macos').build, '696');
	// The Web page keeps the versions its screens were shot on.
	assert.match(files.get('ja/web.html'), /<p class="screens-version">v2\.15\.\d+(〜v2\.15\.\d+)? の画面<\/p>/);

	// Without pictures there is no version line, release or not.
	const empty = path.join(helpDir, 'captures/captures.json');
	const ledger = JSON.parse(fs.readFileSync(empty, 'utf8'));
	fs.writeFileSync(empty, JSON.stringify({ captures: ledger.captures.filter((c) => c.platform !== 'macos') }));
	assert.doesNotMatch(render({ helpDir }).files.get('ja/macos.html'), /screens-version/);

	for (const bad of ['1.2.0', 'macOS 1.2', 'macOS  1.2.0', 'macOS 1.2.0 beta']) {
		fs.writeFileSync(yml, plain.replace('    sections:\n      - section: macos/start', `    screensRelease: ${bad}\n    sections:\n      - section: macos/start`));
		assert.throws(() => loadPages(helpDir), (e) => e instanceof HelpError && /screensRelease is a name and a version/.test(e.message), bad);
	}
});

test('the real macOS page names its release once, in pages.yml, over pictures shot on 1.1.675 / Build 696', () => {
	const page = loadPages().pages.find((p) => p.id === 'macos');
	assert.match(page.screensRelease, /^macOS \d+\.\d+\.\d+$/);
	for (const lang of LANGS) {
		const html = fs.readFileSync(path.join(built.out, `${lang}/macos.html`), 'utf8');
		const line = lang === 'ja' ? `${page.screensRelease} の画面` : `Screens from ${page.screensRelease}`;
		assert.ok(html.includes(`<p class="screens-version">${line}</p>`), lang);
		assert.doesNotMatch(html, /Build \d+/);
	}
	const shots = JSON.parse(fs.readFileSync(path.join(HELP_DIR, 'captures/captures.json'), 'utf8')).captures.filter((c) => c.platform === 'macos');
	assert.ok(shots.length);
	for (const c of shots) assert.deepEqual([c.version, c.build], ['1.1.675', '696'], c.screen);
});
