// The Web's exhibition (Museum.svelte and below) as one page, for a shell that
// hands it the work. host.ts holds what passes between the two.
import '../lib/typography.css';
import 'virtual:page-styles.css';
import { mount, unmount } from 'svelte';
import Museum from '../lib/features/experimental-3d/Museum.svelte';
import { configuredViewer } from '../lib/features/experimental-3d/input';
import { setLang } from '../lib/i18n/index.svelte';
import { askShellForOnpu, readInput, send, settingsStorage } from './host';
import { exhibitPlayer, pauseNowOrOnceStarted, tellPlaying, whenSilent } from './player';

let opened = false, leaving = false, gone = false;
let sound: ReturnType<typeof exhibitPlayer> | undefined;
let room: ReturnType<typeof mount> | undefined;

function closed() {
	if (gone) return;
	gone = true;
	send({ type: 'closed' });
}

function closing() {
	if (leaving) return;
	leaving = true;
	send({ type: 'closing' });
	if (sound) whenSilent(sound.player, closed);
	else closed();
}

/** Take the exhibition down at once, without the fade of its own Exit. */
function close() {
	opened = true;
	if (room) void unmount(room);
	room = undefined;
	closing();
	sound?.player.dispose();
}

function open(value: unknown) {
	if (opened) return;
	opened = true;
	try {
		const { work, language, textScale, tooltips, settings } = readInput(value);
		// Before anything reads it: the shell keeps the choices, not the web view.
		Object.defineProperty(window, 'localStorage', {
			configurable: true,
			value: settingsStorage(settings, values => send({ type: 'settings', values }))
		});
		setLang(language);
		const page = document.documentElement;
		page.lang = language;
		page.dataset.tooltips = tooltips ? 'on' : 'off';
		page.style.setProperty('--ui-text-scale', String(textScale));
		sound = exhibitPlayer(askShellForOnpu, close);
		sound.player.subscribe(({ status, problem }) => {
			if (status === 'error') send({ type: 'failed', reason: `sound:${problem}` });
		});
		tellPlaying(sound.player, on => send({ type: 'playing', on }));
		room = mount(Museum, {
			target: document.body,
			props: {
				player: sound.player, workId: work.id, result: work.result, viewerUrl: configuredViewer()!,
				title: work.title, description: work.description,
				autoOpen: true, movie: false, onClose: closing
			}
		});
	} catch {
		send({ type: 'failed', reason: 'input' });
	}
}

declare global {
	interface Window {
		inkuExhibit: {
			open(value: unknown): void;
			pause(): void;
			close(): void;
			sound(): { status: string; position: number | null; context: string | null };
		};
	}
}

window.addEventListener('error', () => send({ type: 'failed', reason: 'page' }));
window.addEventListener('unhandledrejection', () => send({ type: 'failed', reason: 'page' }));
window.inkuExhibit = {
	open,
	pause: () => { if (sound) pauseNowOrOnceStarted(sound.player); },
	close,
	sound: () => ({
		status: sound?.player.snapshot.status ?? 'idle',
		position: sound?.player.position() ?? null,
		context: sound?.contextState() ?? null
	})
};
send({ type: 'ready' });
