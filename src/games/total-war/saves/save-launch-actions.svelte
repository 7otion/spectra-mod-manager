<script lang="ts">
	import { toast } from 'svelte-sonner';
	import InfoIcon from '@lucide/svelte/icons/info';
	import LayersIcon from '@lucide/svelte/icons/layers';
	import LockIcon from '@lucide/svelte/icons/lock';
	import PlayIcon from '@lucide/svelte/icons/play';
	import RotateCcwIcon from '@lucide/svelte/icons/rotate-ccw';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';

	import * as AlertDialog from '@/components/ui/alert-dialog';
	import { Button } from '@/components/ui/button';

	import { t } from '@/lib/i18n';
	import { ModTable } from '@/lib/mod-table/mod-table-state.svelte';
	import type { Save } from '@/lib/models';
	import {
		LaunchStore,
		ProfilesStore,
		SavesStore,
		type Compatibility,
	} from '@/lib/store';

	type Props = {
		save: Save;
		compatibility: Compatibility | null;
	};

	let { save, compatibility }: Props = $props();

	const launchStore = LaunchStore.get();
	const profilesStore = ProfilesStore.get();
	const savesStore = SavesStore.get();

	let isConfirmingReplace = $state(false);
	let isConfirmingDelete = $state(false);

	const profileName = $derived(profilesStore.active?.name ?? '');
	const exactMods = $derived(savesStore.exactMods(save));
	const isBusy = $derived(launchStore.isRunning || launchStore.isLaunching);
	const unknownCount = $derived(
		compatibility?.wanted.filter((item) => !savesStore.isLaunchable(item))
			.length ?? 0
	);
	const note = $derived.by(() => {
		if (!compatibility) return null;
		if (!exactMods)
			return {
				icon: LockIcon,
				text: t('saves.actions.exactBlocked', {
					total: compatibility.wanted.length,
					count: unknownCount,
				}),
			};
		if (!save.details)
			return { icon: InfoIcon, text: t('saves.actions.noTurns') };
		if (compatibility.verdict === 'ok')
			return { icon: InfoIcon, text: t('saves.actions.clean') };
		return null;
	});

	function loadExactly(): void {
		if (!exactMods) return;
		void launchStore.play({
			save,
			mods: exactMods,
			snapshotLaunchId: compatibility?.launch?.id,
		});
	}

	async function replaceProfile(): Promise<void> {
		isConfirmingReplace = false;
		await savesStore.replaceProfile(save);
		toast.success(
			t('saves.replaceConfirm.done', {
				profile: profileName,
				save: save.details?.save_name ?? save.file_name,
			})
		);
	}

	async function deleteSave(): Promise<void> {
		isConfirmingDelete = false;
		await savesStore.delete(save);
	}

	function onkeydown(event: KeyboardEvent): void {
		if (
			event.key !== 'Delete' ||
			event.defaultPrevented ||
			savesStore.detailsMod ||
			ModTable.isTyping(event.target) ||
			ModTable.isInDialog(event.target) ||
			(event.target instanceof Element &&
				event.target.closest('[role="menu"]'))
		)
			return;
		event.preventDefault();
		isConfirmingDelete = true;
	}
</script>

<svelte:window {onkeydown} />

<footer class="flex shrink-0 items-center gap-2 px-3.5 py-3">
	<Button
		variant="signal"
		class="h-9 rounded-lg px-4 text-md font-bold"
		disabled={isBusy}
		onclick={() => launchStore.play({ save })}
	>
		<PlayIcon class="fill-current" />
		{t('saves.actions.continue')}
	</Button>
	{#if compatibility}
		<Button
			variant="secondary"
			class="px-2.5 text-sm"
			disabled={!exactMods || isBusy}
			onclick={loadExactly}
		>
			<LayersIcon />
			{t('saves.actions.exact')}
		</Button>
		<Button
			variant="secondary"
			class="px-2.5 text-sm"
			onclick={() => (isConfirmingReplace = true)}
		>
			<RotateCcwIcon />
			{t('saves.actions.replace')}
		</Button>
	{/if}
	{#if note}
		<p
			class="m-0 ml-1.5 flex min-w-0 flex-1 items-center gap-1.5 text-xs text-detail-soft"
			title={note.text}
		>
			<note.icon class="size-3.5 shrink-0" />
			<span class="truncate">{note.text}</span>
		</p>
	{:else}
		<span class="flex-1"></span>
	{/if}
	<Button
		variant="destructive"
		class="shrink-0 px-2.5 text-sm"
		title={t('saves.actions.deleteHint')}
		onclick={() => (isConfirmingDelete = true)}
	>
		<Trash2Icon />
		{t('saves.actions.delete')}
	</Button>
</footer>

<AlertDialog.Root bind:open={isConfirmingReplace}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>
				{t('saves.replaceConfirm.title', {
					profile: profileName,
					save: save.details?.save_name ?? save.file_name,
				})}
			</AlertDialog.Title>
			<AlertDialog.Description>
				{t('saves.replaceConfirm.description')}
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{t('common.cancel')}</AlertDialog.Cancel>
			<AlertDialog.Action variant="destructive" onclick={replaceProfile}>
				{t('saves.replaceConfirm.confirm')}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>

<AlertDialog.Root bind:open={isConfirmingDelete}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>
				{t('saves.deleteConfirm.title', {
					save: save.details?.save_name ?? save.file_name,
				})}
			</AlertDialog.Title>
			<AlertDialog.Description>
				{t('saves.deleteConfirm.description')}
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{t('common.cancel')}</AlertDialog.Cancel>
			<AlertDialog.Action variant="destructive" onclick={deleteSave}>
				{t('saves.deleteConfirm.confirm')}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
