#!/usr/bin/env node
// Builds the Onpu synthesizer for the browser and places it where the Web
// serves it (music-core S5, PLAN §12.1).
//
//   node web/scripts/build-onpu-wasm.mjs                  build and write
//   node web/scripts/build-onpu-wasm.mjs --check-current  only check (CI; no Rust needed)
//
// Writes web/static/onpu/<source hash, 8 hex>/
//   inku_onpu.wasm          release wasm32 build, its `name` section removed
//   onpu-worker.js          copied from web/scripts/onpu-worker.js
//   THIRD_PARTY_NOTICES.txt the licences of the crates linked into the wasm
//   provenance.json         the source hash, the version the synthesizer reads,
//                           and the SHA-256 of the three files above
// and web/src/lib/features/onpu/build.generated.ts, which tells the page that
// directory and the version to compare an Onpu against.
//
// The directory is named by the hash of the sources that make the wasm, so a
// browser never plays an old cached synthesizer against a new Onpu. The hash
// covers only the Onpu crates, the toolchain, this build's own two files, and
// of core/Cargo.lock only the [[package]] entries of the crates in the wasm's
// dependency tree -- not the whole of core, which other roles change daily,
// nor the rest of the lock file. The build finds that tree with `cargo
// metadata` (inku-onpu-wasm on wasm32; normal and build dependencies, proc
// macros included, since they shape the code) and records it in
// provenance.json as `lock_packages`; the check reads it back from there, so
// it needs no Rust. A crate that joins or leaves the tree changes the entry of
// the crate that depends on it, or an Onpu crate's Cargo.toml, so it is seen.
//
// --check-current fails when those sources no longer match provenance.json,
// when a file under the directory is not the one provenance.json names, or
// when another directory is left beside it. Rebuild with this script then.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const WEB = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const PRODUCT = resolve(WEB, '..');
const STATIC_ROOT = join(WEB, 'static/onpu');
const GENERATED = join(WEB, 'src/lib/features/onpu/build.generated.ts');
const WORKER_SOURCE = join(WEB, 'scripts/onpu-worker.js');
const TARGET = 'wasm32-unknown-unknown';
const TARGET_DIR = join(PRODUCT, 'core/target/onpu-web');
const SOURCES = [
	'core/crates/inku-score',
	'core/crates/inku-onpu',
	'core/crates/inku-onpu-wasm',
	'core/rust-toolchain.toml',
	'web/scripts/build-onpu-wasm.mjs',
	'web/scripts/onpu-worker.js'
];
const LOCK = join(PRODUCT, 'core/Cargo.lock');
const FILES = ['inku_onpu.wasm', 'onpu-worker.js', 'THIRD_PARTY_NOTICES.txt'];

const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');
const git = (...args) => execFileSync('git', ['-C', PRODUCT, ...args], { encoding: 'utf8' });

/** Cargo.lock's [[package]] entries by `name@version`, each its exact text. */
export function lockEntries(lockText) {
	const entries = new Map();
	for (const block of lockText.split(/^\[\[package\]\]\n/m).slice(1)) {
		const name = block.match(/^name = "([^"]+)"$/m)?.[1];
		const version = block.match(/^version = "([^"]+)"$/m)?.[1];
		if (name && version) entries.set(`${name}@${version}`, block.trimEnd());
	}
	return entries;
}

/**
 * The SHA-256 of the sources: the files under SOURCES, then the lock entries
 * of `lockPackages` (`name@version`). A listed package missing from the lock
 * is a change of the tree, and throws.
 */
export function sourceHash(lockPackages, lockText = readFileSync(LOCK, 'utf8')) {
	const paths = git('ls-files', '--cached', '--others', '--exclude-standard', '--', ...SOURCES)
		.split('\n')
		.filter(Boolean)
		.filter((path) => existsSync(join(PRODUCT, path)))
		.sort();
	const hash = createHash('sha256');
	for (const path of paths) {
		hash.update(path + '\0');
		hash.update(readFileSync(join(PRODUCT, path)));
		hash.update('\0');
	}
	const entries = lockEntries(lockText);
	for (const key of [...lockPackages].sort()) {
		const entry = entries.get(key);
		if (entry === undefined) throw new Error(`core/Cargo.lock has no ${key}: the wasm's dependencies changed`);
		hash.update(`core/Cargo.lock#${key}\0`);
		hash.update(entry);
		hash.update('\0');
	}
	return { sha256: hash.digest('hex'), files: paths.length, lockPackages: lockPackages.length };
}

