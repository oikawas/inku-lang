<script lang="ts">
	import { t, setLang, getLang, PACK_LIST } from '$lib/i18n/index.svelte';
	import Tooltip from './Tooltip.svelte';
	import InkuIcon from './InkuIcon.svelte';
	import type { UiMode } from '$lib/uiMode';
	import type { InkuIconName } from '$lib/icons/inkuIconShapes';
	import { helpUrl } from '$lib/help';

	type UserItem = {
		username: string;
		email: string;
	};

	type Props = {
		currentUser: UserItem;
		userMenuOpen: boolean;
		userMenuWrapEl: HTMLDivElement | null;
		settingsOpen: boolean;
		darkMode: boolean;
		buildNumber: string;
		developerMode: boolean;
		singleUserMode: boolean;
		showAuxiliary: boolean;
		uiMode: UiMode;
		tooltipsEnabled: boolean;
		themeSaving: boolean;
		tooltipsSaving: boolean;
		onSetUiMode: (mode: UiMode) => void | Promise<void>;
		onToggleTooltips: () => void | Promise<void>;
		onToggleUserMenu: () => void;
		onOpenProfile: () => void;
		onLogout: () => void | Promise<void>;
		onOpenSettings: () => void;
		onToggleTheme: () => void;
		onOpenAppInfo: () => void;
	};

	let {
		currentUser,
		userMenuOpen = $bindable(false),
		userMenuWrapEl = $bindable(null),
		settingsOpen,
		darkMode,
		buildNumber,
		developerMode,
		singleUserMode,
		showAuxiliary,
		uiMode,
		tooltipsEnabled,
		themeSaving,
		tooltipsSaving,
		onSetUiMode,
		onToggleTooltips,
		onToggleUserMenu,
		onOpenProfile,
		onLogout,
		onOpenSettings,
		onToggleTheme,
		onOpenAppInfo,
	}: Props = $props();

	let expanded = $state(false);
	let uiModeOpen = $state(false);
	let uiModeWrapEl: HTMLDivElement | null = null;
	// How many of the three bars are solid says which mode is on: simple one, custom two, full three.
	const UI_MODE_ICON = { simple: 'rail-ui-mode-simple', custom: 'rail-ui-mode-custom', full: 'rail-ui-mode-full' } as const satisfies Record<UiMode, InkuIconName>;
	const uiModeLabel = $derived(uiMode === 'full' ? t().uiModeFull : uiMode === 'custom' ? t().uiModeCustom : t().uiModeSimple);

	function selectUiMode(mode: UiMode) {
		uiModeOpen = false;
		void onSetUiMode(mode);
	}

	function toggleExpanded() {
		expanded = !expanded;
		if (!expanded) {
			userMenuOpen = false;
			uiModeOpen = false;
		}
	}
</script>

<svelte:window onclick={(event) => {
	if (uiModeOpen && !uiModeWrapEl?.contains(event.target as Node)) uiModeOpen = false;
}} onkeydown={(event) => {
	if (event.key === 'Escape' && !event.isComposing) userMenuOpen = uiModeOpen = false;
}} />

