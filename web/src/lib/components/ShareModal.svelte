<script lang="ts">
	import InkuIcon from '$lib/components/InkuIcon.svelte';
	import { t } from '$lib/i18n/index.svelte';
	import { pageApiFetch } from '$lib/transport/page-api-fetch';

	// One work's guest list. The permission groups decide a default scope --
	// what an admin or a leader reaches without being named -- and this is the
	// exception to it, named per person or per organisation.
	//
	// PUT replaces the whole list, so every change here sends the complete set.
	// Sending only the row being added would silently revoke everyone else.
	export type AclEntry = {
		subject_type: 'user' | 'org_group';
		subject_id: string;
		permission: 'read' | 'write';
	};

	type Candidate = { id: string; name: string };

	type Props = {
		itemId: string;
		itemLabel: string;
		users: Candidate[];
		groups: Candidate[];
		isJapanese: boolean;
		groupShared: boolean;
		shareGroupId?: string | null;
		onToggleGroupShare: () => Promise<boolean | null>;
		onClose: () => void;
		onChanged?: (hasShares: boolean) => void;
	};

	let { itemId, itemLabel, users, groups, isJapanese, groupShared, shareGroupId = null, onToggleGroupShare, onClose, onChanged }: Props = $props();

	let entries = $state<AclEntry[]>([]);
	let loading = $state(true);
	let saving = $state(false);
	let savingGroup = $state(false);
	let error = $state<string | null>(null);

	// Names the caller may offer. `users` arrives full only for a member
	// manager; everyone else gets their own organisation from the route below,
	// which is why this is fetched rather than passed down.
	let peers = $state<Candidate[]>([]);

	let subjectType = $state<'user' | 'org_group'>('user');
	let subjectId = $state('');
	let permission = $state<'read' | 'write'>('read');

	const candidates = $derived(
		subjectType === 'user' ? (users.length > 0 ? users : peers) : groups,
	);

	function nameOf(entry: AclEntry): string {
		const pool = entry.subject_type === 'user' ? [...users, ...peers] : groups;
		return pool.find((c) => c.id === entry.subject_id)?.name ?? entry.subject_id;
	}

	async function loadPeers() {
		if (users.length > 0) return;   // a manager already has the whole directory
		try {
			const response = await pageApiFetch('/api/auth/me/group-peers', {
				cache: 'no-store',
			});
			if (!response.ok) return;   // falls back to the id field; not worth an error
			peers = ((await response.json()) as { id: string; username: string }[]).map((p) => ({
				id: p.id,
				name: p.username,
			}));
		} catch {
			// Same: no peers just means the id has to be typed.
		}
	}

	async function load() {
		loading = true;
		error = null;
		try {
			const response = await pageApiFetch(`/api/history/${encodeURIComponent(itemId)}/acl`, {
				cache: 'no-store',
			});
			if (!response.ok) throw new Error(String(response.status));
			entries = (await response.json()) as AclEntry[];
			onChanged?.(entries.length > 0);
		} catch {
			error = isJapanese ? '共有の設定を読み込めませんでした。' : 'Could not load the sharing settings.';
		} finally {
			loading = false;
		}
	}

	async function put(next: AclEntry[]) {
		saving = true;
		error = null;
		try {
			const response = await pageApiFetch(`/api/history/${encodeURIComponent(itemId)}/acl`, {
				method: 'PUT',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({
					entries: next.map((e) => ({
						subject_type: e.subject_type,
						subject_id: e.subject_id,
						permission: e.permission,
					})),
				}),
			});
			if (!response.ok) throw new Error(String(response.status));
			entries = (await response.json()) as AclEntry[];
			onChanged?.(entries.length > 0);
		} catch {
			error = isJapanese ? '共有の設定を保存できませんでした。' : 'Could not save the sharing settings.';
		} finally {
			saving = false;
		}
	}

	function add() {
		if (!subjectId) return;
		const kept = entries.filter(
			(e) => !(e.subject_type === subjectType && e.subject_id === subjectId),
		);
		void put([...kept, { subject_type: subjectType, subject_id: subjectId, permission }]);
		subjectId = '';
	}

	function remove(entry: AclEntry) {
		void put(
			entries.filter(
				(e) => !(e.subject_type === entry.subject_type && e.subject_id === entry.subject_id),
			),
		);
	}

	async function toggleGroupShare() {
		savingGroup = true;
		error = null;
		try {
			if (await onToggleGroupShare() === null) {
				error = isJapanese ? 'グループ共有を変更できませんでした。' : 'Could not change group sharing.';
			}
		} catch {
			error = isJapanese ? 'グループ共有を変更できませんでした。' : 'Could not change group sharing.';
		} finally {
			savingGroup = false;
		}
	}

	$effect(() => {
		void itemId;
		void load();
		void loadPeers();
	});