/** The values the synthesizer checks an Onpu against (`Synth::new`). */
function synthesizerVersion() {
	const types = readFileSync(join(PRODUCT, 'core/crates/inku-onpu/src/types.rs'), 'utf8');
	const voices = readFileSync(join(PRODUCT, 'core/crates/inku-onpu/src/voices.rs'), 'utf8');
	const schema = types.match(/pub const ONPU_SCHEMA: &str = "([^"]+)";/)?.[1];
	const engine = types.match(/pub const ONPU_ENGINE_VERSION: u32 = (\d+);/)?.[1];
	const voicesSha = voices.match(/pub const VOICES_ASSET_SHA256: &str =\s*"([0-9a-f]{64})";/)?.[1];
	const sampleRate = types.match(/pub const SAMPLE_RATE: u32 = ([\d_]+);/)?.[1];
	if (!schema || !engine || !voicesSha || !sampleRate) throw new Error('cannot read the Onpu version constants from inku-onpu');
	const asset = sha256(readFileSync(join(PRODUCT, 'core/crates/inku-onpu/assets/onpu-voices-v1.json')));
	if (asset !== voicesSha) throw new Error(`VOICES_ASSET_SHA256 ${voicesSha} is not the asset's ${asset}`);
	return { schema, engineVersion: Number(engine), voicesAssetSha256: voicesSha, sampleRate: Number(sampleRate.replaceAll('_', '')) };
}

function generatedModule(directory, version) {
	return [
		'// Generated by web/scripts/build-onpu-wasm.mjs; do not edit.',
		'// Where the Onpu synthesizer is served, and the Onpu it can play.',
		'export const ONPU_WEB_BUILD = {',
		`\tdirectory: 'onpu/${directory}',`,
		`\tschema: '${version.schema}',`,
		`\tengineVersion: ${version.engineVersion},`,
		`\tvoicesAssetSha256: '${version.voicesAssetSha256}',`,
		`\tsampleRate: ${version.sampleRate}`,
		'} as const;',
		''
	].join('\n');
}

/** Read one unsigned LEB128 at `offset`; [value, next offset]. */
function leb(bytes, offset) {
	let value = 0;
	let shift = 0;
	for (;;) {
		const byte = bytes[offset++];
		value += (byte & 0x7f) * 2 ** shift;
		if ((byte & 0x80) === 0) return [value, offset];
		shift += 7;
	}
}

/** The module without its custom section `name` (function names, 64 KB). */
export function withoutNameSection(bytes) {
	if (bytes.length < 8 || bytes.readUInt32LE(0) !== 0x6d736100) throw new Error('not a wasm module');
	const kept = [bytes.subarray(0, 8)];
	let removed = 0;
	for (let offset = 8; offset < bytes.length; ) {
		const start = offset;
		const id = bytes[offset++];
		const [size, body] = leb(bytes, offset);
		const end = body + size;
		let drop = false;
		if (id === 0) {
			const [nameLength, nameStart] = leb(bytes, body);
			drop = bytes.subarray(nameStart, nameStart + nameLength).toString('utf8') === 'name';
		}
		if (drop) removed += 1;
		else kept.push(bytes.subarray(start, end));
		offset = end;
	}
	if (removed !== 1) throw new Error(`expected one name section, found ${removed}`);
	return Buffer.concat(kept);
}

function rust(args, env = {}) {
	return execFileSync(join(PRODUCT, 'scripts/rust-toolchain.sh'), args, {
		cwd: PRODUCT,
		env: { ...process.env, ...env },
		encoding: 'utf8',
		maxBuffer: 64 << 20,
		stdio: ['ignore', 'pipe', 'inherit']
	});
}

