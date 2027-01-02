// T-DET-3 and T-RT-2 on wasm32: the synthesizer built for the browser gives
// the samples whose SHA-256 is frozen in
// inku-onpu/tests/fixtures/onpu/pcm_sha256.json (the same file the native
// test reads), and renders the worst case faster than real time, played by
// the heaviest voice of each of the ten methods (worst_methods.json, as the
// native T-RT-2). A seek sounds as rendering through to the same place.
//
//   cargo build --locked -p inku-onpu-wasm --release --target wasm32-unknown-unknown
//   node crates/inku-onpu-wasm/tests/node/run.mjs target/wasm32-unknown-unknown/release/inku_onpu_wasm.wasm
//
// Only Node's own modules; exits 1 on a mismatch.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const WORST_FACTOR = 5; // PLAN §14 T-RT-2 for wasm32
const CHUNK = 24000; // half a second, as the Web Worker asks

const wasmPath = process.argv[2];
if (!wasmPath) {
  console.error("usage: node run.mjs <inku_onpu_wasm.wasm>");
  process.exit(2);
}
const onpu = join(dirname(fileURLToPath(import.meta.url)), "../../../inku-onpu");
const fixtures = join(onpu, "tests/fixtures/onpu");
const engine = readFileSync(join(onpu, "src/types.rs"), "utf8").match(/pub const ONPU_ENGINE_VERSION: u32 = (\d+);/)?.[1];
if (!engine) throw new Error("cannot read ONPU_ENGINE_VERSION from inku-onpu");
const { instance } = await WebAssembly.instantiate(readFileSync(wasmPath), {});
const abi = instance.exports;
const memory = () => new Uint8Array(abi.memory.buffer);

function lastError() {
  const cap = 512;
  const pointer = abi.onpu_alloc(cap);
  const length = Math.min(abi.onpu_last_error(pointer, cap), cap);
  const text = new TextDecoder().decode(memory().slice(pointer, pointer + length));
  abi.onpu_dealloc(pointer, cap);
  return text;
}

function synth(name, json = readFileSync(join(fixtures, `${name}.json`))) {
  const edition = JSON.parse(json).engine_version;
  if (edition !== Number(engine)) throw new Error(`${name}: the Onpu is of engine ${edition}, the core of ${engine}`);
  const pointer = abi.onpu_alloc(json.length);
  memory().set(json, pointer);
  const handle = abi.onpu_synth_new(pointer, json.length);
  abi.onpu_dealloc(pointer, json.length);
  if (handle === 0) throw new Error(`${name}: ${lastError()}`);
  return handle;
}

function render(handle, frames, hash) {
  for (let done = 0; done < frames; ) {
    const count = Math.min(CHUNK, frames - done);
    const pointer = abi.onpu_synth_render(handle, count);
    // f32 little-endian bytes, as Rust's to_le_bytes (wasm memory is little-endian).
    hash?.update(memory().subarray(pointer, pointer + 8 * count));
    done += count;
  }
}

let failed = 0;
const goldens = JSON.parse(readFileSync(join(fixtures, "pcm_sha256.json"), "utf8"));
for (const golden of goldens) {
  const handle = synth(golden.name);
  const hash = createHash("sha256");
  render(handle, golden.frames, hash);
  abi.onpu_synth_free(handle);
  const actual = hash.digest("hex");
  const same = actual === golden.sha256;
  if (!same) failed += 1;
  console.log(`${same ? "ok  " : "DIFF"} ${golden.name} ${golden.frames} frames ${actual}`);
}

{
  // As the Worker seeks: its first chunk, then a place two minutes on.
  const target = 120 * 48000 + 77;
  const [through, sought] = [synth("w10"), synth("w10")];
  render(through, target, null);
  render(sought, CHUNK, null);
  abi.onpu_synth_seek(sought, target);
  const [expected, heard] = [through, sought].map((handle) => {
    const pointer = abi.onpu_synth_render(handle, 4 * 48000);
    const samples = new Float32Array(abi.memory.buffer, pointer, 8 * 48000).slice();
    abi.onpu_synth_free(handle);
    return samples;
  });
  let off = 0;
  let sound = 0;
  for (let index = 0; index < expected.length; index += 1) {
    off += (heard[index] - expected[index]) ** 2;
    sound += expected[index] ** 2;
  }
  const decibels = 10 * Math.log10(off / sound);
  const near = decibels < -110;
  if (!near) failed += 1;
  console.log(`${near ? "ok  " : "DIFF"} w10 from 120 s by a seek: ${decibels.toFixed(1)} dB off a render through`);
}

const seconds = 60;
const worst = JSON.parse(readFileSync(join(fixtures, "worst_48.json"), "utf8"));
const methods = JSON.parse(readFileSync(join(fixtures, "worst_methods.json"), "utf8"));
for (const method of methods) {
  for (const layer of worst.layers) {
    if (layer.procedural === null) layer.voice_id = method.voice;
  }
  const handle = synth("worst_48", Buffer.from(JSON.stringify(worst)));
  const started = performance.now();
  render(handle, seconds * 48000, null);
  const factor = seconds / ((performance.now() - started) / 1000);
  abi.onpu_synth_free(handle);
  console.log(`worst_48 as ${method.algorithm} (${method.voice}): ${factor.toFixed(1)}x real time (threshold ${WORST_FACTOR}x)`);
  if (factor <= WORST_FACTOR) failed += 1;
}

if (failed > 0) {
  console.error(`${failed} failure(s)`);
  process.exit(1);
}
console.log(`wasm32: ${goldens.length} PCM digests match`);
