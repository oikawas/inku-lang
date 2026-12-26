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
};

export type ProxiedRequest = {
	method: string;
	headers: Headers;
	body: ReadableStream<Uint8Array> | null;
	signal: AbortSignal;
};

export function proxyRequest(target: URL, { method, headers, body, signal }: ProxiedRequest): Promise<Response> {
	const sent = new Headers(headers);
	for (const name of ONE_CONNECTION_ONLY) sent.delete(name);
	// A length without its body would leave the API waiting for the rest.
	if (!body) sent.delete('content-length');
	const send = target.protocol === 'https:' ? httpsRequest : httpRequest;
	return new Promise((resolve, reject) => {
		// A connection of its own: a kept one may be closed by the API just as
		// the next request goes out on it, and a POST cannot be sent twice.
		const upstream = send(target, { method, headers: Object.fromEntries(sent), agent: false, signal });
		upstream.on('error', reject);
		upstream.on('response', (answer: NodeAnswer) => {
			const received = new Headers();
			for (let index = 0; index < answer.rawHeaders.length; index += 2) {
				received.append(answer.rawHeaders[index], answer.rawHeaders[index + 1]);
			}
			for (const name of ONE_CONNECTION_ONLY) received.delete(name);
			// The API names itself by the address the proxy knows; the reader has only the proxy's.
			const moved = received.get('location');
			if (moved?.startsWith(target.origin + '/')) received.set('location', moved.slice(target.origin.length));
			const status = answer.statusCode ?? 502;
			const empty = method === 'HEAD' || WITHOUT_A_BODY.has(status);
			if (empty) answer.resume();
			resolve(
				new Response(empty ? null : (Readable.toWeb(answer) as ReadableStream<Uint8Array>), {
					status,
					statusText: answer.statusMessage,
					headers: received
				})
			);
		});
		if (!body) {
			upstream.end();
			return;
		}
		const reading = Readable.fromWeb(body);
		reading.on('error', (error: Error) => upstream.destroy(error));
		upstream.on('error', () => reading.destroy());
		reading.pipe(upstream);
	});
}
