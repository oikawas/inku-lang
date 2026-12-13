import { readFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { strict as assert } from 'node:assert';

const wasm = await readFile(process.argv[2]);
const { instance } = await WebAssembly.instantiate(wasm, {});
const abi = instance.exports;
for (const [name, expected] of [
  ['w01', '4e169fe9a6b7bc9b9dbbfd31eb7f1997671a18fdbc4c479073deeb1c8837b6e2'],
  ['w02', '067f7f77bb8f8f880ff4268e9dc8d130be09a1113fc62d5c8ae84e2794a51f8b'],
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