<aside class="app-rail" class:expanded>
	<div class="rail-brand">
		<div class="rail-top-row">
			<Tooltip placement="right" text={t().tooltipAppRailToggle}>
				<button
					class="rail-toggle"
					type="button"
					onclick={toggleExpanded}
					aria-pressed={expanded}
					aria-label={expanded ? t().railCollapseLabel : t().railExpandLabel}
				>
					<InkuIcon name={expanded ? 'rail-collapse' : 'rail-expand'} rail />
				</button>
			</Tooltip>
		</div>
		<div class="rail-logo-row">
			<Tooltip placement="right" text={t().tooltipAppRailLogo}>
				<button class="rail-logo" type="button" onclick={onOpenAppInfo} aria-label={t().appInfoOpenLabel}>
					<span class="rail-logo-mark"><InkuIcon name="rail-logo-inku" heading /></span>{#if expanded}<span class="rail-logo-word">inku-lang</span>{/if}
				</button>
			</Tooltip>
		</div>
		{#if showAuxiliary && expanded}<div class="rail-sub">{t().subtitle}</div>{/if}
	</div>

	<div class="rail-actions">
		<div class="rail-menu-wrap" bind:this={userMenuWrapEl}>
			<!-- Off while the menu is open, as the UI-mode menu below does: the bubble
			     is drawn over the menu it sits beside. Single-user mode offers no
			     logout, so the bubble does not name one there. -->
			<Tooltip placement="right" text={`${singleUserMode ? t().profileButton : t().tooltipAppRailUser} (${currentUser.email || currentUser.username})`} disabled={userMenuOpen}>
				<button
					class="rail-action"
					class:active={userMenuOpen}
					type="button"
					aria-haspopup="menu"
					aria-expanded={userMenuOpen}
					aria-label={`${singleUserMode ? t().profileButton : t().tooltipAppRailUser} (${currentUser.email || currentUser.username})`}
					onclick={onToggleUserMenu}
				>
					<span class="rail-icon"><InkuIcon name="rail-user" rail /></span>
					{#if expanded}<span class="rail-label">{currentUser.username}</span>{/if}
				</button>
			</Tooltip>
			{#if userMenuOpen}
				<div class="rail-user-menu" role="menu">
					<button type="button" role="menuitem" onclick={onOpenProfile}>{t().profileButton}</button>
					{#if !singleUserMode}
						<button type="button" role="menuitem" onclick={onLogout}>{t().logoutButton}</button>
					{/if}
				</div>
			{/if}
		</div>

		<div class="rail-menu-wrap" bind:this={uiModeWrapEl}>
			<Tooltip placement="right" text={t().uiModeLabel} disabled={uiModeOpen}>
				<button class="rail-action" class:active={uiModeOpen} type="button" aria-haspopup="menu" aria-expanded={uiModeOpen} aria-label={t().uiModeLabel} onclick={() => (uiModeOpen = !uiModeOpen)}>
					<span class="rail-icon"><InkuIcon name={UI_MODE_ICON[uiMode]} rail /></span>
					{#if expanded}<span class="rail-label">{uiModeLabel}</span>{/if}
				</button>
			</Tooltip>
			{#if uiModeOpen}
				<!-- In the order the icon draws them: one bar, two, three. The menu
				     used to read simple / full / custom, which put the middle amount
				     last and left the list disagreeing with the mark above it. -->
				<div class="rail-user-menu ui-mode-menu" role="menu" aria-label={t().uiModeLabel}>
					<button type="button" role="menuitemradio" aria-checked={uiMode === 'simple'} class:selected={uiMode === 'simple'} onclick={() => selectUiMode('simple')}>{t().uiModeSimple}</button>
					<button type="button" role="menuitemradio" aria-checked={uiMode === 'custom'} class:selected={uiMode === 'custom'} onclick={() => selectUiMode('custom')}>{t().uiModeCustom}</button>
					<button type="button" role="menuitemradio" aria-checked={uiMode === 'full'} class:selected={uiMode === 'full'} onclick={() => selectUiMode('full')}>{t().uiModeFull}</button>
				</div>
			{/if}
		</div>

		<Tooltip placement="right" text={tooltipsEnabled ? t().tooltipsHide : t().tooltipsShow}>
			<button
				class="rail-action"
				type="button"
				aria-pressed={tooltipsEnabled}
				aria-label={tooltipsEnabled ? t().tooltipsHide : t().tooltipsShow}
				disabled={tooltipsSaving}
				onclick={onToggleTooltips}
			>
				<span class="rail-icon"><InkuIcon name={tooltipsEnabled ? 'rail-tooltips-on' : 'rail-tooltips-off'} rail /></span>
				{#if expanded}<span class="rail-label">{tooltipsEnabled ? t().tooltipsHide : t().tooltipsShow}</span>{/if}
			</button>
		</Tooltip>

		<!-- The user help is a static page (docs/help, served under /help/), so this is a link that
		     opens it in a new tab in the display language, not a button. Between the tooltips switch
		     and the settings, in the order of the rail's icon design (2026-12-10-rail-v3). -->
		<Tooltip placement="right" text={t().tooltipAppRailHelp}>
			<a class="rail-action" href={helpUrl(getLang())} target="_blank" rel="noopener" aria-label={t().tooltipAppRailHelp}>
				<span class="rail-icon"><InkuIcon name="rail-help" rail /></span>
				{#if expanded}<span class="rail-label">{t().railHelpLabel}</span>{/if}
			</a>
		</Tooltip>

		<Tooltip placement="right" text={t().tooltipAppRailSettings}>
			<button class="rail-action" class:active={settingsOpen} aria-label={t().tooltipAppRailSettings} onclick={onOpenSettings}>
				<span class="rail-icon"><InkuIcon name="rail-settings" rail /></span>
				{#if expanded}<span class="rail-label">{t().settingsButton}</span>{/if}
			</button>
		</Tooltip>

		{#if showAuxiliary}
		<Tooltip placement="right" text={t().tooltipAppRailTheme}>
			<button class="rail-action" aria-label={t().tooltipAppRailTheme} onclick={onToggleTheme} disabled={themeSaving}>
				<span class="rail-icon"><InkuIcon name={darkMode ? 'rail-theme-light' : 'rail-theme-dark'} rail /></span>
				{#if expanded}<span class="rail-label">{darkMode ? t().themeLight : t().themeDark}</span>{/if}
			</button>
		</Tooltip>

		<div class="rail-lang" class:expanded>
			{#each PACK_LIST as pack (pack.code)}
				<Tooltip placement="right" text={`${t().tooltipAppRailLang}: ${pack.label}`}>
					<button class:active={getLang() === pack.code} onclick={() => setLang(pack.code)}>
						{expanded ? pack.label : pack.code.toUpperCase()}
					</button>
				</Tooltip>
			{/each}
		</div>
		{/if}
	</div>

	<div class="rail-spacer"></div>
	{#if developerMode && showAuxiliary}
		<Tooltip placement="right" text={`${t().appInfoBuildLabel} ${buildNumber}`}>
			<div class="rail-build">
				{#if expanded}<span>{`${t().appInfoBuildLabel} `}</span>{/if}{buildNumber}
			</div>
		</Tooltip>
	{/if}
</aside>

<style>
	.app-rail {
		position: relative;
		z-index: 120;
		width: 44px;
		flex-shrink: 0;
		display: flex;
		flex-direction: column;
		align-items: stretch;
		gap: 12px;
		padding: 10px 6px;
		border-right: 1px solid var(--border);
		background: var(--bg);
		transition: width 0.16s ease;
		overflow: visible;
	}
	.app-rail.expanded {
		/* Holds the longest label (ツールチップを非表示) at every text size. */
		width: calc(60px + 114px * var(--ui-text-scale));
	}
	.rail-brand {
		min-height: 78px;
		display: flex;
		flex-direction: column;
		justify-content: flex-start;
		padding: 0;
	}
	.rail-top-row,
	.rail-logo-row {
		height: 30px;
		display: flex;
		align-items: center;
	}
	/* Separate the collapse and inku buttons because they serve different roles. */
	.rail-logo-row {
		margin-top: 6px;
	}
	.rail-toggle {
		width: 30px;
		height: 30px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		border: 1px solid var(--border2);
		border-radius: var(--r);
		background: var(--panel);
		color: var(--fg);
		cursor: pointer;
	}
	.rail-toggle:hover {
		background: var(--bg2);
		border-color: var(--fg3);
	}
	/* Match rail-toggle's container so the artwork-information entry looks actionable. */
	.rail-logo {
		width: auto;
		height: 30px;
		display: flex;
		align-items: center;
		border: 1px solid var(--border2);
		border-radius: var(--r);
		padding: 0;
		background: var(--panel);
		font-size: var(--ui-font-size-15);
		font-weight: 300;
		letter-spacing: 0;
		line-height: 1;
		color: var(--fg);
		white-space: nowrap;
		transform-origin: left center;
		font-family: inherit;
		cursor: pointer;
	}
	.rail-logo:hover {
		background: var(--bg2);
		border-color: var(--fg3);
	}
	.app-rail.expanded .rail-logo {
		padding-right: 9px;
	}
	/* 28px inside the 1px border: the collapsed button is 30 x 30 with the 22px logo at its centre. */
	.rail-logo-mark {
		width: 28px;
		flex: 0 0 28px;
		display: flex;
		align-items: center;
		justify-content: center;
	}
	.rail-logo-word {
		flex: 0 0 auto;
		opacity: 0;
		transition: opacity 0.12s ease;
	}
	.app-rail.expanded .rail-logo-word {
		opacity: 1;
		transition-delay: 0.08s;
	}
	.rail-sub {
		margin-top: 4px;
		color: var(--fg3);
		font-size: var(--ui-font-size-10);
		line-height: 1.3;
		white-space: nowrap;
		opacity: 0;
		transition: opacity 0.12s ease;
	}
	.app-rail.expanded .rail-sub {
		opacity: 1;
		transition-delay: 0.08s;
	}
	.rail-actions {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}
	.rail-menu-wrap {
		position: relative;
	}
	/* The button's frame runs the whole row when the rail is open. */
	.rail-menu-wrap > :global(.tooltip-wrap) {
		display: flex;
	}
	/* The same 30px square as the toggle and the logo; open, the square becomes the row
	   and the icon stays where it was. */
	.rail-action {
		width: 30px;
		height: 30px;
		display: flex;
		align-items: center;
		gap: 6px;
		padding: 0;
		border: 1px solid var(--border2);
		border-radius: var(--r);
		background: var(--panel);
		color: var(--fg);
		font-family: inherit;
		font-size: var(--ui-font-size-11);
		cursor: pointer;
		text-align: left;
	}
	.app-rail.expanded .rail-action {
		width: 100%;
		padding-right: 8px;
	}
	a.rail-action {
		text-decoration: none;
	}
	.rail-action:hover:not(:disabled) {
		background: var(--bg2);
		border-color: var(--fg3);
	}
	.rail-action:disabled {
		opacity: 0.55;
		cursor: default;
	}
	/* What it opens is on the screen. Every button has a frame, so this one is coloured. */
	.rail-action.active,
	.rail-action.active:hover:not(:disabled) {
		border-color: var(--accent);
		background: var(--accent-light);
	}
	.ui-mode-menu button.selected { color: var(--fg); font-weight: 600; }
	.ui-mode-menu button.selected::before { content: '✓'; margin-right: 6px; }

	/* 28px inside the 1px border, as the logo's mark: the 20px icon stands at the square's centre. */
	.rail-icon {
		width: 28px;
		height: 28px;
		flex-shrink: 0;
		display: inline-flex;
		align-items: center;
		justify-content: center;
	}
	.rail-label {
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		opacity: 0;
		transition: opacity 0.12s ease;
	}
	.app-rail.expanded .rail-label {
		opacity: 1;
		transition-delay: 0.08s;
	}
	.rail-user-menu {
		position: absolute;
		top: 0;
		left: calc(100% + 8px);
		z-index: 100;
		min-width: 126px;
		padding: 4px;
		border: 1px solid var(--border);
		border-radius: var(--r);
		background: var(--panel);
		box-shadow: 0 8px 22px rgba(37, 34, 26, 0.14);
	}
	.rail-user-menu button {
		width: 100%;
		padding: 7px 9px;
		border: none;
		border-radius: 4px;
		background: transparent;
		color: var(--fg2);
		font-size: var(--ui-font-size-11);
		text-align: left;
		cursor: pointer;
		font-family: inherit;
	}
	.rail-user-menu button:hover {
		background: var(--bg2);
		color: var(--fg);
	}
	.rail-lang {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}
	.rail-lang.expanded {
		flex-direction: row;
	}
	.rail-lang button {
		width: 30px;
		height: 30px;
		padding: 0;
		border: 1px solid var(--border2);
		border-radius: var(--r);
		background: var(--panel);
		color: var(--fg);
		font-size: var(--ui-font-size-11);
		cursor: pointer;
		font-family: inherit;
	}
	.rail-lang.expanded > :global(.tooltip-wrap) {
		flex: 1;
	}
	.rail-lang.expanded button {
		width: 100%;
	}
	.rail-lang button:hover:not(.active) {
		background: var(--bg2);
		border-color: var(--fg3);
	}
	.rail-lang button.active {
		background: var(--fg);
		color: var(--panel);
		border-color: var(--fg);
	}
	.rail-spacer {
		flex: 1;
	}
	.rail-build {
		padding: 4px 2px;
		color: var(--fg3);
		font-size: var(--ui-font-size-10);
		font-variant-numeric: tabular-nums;
		text-align: center;
		white-space: nowrap;
	}
</style>
