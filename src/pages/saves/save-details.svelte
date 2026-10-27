<script lang="ts">
	import { openUrl } from '@tauri-apps/plugin-opener';
	import ArrowDownUpIcon from '@lucide/svelte/icons/arrow-down-up';
	import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
	import HistoryIcon from '@lucide/svelte/icons/history';
	import PlayIcon from '@lucide/svelte/icons/play';
	import RotateCcwIcon from '@lucide/svelte/icons/rotate-ccw';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
	import { toast } from 'svelte-sonner';

	import * as AlertDialog from '@/components/ui/alert-dialog';
	import { Button } from '@/components/ui/button';

	import { formatSize, formatWhen, t } from '@/lib/i18n';
	import type { Save } from '@/lib/models';
	import {
		LaunchStore,
		LoadOrderStore,
		ProfilesStore,
		SavesStore,
		WorkshopDownloadsStore,
		type MissingItem,
	} from '@/lib/store';
	import { toastError } from '@/lib/utils';

	let { save }: { save: Save } = $props();

	const downloadsStore = WorkshopDownloadsStore.get();
	const launchStore = LaunchStore.get();
	const loadOrderStore = LoadOrderStore.get();
	const profilesStore = ProfilesStore.get();
	const savesStore = SavesStore.get();

	let isConfirmingReplace = $state(false);
	let isConfirmingDelete = $state(false);

	const profile = $derived(profilesStore.active);
	const profileName = $derived(profile?.name ?? '');
	const compatibility = $derived(savesStore.compatibilityOf(save));
	const exactMods = $derived(savesStore.exactMods(save));
	const enabledCount = $derived(
		savesStore
			.entriesOf(save)
			.filter((entry) => entry.kind === 'mod' && entry.enabled).length
	);

	function run(task: Promise<void>): void {
		task.catch(toastError);
	}

	function fix(item: MissingItem): void {
		const mod = item.mod;
		if (item.reason === 'gone') {
			if (item.entry.mod_source === 'steam' && item.entry.mod_ref)
				run(
					downloadsStore.subscribe([
						{
							source_ref: item.entry.mod_ref,
							title: item.entry.title,
						},
					])
				);
			else if (mod?.page_url) void openUrl(mod.page_url);
			return;
		}
		if (!mod || !profile) return;
		if (item.reason === 'notInProfile')
			run(loadOrderStore.appendMods(profile.id, [mod]));
		else {
			const row = loadOrderStore.slotsByModId[mod.id];
			if (row) run(loadOrderStore.setEnabled([row], true));
		}
	}

	function fixLabel(item: MissingItem): string | null {
		if (item.reason === 'gone') {
			if (item.entry.mod_source === 'steam')
				return t('saves.details.resubscribe');
			return item.mod?.page_url ? t('saves.details.openOnNexus') : null;
		}
		return item.reason === 'notInProfile'
			? t('saves.details.add')
			: t('saves.details.turnOn');
	}

	async function replaceProfile(): Promise<void> {
		isConfirmingReplace = false;
		await savesStore.replaceProfile(save);
		toast.success(
			t('saves.replaceConfirm.done', {
				profile: profileName,
				save: save.file_name,
			})
		);
	}

	async function deleteSave(): Promise<void> {
		isConfirmingDelete = false;
		await savesStore.delete(save);
	}

	function onkeydown(event: KeyboardEvent): void {
		if (event.key !== 'Delete' || event.target instanceof HTMLInputElement)
			return;
		event.preventDefault();
		isConfirmingDelete = true;
	}
</script>

<svelte:window {onkeydown} />

