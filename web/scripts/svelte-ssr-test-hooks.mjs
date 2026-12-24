// Lets `node --test` render the app's real components to HTML.
//
// Importing this file adds the three steps Vite does for the app: `$lib/` names,
// `.svelte` components, and rune modules (`.svelte.ts`). Components are compiled
// for the server, so a test reads what a page shows without a browser. Handlers
// and effects do not run there. Import it before importing a component.
import { existsSync, readFileSync, statSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { compile, compileModule } from 'svelte/compiler';
import ts from 'typescript';

const LIB = new URL('../src/lib/', import.meta.url);
const isFile = (url) => existsSync(url) && statSync(url).isFile();

registerHooks({
	resolve(specifier, context, nextResolve) {
		const own = specifier.startsWith('$lib/') ? new URL(specifier.slice(5), LIB)
			: specifier.startsWith('.') && context.parentURL?.startsWith('file:') ? new URL(specifier, context.parentURL) : null;
		if (own) for (const url of [own, new URL(own.href + '.ts'), new URL(own.href + '/index.ts')]) {
			if (isFile(url)) return nextResolve(url.href, context);
		}
		return nextResolve(specifier, context);
	},
	load(url, context, nextLoad) {
		if (!url.startsWith(LIB.href)) return nextLoad(url, context);
		if (url.endsWith('.css')) return { format: 'module', source: '', shortCircuit: true };
		const filename = new URL(url).pathname;
		if (url.endsWith('.svelte')) {
			return { format: 'module', shortCircuit: true, source: compile(readFileSync(filename, 'utf8'), { filename, generate: 'server' }).js.code };
		}
		if (url.endsWith('.svelte.ts')) {
			const js = ts.transpileModule(readFileSync(filename, 'utf8'), {
				compilerOptions: { target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext }
			}).outputText;
			return { format: 'module', shortCircuit: true, source: compileModule(js, { filename: filename.slice(0, -3) + '.js', generate: 'server' }).js.code };
		}
		return nextLoad(url, context);
	}
});
