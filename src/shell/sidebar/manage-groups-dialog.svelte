<script lang="ts">
	import { DragList } from '@7otion-tauri/drag';
	import GripVerticalIcon from '@lucide/svelte/icons/grip-vertical';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import SearchIcon from '@lucide/svelte/icons/search';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';
	import XIcon from '@lucide/svelte/icons/x';

	import DeleteGroupDialog from '@/components/delete-group-dialog.svelte';
	import NewGroupDialog from '@/components/new-group-dialog.svelte';
	import * as AlertDialog from '@/components/ui/alert-dialog';
	import { Button } from '@/components/ui/button';
	import { Checkbox } from '@/components/ui/checkbox';
	import * as Dialog from '@/components/ui/dialog';
	import * as InputGroup from '@/components/ui/input-group';

	import { t } from '@/lib/i18n';
	import type { Group } from '@/lib/models';
	import { Selection } from '@/lib/selection.svelte';
	import { GamesStore, GroupsStore } from '@/lib/store';

	import GroupRow from './group-row.svelte';

	let { open = $bindable(false) }: { open: boolean } = $props();

	const gamesStore = GamesStore.get();
	const groupsStore = GroupsStore.get();

	let query = $state('');
	let isCreating = $state(false);
	let deleting = $state<Group | null>(null);
	let deletingMany = $state<Group[]>([]);
	let isDeletingMany = false;

	const isFiltering = $derived(query.trim() !== '');
	const rows = $derived(
		isFiltering
			? groupsStore.list.filter((group) =>
					group.name
						.toLowerCase()
						.includes(query.trim().toLowerCase())
				)
			: groupsStore.list
	);
	const ids = $derived(rows.map((row) => row.id));
	const selection = new Selection(() => ids);
	const dragList = new DragList<number>({
		keys: () => ids,
		reorder: (order) => groupsStore.reorderGroups(order),
		isLocked: () => isFiltering,
	});
	const selected = $derived(
		groupsStore.list.filter((group) => selection.has(group.id))
	);
	const linkedNames = $derived(
		[
			...new Set(
				deletingMany.flatMap((group) =>
					groupsStore
						.linkedProfiles(group)
						.map((profile) => profile.name)
				)
			),
		].join(', ')
	);

	async function removeMany(): Promise<void> {
		if (isDeletingMany) return;
		isDeletingMany = true;
		try {
			await groupsStore.deleteMany(deletingMany);
			selection.clear();
			deletingMany = [];
		} finally {
			isDeletingMany = false;
		}
	}

	function reset(): void {
		query = '';
		selection.clear();
	}
</script>

<Dialog.Root bind:open onOpenChange={(isOpen) => !isOpen && reset()}>
	<Dialog.Content
		class="flex h-[min(680px,calc(100vh-var(--h-titlebar)-2rem))] w-[720px] flex-col sm:max-w-[calc(100%-2rem)]"
	>
		<Dialog.Header>
			<Dialog.Title>{t('groups.manage.title')}</Dialog.Title>
			<Dialog.Description>
				{t('groups.manage.description', {
					game: gamesStore.current!.title,
					count: groupsStore.list.length,
				})}
			</Dialog.Description>
		</Dialog.Header>

		<div class="flex items-center gap-2">
			<InputGroup.Root class="w-[260px]">
				<InputGroup.Addon><SearchIcon /></InputGroup.Addon>
				<InputGroup.Input
					type="search"
					placeholder={t('groups.manage.filter')}
					aria-label={t('groups.manage.filter')}
					bind:value={query}
				/>
			</InputGroup.Root>
			<span class="flex-1"></span>
			<Button onclick={() => (isCreating = true)}>
				<PlusIcon />
				{t('groups.newGroup')}
			</Button>
		</div>

		<div class="flex min-h-0 flex-1 flex-col">
			<div
				class="grid h-8 grid-cols-[18px_16px_minmax(0,1fr)_64px_88px] items-center gap-x-3 border-b px-3 text-sm font-semibold"
			>
				<Checkbox
					checked={selection.isAll}
					indeterminate={selection.isSome}
					aria-label={t('common.selectAll')}
					onCheckedChange={() => selection.toggleAll()}
				/>
				<span></span>
				<span>{t('groups.manage.columns.group')}</span>
				<span class="text-center"
					>{t('groups.manage.columns.mods')}</span
				>
				<span class="text-right">
					{t('groups.manage.columns.linkedIn')}
				</span>
			</div>

			<div class="min-h-0 flex-1 overflow-y-auto">
				<ul {@attach dragList.attach} class="flex flex-col gap-px py-1">
					{#each rows as group (group.id)}
						<GroupRow
							{group}
							canDrag={!isFiltering}
							isLifted={dragList.isLifted(group.id)}
							{selection}
							ondelete={() => (deleting = group)}
						/>
					{/each}
				</ul>
				{#if !rows.length}
					<p class="px-3 py-6 text-md text-muted-foreground">
						{isFiltering
							? t('groups.manage.noMatch', {
									query: query.trim(),
								})
							: t('groups.noneTitle')}
					</p>
				{/if}
			</div>

			{#if selected.length >= 2}
				<div
					class="mb-1 flex items-center gap-1.5 self-center rounded-lg bg-surface-1 py-1.5 pr-1.5 pl-4 shadow-pop"
				>
					<b class="mr-2 text-md font-semibold">
						{t('common.selectedCount', { count: selected.length })}
					</b>
					<Button
						variant="destructive-outline"
						size="sm"
						onclick={() => (deletingMany = selected)}
					>
						<Trash2Icon />
						{t('common.delete')}
					</Button>
					<Button
						variant="ghost"
						size="icon-sm"
						aria-label={t('common.clearSelection')}
						onclick={() => selection.clear()}
					>
						<XIcon />
					</Button>
				</div>
			{/if}
		</div>

		<Dialog.Footer class="items-center sm:justify-between">
			<p
				class="inline-flex items-center gap-1.5 text-sm text-muted-foreground"
			>
				<GripVerticalIcon class="size-4" />
				{t('groups.manage.dragHint')}
			</p>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button {...props}>{t('common.done')}</Button>
				{/snippet}
			</Dialog.Close>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<NewGroupDialog bind:open={isCreating} />
<DeleteGroupDialog bind:group={deleting} />

<AlertDialog.Root
	open={deletingMany.length > 0}
	onOpenChange={(isOpen) => !isOpen && (deletingMany = [])}
>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>
				{t('groups.deleteMany.title', { count: deletingMany.length })}
			</AlertDialog.Title>
			<AlertDialog.Description>
				{t('groups.deleteMany.description', {
					names: deletingMany.map((group) => group.name).join(', '),
				})}
				{#if linkedNames}
					{t('groups.deleteMany.linked', { names: linkedNames })}
				{/if}
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{t('common.cancel')}</AlertDialog.Cancel>
			<AlertDialog.Action variant="destructive" onclick={removeMany}>
				{t('groups.deleteMany.confirm')}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
