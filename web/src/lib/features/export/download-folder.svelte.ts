// The download-folder setting, split the way the browser forces it to split.
//
// The server can hold "this user wants a folder" and "the folder was called X".
// It cannot hold the folder itself: a FileSystemDirectoryHandle is a live
// browser object, so it stays in IndexedDB, per browser and per origin. On
// another browser or another machine the user picks again -- the settings panel
// has to say so, because a setting that silently does nothing elsewhere is the
// worst of the options.
//
// Key, default, state and the round trip stay together -- see
// features/color-catalog/settings.svelte.ts for why.
import {
	currentDirectoryOwner,
	forgetDirectoryHandle,
	pickDirectory,
	rememberDirectoryHandle,
	setDirectoryOwner,
	storedDirectoryHandle,
	supportsDirectoryPicker,
} from './save-target';

/** An account's folder, to put back where it was. */
export type HeldFolder = { owner: string; handle: FileSystemDirectoryHandle | null };

class DownloadFolderSettings {
	/** Mirrors the server's download_folder_enabled for this user. */
	enabled = $state(false);
	/** The name the server remembers, so the panel can name the folder before IndexedDB answers. */
	name = $state<string | null>(null);
	/** Whether this browser still holds a handle. Only meaningful after refresh(). */
	hasHandle = $state(false);

	get supported(): boolean {
		return supportsDirectoryPicker();
	}

	/** True when the user asked for a folder but this browser has none to write to. */
	get needsPicking(): boolean {
		return this.supported && this.enabled && !this.hasHandle;
	}

	applyUser = (user: { id: string; download_folder_enabled?: boolean; download_folder_name?: string | null } | null) => {
		setDirectoryOwner(user?.id ?? null);
		this.enabled = user?.download_folder_enabled === true;
		this.name = user?.download_folder_name ?? null;
	};

	refresh = async () => {
		if (!this.supported) {
			this.hasHandle = false;
			return;
		}
		const owner = currentDirectoryOwner();
		const held = (await storedDirectoryHandle()) !== null;
		if (owner === currentDirectoryOwner()) this.hasHandle = held;
	};

	/** The folder files are written to now, to put back if the change is not saved. */
	currentHandle = async (): Promise<HeldFolder | null> => {
		const owner = currentDirectoryOwner();
		return this.supported && owner !== null ? { owner, handle: await storedDirectoryHandle() } : null;
	};

	putHandleBack = async (held: HeldFolder | null) => {
		if (!held) return;
		if (held.handle) await rememberDirectoryHandle(held.owner, held.handle);
		else await forgetDirectoryHandle(held.owner);
		if (held.owner === currentDirectoryOwner()) this.hasHandle = held.handle !== null;
	};

	/** Returns the chosen folder's name, or null when the user dismissed the picker. */
	choose = async (): Promise<string | null> => {
		const owner = currentDirectoryOwner();
		const handle = await pickDirectory();
		if (!handle) return null;
		if (owner === currentDirectoryOwner()) {
			this.hasHandle = true;
			this.name = handle.name;
		}
		return handle.name;
	};

	clear = async () => {
		const owner = currentDirectoryOwner();
		if (owner !== null) await forgetDirectoryHandle(owner);
		if (owner !== currentDirectoryOwner()) return;
		this.hasHandle = false;
		this.name = null;
	};
}

export const downloadFolderSettings = new DownloadFolderSettings();
