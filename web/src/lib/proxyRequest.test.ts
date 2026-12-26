// Run with: npm run test:unit  (node:test, no test dependency)
//
// The proxy's own request, against a real server on this machine. That it waits
// longer than fetch's 300 s cannot be measured in a unit test; what is held here
// is that the hook sends through it, and that what fetch did stays done.
import assert from 'node:assert/strict';
import { once } from 'node:events';
import { readFileSync } from 'node:fs';
import { createServer, type IncomingMessage, type RequestListener } from 'node:http';
import type { AddressInfo } from 'node:net';
import { test, type TestContext } from 'node:test';
import { gunzipSync, gzipSync } from 'node:zlib';

import { proxyRequest, type ProxiedRequest } from './proxyRequest.ts';

async function api(t: TestContext, answer: RequestListener): Promise<URL> {
	const server = createServer(answer);
	server.listen(0, '127.0.0.1');
	await once(server, 'listening');
	t.after(() => {
		server.closeAllConnections();
		server.close();
	});
	return new URL(`http://127.0.0.1:${(server.address() as AddressInfo).port}`);
}

const asked = (more: Partial<ProxiedRequest> = {}): ProxiedRequest => ({
	method: 'GET',
	headers: new Headers(),
	body: null,
	signal: new AbortController().signal,
	...more
});

async function read(request: IncomingMessage): Promise<string> {
	const parts: Buffer[] = [];
	for await (const part of request) parts.push(part as Buffer);
	return Buffer.concat(parts).toString('utf8');
}

test('the hook sends through proxyRequest, not through fetch and its 300 s', () => {
	const hooks = readFileSync(new URL('../hooks.server.ts', import.meta.url), 'utf8');
	assert.ok(hooks.includes('await proxyRequest(target'));
	assert.ok(!/\bfetch\(/.test(hooks));
});

test('a compressed answer goes back as it came, with the headers that describe it', async (t) => {
	const packed = gzipSync('{"月":1}');
	const base = await api(t, (_, response) => {
		response.writeHead(200, [
			['content-type', 'application/json'],
			['content-encoding', 'gzip'],
			['content-length', String(packed.length)],
			['set-cookie', 'a=1; Path=/'],
			['set-cookie', 'b=2; Path=/']
		].flat());
		response.end(packed);
	});
	const answer = await proxyRequest(new URL('/api/info', base), asked());
	assert.equal(answer.headers.get('content-encoding'), 'gzip');
	assert.equal(answer.headers.get('content-length'), String(packed.length));
	assert.deepEqual(answer.headers.getSetCookie(), ['a=1; Path=/', 'b=2; Path=/']);
	assert.equal(answer.headers.get('connection'), null);
	assert.equal(gunzipSync(Buffer.from(await answer.arrayBuffer())).toString('utf8'), '{"月":1}');
});

test('the body, the method and the headers arrive; what described one connection does not', async (t) => {
	let seen: { method?: string; url?: string; headers: IncomingMessage['headers']; body: string } | undefined;
	const base = await api(t, async (request, response) => {
		seen = { method: request.method, url: request.url, headers: request.headers, body: await read(request) };
		response.writeHead(422).end('no');
	});
	const text = JSON.stringify({ description: '月'.repeat(50_000) });
	const answer = await proxyRequest(new URL('/api/paint?x=1', base), asked({
		method: 'POST',
		headers: new Headers({
			'content-type': 'application/json',
			'content-length': String(Buffer.byteLength(text)),
			authorization: 'Bearer t',
			expect: '100-continue',
			'keep-alive': 'timeout=5'
		}),
		body: new Response(text).body
	}));
	assert.equal(answer.status, 422);
	assert.equal(await answer.text(), 'no');
	assert.deepEqual([seen?.method, seen?.url, seen?.body], ['POST', '/api/paint?x=1', text]);
	assert.equal(seen?.headers.authorization, 'Bearer t');
	assert.equal(seen?.headers.host, base.host);
	assert.equal(seen?.headers.expect, undefined);
	assert.equal(seen?.headers['keep-alive'], undefined);
});

test('an answer without a body, and a request that names a length it has no body for', async (t) => {
	const base = await api(t, async (request, response) => {
		await read(request);
		response.writeHead(request.method === 'HEAD' ? 200 : 204, { 'x-seen': '1' }).end();
	});
	const gone = await proxyRequest(base, asked({ method: 'DELETE', headers: new Headers({ 'content-length': '9' }) }));
	assert.deepEqual([gone.status, gone.body, gone.headers.get('x-seen')], [204, null, '1']);
	const head = await proxyRequest(base, asked({ method: 'HEAD' }));
	assert.deepEqual([head.status, head.body], [200, null]);
});

test('a line of a stream is read before the answer ends', async (t) => {
	let finish = () => {};
	const base = await api(t, (_, response) => {
		response.writeHead(200, { 'content-type': 'application/x-ndjson' });
		response.write('{"event":"wait"}\n');
		finish = () => response.end('{"event":"done"}\n');
	});
	const reader = (await proxyRequest(base, asked())).body!.getReader();
	const line = await reader.read();
	assert.equal(Buffer.from(line.value!).toString('utf8'), '{"event":"wait"}\n');
	finish();
	assert.equal(Buffer.from((await reader.read()).value!).toString('utf8'), '{"event":"done"}\n');
	assert.equal((await reader.read()).done, true);
});

test('a reader that leaves closes the request at the API, before its answer and during it', async (t) => {
	for (const answering of [false, true]) {
		let arrived = () => {};
		const waiting = new Promise<void>((resolve) => (arrived = resolve));
		let left = () => {};
		const closed = new Promise<void>((resolve) => (left = resolve));
		const base = await api(t, (request, response) => {
			request.socket.on('close', left);
			if (answering) response.write('x');
			arrived();
		});
		const reader = new AbortController();
		const answer = proxyRequest(base, asked({ signal: reader.signal }));
		if (answering) {
			const body = (await answer).body!.getReader();
			await body.read();
			const rest = assert.rejects(body.read());
			reader.abort();
			await rest;
		} else {
			await waiting;
			const refused = assert.rejects(answer);
			reader.abort();
			await refused;
		}
		await closed;
	}
});

test('an API that is not there, and one that hangs up, are errors', async (t) => {
	const base = await api(t, (request) => request.socket.destroy());
	await assert.rejects(proxyRequest(base, asked()));
	await assert.rejects(proxyRequest(new URL('http://127.0.0.1:1/'), asked()));
});

test("a move the API names by its own address is given by path, another's is left", async (t) => {
	const base = await api(t, (request, response) => {
		const to = request.url === '/a/' ? `http://${request.headers.host}/a?x=1` : 'https://chatgpt.com/settings';
		response.writeHead(307, { location: to }).end();
	});
	assert.equal((await proxyRequest(new URL('/a/', base), asked())).headers.get('location'), '/a?x=1');
	assert.equal((await proxyRequest(new URL('/b', base), asked())).headers.get('location'), 'https://chatgpt.com/settings');
});
