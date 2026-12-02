import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { ja } from './ja.ts';
import { en } from './en.ts';

test('every shared ChatGPT status has Japanese and English copy', () => {
  const codes: string[] = JSON.parse(readFileSync(new URL('../../../../fixtures/chatgpt-status-codes.json', import.meta.url), 'utf8'));
  for (const language of [ja, en]) {
    const fallback = language.chatgptStatus('__unknown_status__');
    for (const code of codes) assert.notEqual(language.chatgptStatus(code), fallback, code);
  }
});
