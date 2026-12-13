import { readFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { strict as assert } from 'node:assert';

const wasm = await readFile(process.argv[2]);
const { instance } = await WebAssembly.instantiate(wasm, {});
const abi = instance.exports;
for (const [name, expected] of [
  ['w01', 'ed0047f6a67016d96fc03bd52edca28c2d66d79b7cd2b23fdeb1fa8e81efa3b7'],
  ['w02', '2cb3075a8baa8ef3b8dfb0ab8c341515bd16b3462d9455b892c84cb0462d869e'],
]) {
  const json = await readFile(new URL(`../../../inku-onpu/tests/fixtures/onpu/${name}.json`, import.meta.url));
  const input = abi.onpu_alloc(json.length);
  new Uint8Array(abi.memory.buffer).set(json, input);
  const pointer = abi.onpu_steady_cycle_wav(input, json.length);
  assert.notEqual(pointer, 0);
  const wav = new Uint8Array(abi.memory.buffer, pointer, abi.onpu_wav_len());
  const digest = createHash('sha256').update(wav).digest('hex');
  assert.equal(digest, expected, name);
  console.log(name, digest);
  abi.onpu_dealloc(input, json.length);
}