function wasmMetadata() {
	return JSON.parse(rust(['metadata', '--locked', '--offline', '--format-version', '1', '--filter-platform', TARGET]));
}

/** `name@version` of every crate that goes into building the wasm (not dev). */
function wasmLockPackages(metadata) {
	const packages = new Map(metadata.packages.map((pkg) => [pkg.id, pkg]));
	const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
	const root = metadata.packages.find((pkg) => pkg.name === 'inku-onpu-wasm' && !pkg.source);
	if (!root) throw new Error('inku-onpu-wasm is not in the workspace');
	const seen = new Set();
	const queue = [root.id];
	while (queue.length > 0) {
		const id = queue.shift();
		if (seen.has(id)) continue;
		seen.add(id);
		for (const dep of nodes.get(id)?.deps ?? []) {
			if (dep.dep_kinds.some((kind) => kind.kind !== 'dev')) queue.push(dep.pkg);
		}
	}
	return [...seen].map((id) => `${packages.get(id).name}@${packages.get(id).version}`).sort();
}

/** The licence texts of every non-workspace crate linked into the wasm. */
function notices(metadata) {
	const packages = new Map(metadata.packages.map((pkg) => [pkg.id, pkg]));
	const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
	const root = metadata.packages.find((pkg) => pkg.name === 'inku-onpu-wasm' && !pkg.source);
	if (!root) throw new Error('inku-onpu-wasm is not in the workspace');
	// A proc-macro (serde_derive) runs in the compiler and is not linked; nor
	// are the crates it alone pulls in.
	const procMacro = (pkg) => pkg.targets.every((target) => target.kind.includes('proc-macro'));
	const seen = new Set();
	const queue = [root.id];
	while (queue.length > 0) {
		const id = queue.shift();
		if (seen.has(id) || procMacro(packages.get(id))) continue;
		seen.add(id);
		for (const dep of nodes.get(id)?.deps ?? []) {
			if (dep.dep_kinds.some((kind) => kind.kind === null)) queue.push(dep.pkg);
		}
	}
	const linked = [...seen]
		.map((id) => packages.get(id))
		.filter((pkg) => pkg.source)
		.sort((a, b) => a.name.localeCompare(b.name));
	const parts = ['Third-party software in the Onpu synthesizer (inku_onpu.wasm)\n', readFileSync(join(PRODUCT, 'LICENSE'), 'utf8')];
	for (const pkg of linked) {
		const directory = dirname(pkg.manifest_path);
		const files = readdirSync(directory).filter((name) => /^(LICENSE|LICENCE|COPYING|NOTICE)([-_.]|$)/i.test(name)).sort();
		if (files.length === 0) throw new Error(`no licence text in ${pkg.name} ${pkg.version}`);
		for (const name of files) {
			parts.push(`\n===== ${pkg.name} ${pkg.version} (${pkg.license}) / ${name} =====\n`, readFileSync(join(directory, name), 'utf8'));
		}
	}
	return parts.join('\n');
}

