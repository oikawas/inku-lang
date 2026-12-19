import { existsSync, readFileSync, statSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const webRoot = join(dirname(fileURLToPath(import.meta.url)), '..');
const lock = JSON.parse(readFileSync(join(webRoot, 'package-lock.json'), 'utf8'));
const manifest = JSON.parse(readFileSync(join(webRoot, 'static/licenses/manifest.json'), 'utf8'));

const files = new Set(['inku-MIT.txt']);
for (const [name, notice] of Object.entries(manifest.packages)) {
	const version = lock.packages[`node_modules/${name}`]?.version;
	if (version !== notice.version) {
		throw new Error(`${name}: notice covers ${notice.version}, lock has ${version ?? 'no entry'}`);
	}
	files.add(notice.file);
}

files.add('README.txt');
files.add('manifest.json');
if (!existsSync(join(webRoot, 'build/client/licenses'))) {
	throw new Error('Built license notices are missing; run npm run build in web before verifying.');
}
for (const directory of ['static/licenses', 'build/client/licenses']) {
	for (const file of files) {
		const path = join(webRoot, directory, file);
		if (statSync(path).size === 0) throw new Error(`empty license notice: ${path}`);
	}
}
