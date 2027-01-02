// Builds the exhibition as one page for a shell to show (src/exhibit-page).
// It follows installation.json and onpu/build.generated.ts by import, so a new
// drawing version needs no change here. The shell serves this output and, from
// the same root, static/experimental/ddl-3d/<build>/ and static/onpu/<hash>/.
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig, type Plugin } from 'vite';
// @ts-expect-error Node built-in types are unavailable in the browser package.
import { existsSync, readFileSync, readdirSync } from 'node:fs';
// @ts-expect-error Node built-in types are unavailable in the browser package.
import { fileURLToPath } from 'node:url';
import { ONPU_WEB_BUILD } from './src/lib/features/onpu/build.generated.ts';
import installation from './src/lib/features/experimental-3d/installation.json' with { type: 'json' };
import { pageStyles } from './src/exhibit-page/pageStyles.ts';
// @ts-expect-error A plain Node script without declarations.
import { sourceHash, viewerEngineVersion } from './scripts/exhibit-source.mjs';

const path = (relative: string): string => fileURLToPath(new URL(relative, import.meta.url));

function exhibitParts(): Plugin {
	const styles = 'virtual:page-styles.css', page = path('./src/routes/+page.svelte');
	return {
		name: 'inku-exhibit-parts',
		enforce: 'pre',
		resolveId(source, importer) {
			if (source === styles) return '\0' + styles;
			if (source === './movie' && importer?.includes('MoviePanel.svelte')) return path('./src/exhibit-page/movie-absent.ts');
			return null;
		},
		load(id) {
			if (id !== '\0' + styles) return null;
			this.addWatchFile(page);
			return pageStyles(readFileSync(page, 'utf-8'));
		}
	};
}

/** Writes what the page was made from, into the page and beside it. */
function exhibitSources(): Plugin {
	const web = path('./');
	let hash = '', sources: string[] = [];
	return {
		name: 'inku-exhibit-sources',
		buildEnd() {
			const bundled = [...this.getModuleIds()].map(id => id.split('?')[0])
				.filter(id => id.startsWith(web) && !id.includes('/node_modules/'))
				.map(id => id.slice(web.length));
			sources = [...new Set([...bundled, 'src/exhibit-page/index.html', 'src/exhibit-page/pageStyles.ts',
				'src/routes/+page.svelte', 'vite.exhibit.config.ts', 'svelte.config.js', 'package-lock.json'])].sort();
			hash = sourceHash(sources);
		},
		transformIndexHtml: {
			order: 'post',
			handler: () => [{ tag: 'meta', attrs: { name: 'inku-exhibit-source', content: hash }, injectTo: 'head' }]
		},
		async generateBundle() {
			this.emitFile({
				type: 'asset',
				fileName: 'exhibit.json',
				source: JSON.stringify({
					sourceHash: hash,
					viewer: { url: installation.viewerUrl, engineVersion: await viewerEngineVersion(installation.viewerUrl) },
					onpu: ONPU_WEB_BUILD,
					sources
				}, null, 2) + '\n'
			});
		}
	};
}

/** The licences of the packages the page's scripts carry, in the viewer's form
 * (`===== <name> <version> (<licence>) / <file> =====`), for a shell's notices. */
function exhibitNotices(): Plugin {
	const read = (file: string): string => readFileSync(file, 'utf-8');
	return {
		name: 'inku-exhibit-notices',
		generateBundle(_, bundle) {
			const packages = new Set<string>();
			for (const output of Object.values(bundle)) {
				if (output.type !== 'chunk') continue;
				for (const id of output.moduleIds) {
					const found = /^(?!\0)(.*\/node_modules\/(?:@[^/]+\/)?[^/]+)\//.exec(id);
					if (found) packages.add(found[1]);
				}
			}
			const sections = [...packages].sort().map(folder => {
				const { name, version, license } = JSON.parse(read(folder + '/package.json'));
				const file = (readdirSync(folder) as string[]).find(entry => /^licen[cs]e(\.(md|txt))?$/i.test(entry));
				if (!license || !file || !existsSync(folder + '/' + file)) throw Error(`no licence for ${name}`);
				return `===== ${name} ${version} (${license}) / ${file} =====\n\n${read(folder + '/' + file).trim()}\n`;
			});
			this.emitFile({
				type: 'asset',
				fileName: 'THIRD_PARTY_NOTICES.txt',
				source: "Third-party software in the exhibition page\n\n" + sections.join('\n\n')
			});
		}
	};
}

export default defineConfig({
	root: path('./src/exhibit-page'),
	base: './',
	publicDir: false,
	plugins: [exhibitParts(), exhibitSources(), exhibitNotices(), svelte({ configFile: path('./svelte.config.js') })],
	resolve: {
		alias: { $lib: path('./src/lib'), '$app/paths': path('./src/exhibit-page/paths.ts') }
	},
	build: {
		outDir: path('./build-exhibit'),
		emptyOutDir: true,
		assetsInlineLimit: 0,
		modulePreload: { polyfill: false }
	}
});
