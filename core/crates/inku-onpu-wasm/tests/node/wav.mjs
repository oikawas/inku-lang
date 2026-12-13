import { readFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { strict as assert } from 'node:assert';

const wasm = await readFile(process.argv[2]);
const { instance } = await WebAssembly.instantiate(wasm, {});
const abi = instance.exports;
for (const [name, expected] of [
  ['w01', '94b6c84e19a59f625a14984bc103c3e5f102ea535092f4d0eb34d5c89943dde5'],
  ['w02', '4701d5e053408aceaeaf317bf63791849b66ccc479af16eb8994e50bff817338'],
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