</script>

<div class="modal-backdrop" role="presentation" onclick={onClose}>
	<div
		class="share-modal"
		role="dialog"
		aria-modal="true"
		aria-labelledby="share-title"
		tabindex="-1"
		onclick={(event) => event.stopPropagation()}
		onkeydown={(event) => event.stopPropagation()}
	>
		<div class="modal-head">
			<div>
				<div id="share-title" class="share-title">
					{isJapanese ? '共有' : 'Share'}
				</div>
				<div class="share-sub">{itemLabel}</div>
			</div>
			<button class="action-btn has-icon" type="button" onclick={onClose}><InkuIcon name="btn-close" />{t().closeLabel}</button>
		</div>

		<div class="share-body">
			<section class="share-section">
				<h3>{isJapanese ? 'グループ共有' : 'Group sharing'}</h3>
				<p class="share-help">{isJapanese ? '作品の共有先グループに閲覧を許可します。編集権限は渡しません。' : 'Allow the destination group to view this work without edit access.'}</p>
				<div class="share-group-control">
					<span>{groupShared ? (isJapanese ? '共有中' : 'Shared') : (isJapanese ? '共有していない' : 'Not shared')}{#if groupShared && shareGroupId} · {groups.find((group) => group.id === shareGroupId)?.name ?? shareGroupId}{/if}</span>
					<button class="action-btn" type="button" disabled={savingGroup} onclick={toggleGroupShare}>{groupShared ? (isJapanese ? 'グループ共有を解除' : 'Stop group sharing') : (isJapanese ? 'グループ共有する' : 'Share with group')}</button>
				</div>
			</section>
			<section class="share-section">
				<h3>{isJapanese ? '個別共有' : 'Individual sharing'}</h3>
			{#if loading}
				<div class="share-note">{isJapanese ? '読み込み中…' : 'Loading…'}</div>
			{:else}
				{#if entries.length === 0}
					<div class="share-note">
						{isJapanese
							? 'この作品はまだ誰にも共有されていません。'
							: 'This work has not been shared with anyone yet.'}
					</div>
				{:else}
					<ul class="share-list">
						{#each entries as entry (entry.subject_type + entry.subject_id)}
							<li class="share-row">
								<span class="share-kind">
									{entry.subject_type === 'user'
										? isJapanese ? '利用者' : 'User'
										: isJapanese ? 'グループ' : 'Group'}
								</span>
								<span class="share-name">{nameOf(entry)}</span>
								<span class="share-permission">
									{entry.permission === 'write'
										? isJapanese ? '編集できる' : 'Can edit'
										: isJapanese ? '見られる' : 'Can view'}
								</span>
								<button
									class="action-btn"
									type="button"
									disabled={saving}
									onclick={() => remove(entry)}
								>{isJapanese ? '外す' : 'Remove'}</button>
							</li>
						{/each}
					</ul>
				{/if}

				<div class="share-add">
					<select bind:value={subjectType} aria-label={isJapanese ? '宛先の種類' : 'Kind of recipient'}>
						<option value="user">{isJapanese ? '利用者' : 'User'}</option>
						<option value="org_group">{isJapanese ? 'グループ' : 'Group'}</option>
					</select>
					{#if candidates.length > 0}
						<select bind:value={subjectId} aria-label={isJapanese ? '宛先' : 'Recipient'}>
							<option value="">{isJapanese ? '選んでください' : 'Choose…'}</option>
							{#each candidates as candidate (candidate.id)}
								<option value={candidate.id}>{candidate.name}</option>
							{/each}
						</select>
					{:else}
						<!-- Only a member manager may list the accounts on this server, and
						     the owner of a work usually is not one. Rather than open that
						     listing to everyone, take the id directly: the person sharing
						     knows who they mean and can be told the id. -->
						<input
							bind:value={subjectId}
							type="text"
							aria-label={isJapanese ? '宛先の ID' : 'Recipient ID'}
							placeholder={isJapanese ? '相手の ID' : 'Their ID'}
						/>
					{/if}
					<select bind:value={permission} aria-label={isJapanese ? '権限' : 'Permission'}>
						<option value="read">{isJapanese ? '見られる' : 'Can view'}</option>
						<option value="write">{isJapanese ? '編集できる' : 'Can edit'}</option>
					</select>
					<button
						class="accent-btn"
						type="button"
						disabled={saving || !subjectId}
						onclick={add}
					>{isJapanese ? '共有する' : 'Share'}</button>
				</div>

				<p class="share-help">
					{isJapanese
						? '「編集できる」を渡すと、星・ごみ箱・削除もできるようになります。共有を外すと相手の一覧から消えますが、その人が作った作品は残ります。'
						: '“Can edit” also allows starring, trashing and deleting. Removing someone takes the work out of their listing; any work they made from it stays theirs.'}
				</p>
			{/if}

			</section>
			{#if error}<div class="share-error" role="alert">{error}</div>{/if}
		</div>
	</div>
</div>

<style>
	.modal-backdrop {
		position: fixed;
		inset: 0;
		background: rgba(0, 0, 0, 0.45);
		display: flex;
		align-items: center;
		justify-content: center;
		/* The library occupies z-index 401; its share dialog must cover it. */
		z-index: 500;
	}
	.share-modal {
		background: var(--panel-bg);
		color: var(--fg);
		border: 1px solid var(--border);
		border-radius: 12px;
		width: min(34rem, 92vw);
		max-height: 86vh;
		overflow: auto;
		padding: 1rem 1.1rem 1.2rem;
	}
	.modal-head {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: 1rem;
	}
	.share-title { font-weight: 600; }
	.share-sub {
		font-size: 0.85em;
		opacity: 0.75;
		overflow-wrap: anywhere;
	}
	.share-body { margin-top: 0.9rem; display: grid; gap: 0.8rem; }
	.share-section + .share-section { border-top: 1px solid var(--border); padding-top: 0.8rem; }
	.share-section h3 { margin: 0 0 0.5rem; font-size: var(--ui-font-size-14); }
	.share-group-control { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 0.5rem; margin-top: 0.7rem; }
	.share-note, .share-help { font-size: 0.85em; opacity: 0.8; margin: 0; }
	.share-error { font-size: 0.85em; color: var(--danger, #c0392b); }
	.share-list { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.4rem; }
	.share-row {
		display: grid;
		grid-template-columns: auto 1fr auto auto;
		gap: 0.5rem;
		align-items: center;
	}
	.share-kind, .share-permission { font-size: 0.8em; opacity: 0.75; }
	.share-name { overflow-wrap: anywhere; }
	.share-add {
		display: flex;
		flex-wrap: wrap;
		gap: 0.4rem;
		align-items: center;
	}
	.share-add select, .share-add input {
		padding: var(--btn-sm-padding);
		border-radius: var(--btn-sm-radius);
		font-size: var(--btn-sm-font-size);
		background: var(--input-bg, var(--panel-bg));
		color: var(--fg);
		border: 1px solid var(--border);
	}
	.action-btn {
		padding: var(--btn-sm-padding);
		border-radius: var(--btn-sm-radius);
		font-size: var(--btn-sm-font-size);
		background: var(--action-bg);
		color: var(--action-fg);
		border: 1px solid var(--border);
		cursor: pointer;
	}
	.action-btn.has-icon { display: inline-flex; align-items: center; justify-content: center; gap: 5px; }
	.action-btn:hover:not(:disabled) { background: var(--action-hover); }
	.accent-btn {
		padding: var(--btn-sm-padding);
		border-radius: var(--btn-sm-radius);
		font-size: var(--btn-sm-font-size);
		background: var(--accent);
		color: var(--accent-fg);
		border: 1px solid transparent;
		cursor: pointer;
	}
	.action-btn:disabled, .accent-btn:disabled { opacity: 0.55; cursor: default; }
</style>