function build() {
	const metadata = wasmMetadata();
	const lockPackages = wasmLockPackages(metadata);
	const source = sourceHash(lockPackages);
	const version = synthesizerVersion();
	const cargoHome = process.env.CARGO_HOME || join(homedir(), '.cargo');
	const rustupHome = process.env.RUSTUP_HOME || join(homedir(), '.rustup');
	// The wasm keeps the source paths of its panic locations. Without these
	// it would carry this machine's home directory.
	const remap = [`${cargoHome}=/cargo`, `${rustupHome}=/rustup`, `${PRODUCT}=/inku`]
		.map((pair) => `--remap-path-prefix=${pair}`)
		.join(' ');
	rust(['build', '--locked', '-p', 'inku-onpu-wasm', '--release', '--target', TARGET, '--target-dir', TARGET_DIR], {
		CARGO_INCREMENTAL: '0',
		CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS: remap
	});
	const built = readFileSync(join(TARGET_DIR, TARGET, 'release/inku_onpu_wasm.wasm'));
	const wasm = withoutNameSection(built);
	for (const leak of [homedir(), PRODUCT]) {
		if (wasm.includes(Buffer.from(leak))) throw new Error(`the wasm still names ${leak}`);
	}

	const directory = source.sha256.slice(0, 8);
	const out = join(STATIC_ROOT, directory);
	rmSync(STATIC_ROOT, { recursive: true, force: true });
	mkdirSync(out, { recursive: true });
	writeFileSync(join(out, 'inku_onpu.wasm'), wasm);
	copyFileSync(WORKER_SOURCE, join(out, 'onpu-worker.js'));
	writeFileSync(join(out, 'THIRD_PARTY_NOTICES.txt'), notices(metadata));
	const toolchain = readFileSync(join(PRODUCT, 'core/rust-toolchain.toml'), 'utf8').match(/channel\s*=\s*"([^"]+)"/)?.[1] ?? null;
	const provenance = {
		source_sha256: source.sha256,
		source_files: source.files,
		source_paths: SOURCES,
		lock_packages: lockPackages,
		toolchain,
		...Object.fromEntries(Object.entries(version).map(([key, value]) => [key.replace(/[A-Z]/g, (c) => `_${c.toLowerCase()}`), value])),
		wasm_bytes: wasm.length,
		wasm_bytes_before_name_removal: built.length,
		files: Object.fromEntries(FILES.map((name) => [name, sha256(readFileSync(join(out, name)))]))
	};
	writeFileSync(join(out, 'provenance.json'), JSON.stringify(provenance, null, 2) + '\n');
	mkdirSync(dirname(GENERATED), { recursive: true });
	writeFileSync(GENERATED, generatedModule(directory, version));
	console.log(`wrote ${relative(PRODUCT, out)} (wasm ${wasm.length} bytes, ${built.length} before the name section went)`);
}

/** What is out of date, in words; empty when the served build is current. */
export function checkProblems(lockText = readFileSync(LOCK, 'utf8')) {
	const problems = [];
	const present = existsSync(STATIC_ROOT) ? readdirSync(STATIC_ROOT) : [];
	if (present.length !== 1) {
		problems.push(`web/static/onpu/ holds ${present.length} builds, not one`);
		return problems;
	}
	const provenancePath = join(STATIC_ROOT, present[0], 'provenance.json');
	if (!existsSync(provenancePath)) return [`web/static/onpu/${present[0]}/provenance.json is missing`];
	const provenance = JSON.parse(readFileSync(provenancePath, 'utf8'));
	let source;
	try {
		source = sourceHash(provenance.lock_packages ?? [], lockText);
	} catch (error) {
		return [error.message];
	}
	const directory = source.sha256.slice(0, 8);
	const out = join(STATIC_ROOT, directory);
	if (present[0] !== directory || provenance.source_sha256 !== source.sha256) {
		problems.push(`web/static/onpu/${present[0]} was built from other sources (now ${directory})`);
	} else {
		for (const name of FILES) {
			const path = join(out, name);
			if (!existsSync(path)) problems.push(`${name} is missing`);
			else if (sha256(readFileSync(path)) !== provenance.files?.[name]) problems.push(`${name} is not the file provenance.json names`);
		}
	}
	const version = synthesizerVersion();
	const expected = generatedModule(directory, version);
	if (!existsSync(GENERATED) || readFileSync(GENERATED, 'utf8') !== expected) {
		problems.push(`${relative(PRODUCT, GENERATED)} does not name the current build`);
	}
	return problems;
}

function check() {
	const problems = checkProblems();
	if (problems.length > 0) {
		for (const problem of problems) console.error(`onpu wasm: ${problem}`);
		console.error('Rebuild with: node web/scripts/build-onpu-wasm.mjs');
		process.exit(1);
	}
	console.log(`onpu wasm is current (web/static/onpu/${readdirSync(STATIC_ROOT)[0]})`);
}

if (resolve(fileURLToPath(import.meta.url)) === resolve(process.argv[1] ?? '')) {
	if (process.argv.includes('--check-current')) check();
	else build();
}
