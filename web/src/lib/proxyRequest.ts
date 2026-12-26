// One API request, sent on for a reader and answered as soon as the API answers.
//
// `hooks.server.ts` used `fetch` for this, and Node's fetch gives up on an
// answer whose headers have not come after 300 s, with no way to say otherwise
// short of a dependency. /api/paint answers only when the work is drawn, so a
// drawing slower than that came back as HTTP 500 while the API was still
// drawing it (ledger I-787). `node:http` sets no limit of its own: the API's own
// deadlines and the reader's leaving (`signal`) end a request.
//
// The answer goes back as it came. `fetch` also decoded a compressed body, so
// its `content-encoding` had to be taken off again, or the browser tried to
// gunzip plain text (v2.13.41); here the body and the headers that describe it
// stay together.
// @ts-expect-error Node built-in types are unavailable in the browser package.
import { request as httpRequest } from 'node:http';
// @ts-expect-error Node built-in types are unavailable in the browser package.
import { request as httpsRequest } from 'node:https';
// @ts-expect-error Node built-in types are unavailable in the browser package.
import { Readable } from 'node:stream';

/** Headers that describe one connection, not the message: they end at the proxy (RFC 9110 §7.6.1). */
const ONE_CONNECTION_ONLY = [
	'connection',
	'expect',
	'keep-alive',
	'proxy-connection',
	'te',
	'trailer',
	'transfer-encoding',
	'upgrade'
];

/** Statuses whose answer has no body; `Response` refuses one. */
const WITHOUT_A_BODY = new Set([204, 205, 304]);

/** The part of Node's answer this reads. */
type NodeAnswer = {
	statusCode?: number;
	statusMessage?: string;
	rawHeaders: string[];
	resume(): void;
	on(event: 'end', listener: () => void): unknown;
};

export type ProxiedRequest = {
	method: string;
	headers: Headers;
	body: ReadableStream<Uint8Array> | null;
	signal: AbortSignal;
};

function headersToSend(headers: Headers, hasBody: boolean): Headers {
	const sent = new Headers(headers);
	for (const name of ONE_CONNECTION_ONLY) sent.delete(name);
	// A length without its body would leave the API waiting for the rest, and a
	// body without a length needs its end marked (Node does so only for some methods).
	if (!hasBody) sent.delete('content-length');
	else if (!sent.has('content-length')) sent.set('transfer-encoding', 'chunked');
	// Asked to close, the API closes right behind an answer it gave without
	// reading the whole upload (413, 503), and the reset takes the answer with it.
	sent.set('connection', 'keep-alive');
	return sent;
}

function answerToReader(answer: NodeAnswer, method: string, target: URL): Response {
	const headers = new Headers();
	for (let index = 0; index < answer.rawHeaders.length; index += 2) {
		headers.append(answer.rawHeaders[index], answer.rawHeaders[index + 1]);
	}
	for (const name of ONE_CONNECTION_ONLY) headers.delete(name);
	// The API names itself by the address the proxy knows; the reader has only the proxy's.
	const moved = headers.get('location');
	if (moved && URL.canParse(moved)) {
		const to = new URL(moved);
		if (to.host === target.host) headers.set('location', to.pathname + to.search + to.hash);
	}
	const status = answer.statusCode ?? 502;
	const empty = method === 'HEAD' || WITHOUT_A_BODY.has(status);
	const response = new Response(empty ? null : (Readable.toWeb(answer) as ReadableStream<Uint8Array>), {
		status,
		statusText: answer.statusMessage,
		headers
	});
	if (empty) answer.resume();
	return response;
}

export function proxyRequest(target: URL, { method, headers, body, signal }: ProxiedRequest): Promise<Response> {
	const send = target.protocol === 'https:' ? httpsRequest : httpRequest;
	return new Promise((resolve, reject) => {
		// A connection of its own (`agent: false` ends it with the answer): a kept
		// one may be closed by the API just as the next request goes out on it,
		// and a POST cannot be sent twice.
		const upstream = send(target, {
			method,
			headers: Object.fromEntries(headersToSend(headers, body !== null)),
			agent: false,
			signal
		});
		// With no limit on the wait, this is what notices an API host that is gone.
		upstream.setSocketKeepAlive(true, 60_000);
		upstream.on('error', reject);
		upstream.on('upgrade', (_answer: NodeAnswer, socket: { destroy(): void }) => {
			socket.destroy();
			reject(new Error('the API switched protocols'));
		});
		upstream.on('response', (answer: NodeAnswer) => {
			// Thrown from a listener, a status or a header `Response` refuses would end the process.
			try {
				resolve(answerToReader(answer, method, target));
			} catch (error) {
				upstream.destroy();
				reject(error);
			}
		});
		if (!body) {
			upstream.end();
			return;
		}
		const upload = Readable.fromWeb(body);
		// What is left of an upload nobody takes is read and dropped. Destroying
		// it would close the reader's own connection, and the answer with it.
		const dropTheRest = () => {
			upload.unpipe(upstream);
			upload.resume();
		};
		upload.on('error', (error: Error) => upstream.destroy(error));
		upstream.on('error', dropTheRest);
		upstream.on('response', (answer: NodeAnswer) => {
			answer.on('end', () => {
				if (upstream.writableFinished) return;
				dropTheRest();
				upstream.destroy();
			});
		});
		upload.pipe(upstream);
	});
}
