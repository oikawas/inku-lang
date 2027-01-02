// The Web's exhibition (Museum.svelte and below) as one page, for a shell that
// hands it the work. host.ts holds what passes between the two.
import '../lib/typography.css';
import 'virtual:page-styles.css';
import { mount } from 'svelte';
import Museum from '../lib/features/experimental-3d/Museum.svelte';
import { configuredViewer } from '../lib/features/experimental-3d/input';
import type { OnpuPlayer } from '../lib/features/onpu/player';
import { setLang } from '../lib/i18n/index.svelte';
import { readInput, send, settingsStorage } from './host';
import { exhibitPlayer } from './player';

let opened = false;
let player: OnpuPlayer | undefined;

function open(value: unknown) {
	if (opened) return;
	opened = true;
	try {
		const { work, onpu, language, textScale, settings } = readInput(value);
		// Before anything reads it: the shell keeps the choices, not the web view.
		Object.defineProperty(window, 'localStorage', {
			configurable: true,
			value: settingsStorage(settings, values => send({ type: 'settings', values }))
		});
		setLang(language);
		document.documentElement.lang = language;
		document.documentElement.style.setProperty('--ui-text-scale', String(textScale));
		player = exhibitPlayer(onpu);
		player.subscribe(({ status, problem }) => {
			if (status === 'error') send({ type: 'failed', reason: `sound:${problem}` });
		});
		mount(Museum, {
			target: document.body,
			props: {
				player, workId: work.id, result: work.result, viewerUrl: configuredViewer()!,
				title: work.title, description: work.description,
				autoOpen: true, movie: false,
				onClose: () => send({ type: 'closed' }),
				onFail: reason => send({ type: 'failed', reason })
			}
		});
	} catch {
		send({ type: 'failed', reason: 'input' });
	}
}

declare global {
	interface Window { inkuExhibit: { open(value: unknown): void; pause(): void } }
}

window.addEventListener('error', () => send({ type: 'failed', reason: 'page' }));
window.addEventListener('unhandledrejection', () => send({ type: 'failed', reason: 'page' }));
window.inkuExhibit = { open, pause: () => player?.pause() };
send({ type: 'ready' });
