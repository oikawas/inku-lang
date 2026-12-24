import {
	DEFAULT_ANIMATION_EXPORT_SETTINGS,
	loadLastAnimationExport,
	normalizeAnimationExportSettings,
	parseAnimationExportSettings,
	saveLastAnimationExport,
	type AnimationExportSettings
} from '$lib/animationExport';
import {
	DEFAULT_CARD_EXPORT_SETTINGS,
	parseCardExportSettings,
	type CardExportSettings
} from '$lib/cardExportRequest';
import {
	DEFAULT_CLIPBOARD_EXPORT_SETTINGS,
	parseClipboardExportSettings,
	type ClipboardExportSettings
} from '$lib/clipboardExport';
import {
	DEFAULT_WATERMARK_SETTINGS,
	parseWatermarkSettings,
	type WatermarkSettings
} from '$lib/watermarkExport';
import { registerPersistedSetting } from '$lib/features/persisted-settings';

// Export settings that survive a reload.  They are written back as a group by a
// single $effect in the page, so adding one here needs no edit anywhere else --
// see features/color-catalog/settings.svelte.ts for why that matters.
const PNG_ALPHA_KEY = 'inku-png-alpha-white';
const ANIMATION_EXPORT_SETTINGS_KEY = 'inku-animation-export-settings';
const CARD_EXPORT_SETTINGS_KEY = 'inku-card-export-settings';
const CLIPBOARD_EXPORT_SETTINGS_KEY = 'inku-clipboard-export-settings';
const WATERMARK_EXPORT_SETTINGS_KEY = 'inku-watermark-export-settings';
// The name is the author's own words and signs their exports, so each account
// has its own. The rest are preferences of the browser.
const watermarkAuthorKeyOf = (owner: string) => `inku-watermark-author:${encodeURIComponent(owner)}`;

class ExportSettings {
	pngAlphaWhite = $state(false);
	animation = $state<AnimationExportSettings>({ ...DEFAULT_ANIMATION_EXPORT_SETTINGS });
	lastAnimation = $state<AnimationExportSettings | null>(null);
	private owner: string | null = null;
	/** A name written before each account had its own: shown to nobody, and left where it is. */
	private unownedAuthor = '';
	card = $state<CardExportSettings>({ ...DEFAULT_CARD_EXPORT_SETTINGS });
	clipboard = $state<ClipboardExportSettings>({ ...DEFAULT_CLIPBOARD_EXPORT_SETTINGS });
	watermark = $state<WatermarkSettings>({ ...DEFAULT_WATERMARK_SETTINGS });
	private loaded = $state(false);

	get selectedAnimation(): AnimationExportSettings {
		return this.lastAnimation ?? this.animation;
	}

	set selectedAnimation(value: AnimationExportSettings) {
		if (this.owner) this.rememberAnimation(this.owner, value);
		else this.animation = normalizeAnimationExportSettings(value);
	}

	setOwner = (owner: string | null) => {
		if (this.owner === owner) return;
		this.owner = owner;
		this.lastAnimation = owner ? loadLastAnimationExport(owner) : null;
		this.watermark = { ...this.watermark, author: this.storedAuthor() };
	};

	private storedAuthor(): string {
		if (!this.owner) return '';
		try { return localStorage.getItem(watermarkAuthorKeyOf(this.owner)) ?? ''; }
		catch { return ''; }
	}

	rememberAnimation = (owner: string | null, settings: AnimationExportSettings) => {
		if (!owner) return;
		this.setOwner(owner);
		this.lastAnimation = normalizeAnimationExportSettings(settings);
		saveLastAnimationExport(owner, this.lastAnimation);
	};

	// The caller owns the try/catch (see color-catalog).
	load = () => {
		const alpha = localStorage.getItem(PNG_ALPHA_KEY);
		if (alpha !== null) this.pngAlphaWhite = alpha === '1';
		this.animation = parseAnimationExportSettings(localStorage.getItem(ANIMATION_EXPORT_SETTINGS_KEY));
		this.card = parseCardExportSettings(localStorage.getItem(CARD_EXPORT_SETTINGS_KEY));
		this.clipboard = parseClipboardExportSettings(localStorage.getItem(CLIPBOARD_EXPORT_SETTINGS_KEY));
		const watermark = parseWatermarkSettings(localStorage.getItem(WATERMARK_EXPORT_SETTINGS_KEY));
		this.unownedAuthor = watermark.author;
		this.watermark = { ...watermark, author: this.storedAuthor() };
	};

	// Called once the whole load block has run, so a failure part-way through it
	// leaves persistence off exactly as it did before.
	markLoaded = () => {
		this.loaded = true;
	};

	persist = () => {
		// Read every persisted field before the guard: the $effect that calls
		// this has to keep tracking them on the runs before load(), otherwise the
		// first change afterwards would never be written.
		void this.pngAlphaWhite;
		void this.animation;
		void this.card;
		void this.clipboard;
		void this.watermark;
		if (!this.loaded) return;
		try {
			localStorage.setItem(PNG_ALPHA_KEY, this.pngAlphaWhite ? '1' : '0');
			localStorage.setItem(ANIMATION_EXPORT_SETTINGS_KEY, JSON.stringify(this.animation));
			localStorage.setItem(CARD_EXPORT_SETTINGS_KEY, JSON.stringify(this.card));
			localStorage.setItem(CLIPBOARD_EXPORT_SETTINGS_KEY, JSON.stringify(this.clipboard));
			localStorage.setItem(WATERMARK_EXPORT_SETTINGS_KEY, JSON.stringify({ ...this.watermark, author: this.unownedAuthor }));
			if (this.owner) localStorage.setItem(watermarkAuthorKeyOf(this.owner), this.watermark.author);
		} catch {
			/* private mode / quota: the settings still apply to this session */
		}
	};
}

export const exportSettings = new ExportSettings();

// Restored at start-up with every other persisted setting.
registerPersistedSetting({ id: 'export', load: exportSettings.load, afterLoad: exportSettings.markLoaded });