{#snippet section(
	title: string,
	count: number,
	colour: string,
	sign: string,
	items: readonly {
		key: number;
		title: string;
		why: string;
		action?: () => void;
		actionLabel?: string | null;
	}[]
)}
	{#if count}
		<div class="flex flex-col gap-1">
			<h3
				class="flex items-center gap-2 text-xs font-semibold uppercase {colour}"
			>
				{title}
				<span class="font-mono normal-case">{count}</span>
			</h3>
			{#each items as item (item.key)}
				<div class="flex items-center gap-2 text-sm">
					<span class="w-3 shrink-0 text-center font-mono {colour}"
						>{sign}</span
					>
					<span class="min-w-0 flex-1 truncate text-foreground"
						>{item.title}</span
					>
					<span class="shrink-0 text-xs text-muted-foreground"
						>{item.why}</span
					>
					{#if item.action && item.actionLabel}
						<Button variant="link" size="xs" onclick={item.action}>
							{item.actionLabel}
						</Button>
					{/if}
				</div>
			{/each}
		</div>
	{/if}
{/snippet}

<aside
	class="flex w-[36%] max-w-96 min-w-72 shrink-0 flex-col gap-5 overflow-y-auto border-l border-line px-5 py-5"
>
	<div class="flex flex-col gap-1">
		<h2 class="text-lg font-semibold break-all text-foreground">
			{save.file_name}
		</h2>
		<span class="text-xs text-muted-foreground">
			{compatibility
				? t('saves.details.meta', {
						when: formatWhen(save.modified_at),
						size: formatSize(save.size_bytes),
						profile: compatibility.launch.profile_name ?? '',
						count: compatibility.entryCount,
					})
				: t('saves.details.metaNoSnapshot', {
						when: formatWhen(save.modified_at),
						size: formatSize(save.size_bytes),
					})}
		</span>
	</div>

	{#if compatibility}
		<div
			class="flex items-start gap-2 rounded-md bg-fill-1 px-3 py-2.5 text-sm"
		>
			{#if compatibility.verdict === 'ok'}
				<CircleCheckIcon
					class="mt-0.5 size-4 shrink-0 text-status-ok"
				/>
				<span
					>{t('saves.details.verdictOk', {
						profile: profileName,
					})}</span
				>
			{:else if compatibility.verdict === 'order'}
				<ArrowDownUpIcon
					class="mt-0.5 size-4 shrink-0 text-status-win"
				/>
				<span>
					{t('saves.details.verdictOrder', {
						profile: profileName,
						count: compatibility.moved.length,
					})}
				</span>
			{:else}
				<TriangleAlertIcon
					class="mt-0.5 size-4 shrink-0 text-status-lose"
				/>
				<span>
					{t('saves.details.verdictBad', {
						profile: profileName,
						missing: compatibility.missing.length,
						extra: compatibility.extra.length,
						moved: compatibility.moved.length,
					})}
				</span>
			{/if}
		</div>
		<div class="flex flex-col gap-4">
			{@render section(
				t('saves.details.missing'),
				compatibility.missing.length,
				'text-status-missing',
				'−',
				compatibility.missing.map((item) => ({
					key: item.entry.id,
					title: item.mod?.displayTitle ?? item.entry.title,
					why: t(`saves.details.${item.reason}`),
					action: () => fix(item),
					actionLabel: fixLabel(item),
				}))
			)}
			{@render section(
				t('saves.details.extra'),
				compatibility.extra.length,
				'text-status-update',
				'+',
				compatibility.extra.map((row) => ({
					key: row.mod.id,
					title: row.mod.displayTitle,
					why: t('saves.details.addedToProfile'),
				}))
			)}
			{@render section(
				t('saves.details.moved'),
				compatibility.moved.length,
				'text-status-win',
				'↕',
				compatibility.moved.map((item) => ({
					key: item.row.mod.id,
					title: item.row.mod.displayTitle,
					why: t('saves.details.movedFromTo', {
						from: item.from,
						to: item.to,
					}),
				}))
			)}
		</div>
	{:else}
		<p class="text-sm text-muted-foreground">
			{t('saves.details.noSnapshot')}
		</p>
	{/if}

	<div class="mt-auto flex flex-col gap-2">
		<button
			type="button"
			class="group flex cursor-pointer items-center gap-4 rounded-xl bg-linear-to-br from-pink to-pink-deep px-4 py-3.5 text-left text-pink-ink shadow-[0_10px_28px_rgba(255,77,148,0.28)] transition-[transform,box-shadow] duration-150 hover:shadow-[0_14px_36px_rgba(255,77,148,0.4)] active:scale-[0.99] disabled:cursor-default disabled:opacity-60 disabled:shadow-none"
			disabled={launchStore.isRunning || launchStore.isLaunching}
			onclick={() => run(launchStore.play({ save }))}
		>
			<span
				class="grid size-10 shrink-0 place-items-center rounded-full bg-black/15 transition-transform duration-150 group-hover:scale-110"
			>
				<PlayIcon class="size-4 fill-current" />
			</span>
			<span class="flex min-w-0 flex-col gap-0.5">
				<b
					class="font-engraved text-[15px] font-bold tracking-[0.18em] uppercase"
				>
					{t('saves.actions.continueTitle')}
				</b>
				<span class="text-[13px] text-pink-ink/75">
					{t('saves.actions.continueHint', { profile: profileName })}
				</span>
			</span>
		</button>
		{#if compatibility}
			<button
				type="button"
				class="flex items-start gap-3 rounded-md px-3 py-2.5 text-left hover:bg-fill-1 disabled:opacity-50"
				disabled={!exactMods ||
					launchStore.isRunning ||
					launchStore.isLaunching}
				onclick={() =>
					exactMods &&
					run(
						launchStore.play({
							save,
							mods: exactMods,
							snapshotLaunchId: compatibility.launch.id,
						})
					)}
			>
				<HistoryIcon class="mt-0.5 size-4 shrink-0 text-foreground-2" />
				<span class="flex flex-col gap-0.5">
					<b class="text-sm font-semibold text-foreground">
						{t('saves.actions.exactTitle')}
					</b>
					<span class="text-xs text-muted-foreground">
						{exactMods
							? t('saves.actions.exactHint', {
									count: enabledCount,
								})
							: t('saves.actions.exactBlocked')}
					</span>
				</span>
			</button>
			<button
				type="button"
				class="flex items-start gap-3 rounded-md px-3 py-2.5 text-left hover:bg-fill-1"
				onclick={() => (isConfirmingReplace = true)}
			>
				<RotateCcwIcon
					class="mt-0.5 size-4 shrink-0 text-foreground-2"
				/>
				<span class="flex flex-col gap-0.5">
					<b class="text-sm font-semibold text-foreground">
						{t('saves.actions.replaceTitle')}
					</b>
					<span class="text-xs text-muted-foreground">
						{t('saves.actions.replaceHint', {
							profile: profileName,
						})}
					</span>
				</span>
			</button>
		{/if}
		<div class="flex justify-end pt-1">
			<Button
				variant="destructive-outline"
				size="sm"
				onclick={() => (isConfirmingDelete = true)}
			>
				<Trash2Icon />
				{t('saves.actions.delete')}
			</Button>
		</div>
	</div>
</aside>

<AlertDialog.Root bind:open={isConfirmingReplace}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>
				{t('saves.replaceConfirm.title', {
					profile: profileName,
					save: save.file_name,
				})}
			</AlertDialog.Title>
			<AlertDialog.Description>
				{t('saves.replaceConfirm.description')}
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{t('common.cancel')}</AlertDialog.Cancel>
			<AlertDialog.Action
				variant="destructive"
				onclick={() => run(replaceProfile())}
			>
				{t('saves.replaceConfirm.confirm')}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>

<AlertDialog.Root bind:open={isConfirmingDelete}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>
				{t('saves.deleteConfirm.title', { save: save.file_name })}
			</AlertDialog.Title>
			<AlertDialog.Description>
				{t('saves.deleteConfirm.description')}
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{t('common.cancel')}</AlertDialog.Cancel>
			<AlertDialog.Action
				variant="destructive"
				onclick={() => run(deleteSave())}
			>
				{t('saves.deleteConfirm.confirm')}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
