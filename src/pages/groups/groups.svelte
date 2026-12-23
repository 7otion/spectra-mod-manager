<script lang="ts" module>
	import { buttonVariants } from '@/components/ui/button';

	const REMOVE_BUTTON = [
		buttonVariants({ variant: 'ghost', size: 'icon-sm' }),
		'opacity-0 transition-opacity duration-120 group-hover:opacity-100 hover:text-status-missing focus-visible:opacity-100',
	].join(' ');
	const BAND_HEIGHT = 36;
</script>

<script lang="ts">
	import Columns3CogIcon from '@lucide/svelte/icons/columns-3-cog';
	import InfoIcon from '@lucide/svelte/icons/info';
	import Layers2Icon from '@lucide/svelte/icons/layers-2';
	import PencilIcon from '@lucide/svelte/icons/pencil';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import SearchIcon from '@lucide/svelte/icons/search';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';
	import XIcon from '@lucide/svelte/icons/x';

	import DeleteGroupDialog from '@/components/delete-group-dialog.svelte';
	import ModDetailsPanel from '@/components/mod-details/mod-details-panel.svelte';
	import NewGroupDialog from '@/components/new-group-dialog.svelte';
	import NoticeStrip from '@/components/notices/notice-strip.svelte';
	import PageHeader from '@/components/page-header.svelte';
	import RenameGroupDialog from '@/components/rename-group-dialog.svelte';
	import SeparatorDialog from '@/components/separator-dialog.svelte';
	import TagColorPicker from '@/components/tag-color-picker.svelte';
	import * as AlertDialog from '@/components/ui/alert-dialog';
	import { Button } from '@/components/ui/button';
	import * as ContextMenu from '@/components/ui/context-menu';
	import * as InputGroup from '@/components/ui/input-group';
	import { Kbd } from '@/components/ui/kbd';
	import * as Popover from '@/components/ui/popover';

	import { t } from '@/lib/i18n';
	import Message from '@/lib/i18n/message.svelte';
	import { ModPicker } from '@/lib/mod-picker/mod-picker-state.svelte';
	import ModPickerPanel from '@/lib/mod-picker/mod-picker.svelte';
	import BandRow from '@/lib/mod-table/band-row.svelte';
	import { ModTable } from '@/lib/mod-table/mod-table-state.svelte';
	import ModTableView from '@/lib/mod-table/mod-table.svelte';
	import { X, icon } from '@/lib/mod-table/row-icons.svelte';
	import type { Group, Mod, Separator } from '@/lib/models';
	import {
		GroupsStore,
		LibraryStore,
		TableLayoutStore,
		type GroupListRow,
		type GroupListModRow,
	} from '@/lib/store';
	import { tagColor } from '@/lib/tag-swatches';

	import { GROUPS_LAYOUT } from './groups-layout';

	const groupsStore = GroupsStore.get();
	const libraryStore = LibraryStore.get();
	const tableLayoutStore = TableLayoutStore.get();

	const group = $derived(groupsStore.selected);
	const entries = $derived(group ? groupsStore.modsOf(group) : []);
	const linked = $derived(group ? groupsStore.linkedProfiles(group) : []);

	let search = $state('');
	let searchInput = $state<HTMLInputElement | null>(null);
	let isCreating = $state(false);
	let editingSeparator = $state<Separator | null>(null);
	let renaming = $state<Group | null>(null);
	let deleting = $state<Group | null>(null);
	let removing = $state.raw<readonly Mod[]>([]);

	const query = $derived(search.trim().toLowerCase());
	const rows = $derived.by((): GroupListRow[] => {
		if (!group) return [];
		const visible = groupsStore.visibleRowsOf(group);
		if (!query) return visible;
		return groupsStore
			.rowsOf(group)
			.filter((row) => row.kind === 'mod' && matches(row.mod));
	});

	const picker = new ModPicker({
		isOpen: () => groupsStore.isPicking,
		excludeIds: () => entries.map((entry) => entry.mod.id),
		openDetails: (mod) => table.openDetails(mod),
	});

	const table = new ModTable<GroupListRow>({
		layout: tableLayoutStore.layoutOf(GROUPS_LAYOUT),
		settingsTitleKey: 'groups.table.title',
		rows: () => rows,
		keyOf: (row) => row.key,
		modOf: (row) => (row as GroupListModRow).mod,
		isModRow: (row) => row.kind === 'mod',
		heightOf: (row) => (row.kind === 'mod' ? null : BAND_HEIGHT),
		numberOf: (row) => (row as GroupListModRow).number,
		isSelectable: true,
		isNumbered: true,
		rowActionsWidth: '32px',
		drag: {
			reorder: (keys) => groupsStore.reorder(group!, keys),
			unitOf: (key) => groupsStore.unitOf(group!, key),
			isLocked: () => query !== '',
			accepts: (drag) => drag.source === picker.table.drag && !query,
			insert: insertFromPicker,
		},
	});

	function matches(mod: Mod): boolean {
		return libraryStore.searchTextOf(mod).includes(query);
	}

	async function insertFromPicker(
		keys: readonly number[],
		index: number
	): Promise<readonly number[]> {
		const target = group!;
		const present = new Set(entries.map((entry) => entry.mod.id));
		const mods = picker.modsFor(keys).filter((mod) => !present.has(mod.id));
		if (!mods.length) return [];
		await groupsStore.insertMods(target, mods, index);
		return mods.map((mod) => mod.id);
	}

	function onkeydown(event: KeyboardEvent): void {
		table.handlePageKeydown(event, {
			searchInput,
			picker,
			isPicking: () => groupsStore.isPicking,
			closePicker: () => (groupsStore.isPicking = false),
			onDelete: () => askRemove(selectedMods()),
		});
	}

	function selectedMods(): Mod[] {
		return entries
			.filter((entry) => table.selection!.has(entry.mod.id))
			.map((entry) => entry.mod);
	}

	function askRemove(mods: readonly Mod[]): void {
		if (!mods.length) return;
		if (linked.length) removing = mods;
		else void remove(mods);
	}

	async function remove(mods: readonly Mod[]): Promise<void> {
		await groupsStore.removeMods(group!, mods);
	}

	async function confirmRemove(): Promise<void> {
		const mods = removing;
		removing = [];
		await remove(mods);
	}

	function modsIn(menuRows: readonly GroupListRow[]): Mod[] {
		return menuRows.flatMap((row) => (row.kind === 'mod' ? [row.mod] : []));
	}
</script>

<svelte:window {onkeydown} />

{#if !group}
	<div class="flex flex-1 flex-col items-center justify-center gap-4 pb-16">
		<span class="grid size-18 place-items-center rounded-full bg-fill-1">
			<Layers2Icon class="size-6 text-muted-foreground" />
		</span>
		<p class="text-xl font-semibold">{t('groups.noneTitle')}</p>
		<p class="max-w-md text-center">
			{t('groups.noneDescription')}
		</p>
		<Button onclick={() => (isCreating = true)}>
			<PlusIcon />
			{t('groups.newGroup')}
		</Button>
	</div>
{:else}
	<div class="relative flex min-h-0 flex-1 flex-col">
		<PageHeader title={group.name}>
			<Button variant="ghost" onclick={() => (renaming = group)}>
				<PencilIcon />
				{t('groups.renameGroup')}
			</Button>
			<Popover.Root>
				<Popover.Trigger class={buttonVariants({ variant: 'ghost' })}>
					<span
						class="size-3 rounded-full"
						style:background-color={tagColor(group.color)}
					></span>
					{t('colorPicker.change')}
				</Popover.Trigger>
				<Popover.Content align="start" class="w-80 p-3">
					<TagColorPicker
						color={group.color ?? 'ash'}
						onpick={(picked) => groupsStore.recolor(group, picked)}
					/>
				</Popover.Content>
			</Popover.Root>
			<Button
				variant="destructive-outline"
				onclick={() => (deleting = group)}
			>
				<Trash2Icon />
				{t('groups.deleteGroup')}
			</Button>
			<InputGroup.Root class="ml-4 flex-1">
				<InputGroup.Addon><SearchIcon /></InputGroup.Addon>
				<InputGroup.Input
					type="search"
					placeholder={t('groups.search.placeholder', {
						count: entries.length,
					})}
					aria-label={t('groups.search.label')}
					bind:ref={searchInput}
					bind:value={search}
				/>
				<InputGroup.Addon align="inline-end"
					><Kbd>{t('shortcuts.ctrl', { key: 'F' })}</Kbd
					></InputGroup.Addon
				>
			</InputGroup.Root>

			{#snippet toolbar()}
				<div
					class="flex flex-1 items-center gap-3 text-md text-muted-foreground"
				>
					<p
						class="flex items-center gap-4 text-md font-medium text-muted-foreground"
					>
						<span>
							<Message
								key="sidebar.groups.mods"
								values={{ count: entries.length }}
							>
								{#snippet value(text)}
									<b class="font-bold text-foreground-2"
										>{text}</b
									>
								{/snippet}
							</Message>
						</span>
						<span>
							{#if linked.length}
								<Message
									key="groups.linkedCount"
									values={{ count: linked.length }}
								>
									{#snippet value(text)}
										<b class="font-bold text-foreground-2"
											>{text}</b
										>
									{/snippet}
								</Message>
							{:else}
								{t('sidebar.groups.notLinked')}
							{/if}
						</span>
					</p>
					<InfoIcon class="size-4 shrink-0 text-status-update" />
					<span class="flex-1">
						{linked.length
							? t('groups.callout', { count: linked.length })
							: t('groups.calloutUnlinked')}
					</span>
					<NoticeStrip />
					<Button
						variant="outline"
						aria-haspopup="dialog"
						onclick={() => (table.isSettingsOpen = true)}
					>
						<Columns3CogIcon />
						{t('modTable.settingsButton')}
					</Button>
				</div>
			{/snippet}
		</PageHeader>

		<ModTableView
			{table}
			class="mx-9"
			isEmpty={!rows.length && !entries.length && !groupsStore.isPicking}
		>
			{#snippet empty()}
				<p class="px-11 py-6 text-md text-muted-foreground select-none">
					{t('groups.empty')}
				</p>
			{/snippet}
			{#snippet noRows()}
				<p class="px-11 py-6 text-md text-muted-foreground select-none">
					{entries.length ? t('groups.noMatch') : t('groups.empty')}
				</p>
			{/snippet}
			{#snippet band(row)}
				{#if row.kind === 'separator'}
					{@const separator = row.separator}
					<BandRow
						kind="separator"
						title={separator.title}
						color={separator.background_color}
						meta={t('loadOrder.band.mods', {
							count: row.mods.length,
						})}
						isCollapsed={row.entry.collapsed}
						range={row.mods.length
							? t('loadOrder.band.range', {
									first: row.mods[0].number,
									last: row.mods[row.mods.length - 1].number,
								})
							: ''}
						editLabel={t('loadOrder.band.editSeparator')}
						oncollapse={(isCollapsed) =>
							groupsStore.setCollapsed(row, isCollapsed)}
						onedit={() => (editingSeparator = separator)}
					/>
				{/if}
			{/snippet}
			{#snippet rowMenu(menuRows)}
				{@const first = menuRows[0]}
				{#if first?.kind === 'separator'}
					<ContextMenu.Item
						onSelect={() =>
							groupsStore.setCollapsed(
								first,
								!first.entry.collapsed
							)}
					>
						{first.entry.collapsed
							? t('modTable.band.expand')
							: t('modTable.band.collapse')}
					</ContextMenu.Item>
					<ContextMenu.Item
						onSelect={() => (editingSeparator = first.separator)}
					>
						{t('loadOrder.band.editSeparator')}
					</ContextMenu.Item>
					<ContextMenu.Separator />
					<ContextMenu.Item
						variant="destructive"
						onSelect={() => groupsStore.deleteSeparator(first)}
					>
						{t('loadOrder.menu.deleteSeparator')}
					</ContextMenu.Item>
				{:else if first}
					<ContextMenu.Item
						variant="destructive"
						onSelect={() => askRemove(modsIn(menuRows))}
					>
						{t('groups.removeFromGroup')}
					</ContextMenu.Item>
				{/if}
			{/snippet}
			{#snippet rowActions(row)}
				{#if row.kind === 'mod'}
					{@const mod = row.mod}
					<button
						type="button"
						class={REMOVE_BUTTON}
						aria-label={t('groups.removeFromGroup')}
						onclick={(event) => {
							event.stopPropagation();
							askRemove([mod]);
						}}
					>
						{@render icon(X, 'size-4')}
					</button>
				{/if}
			{/snippet}
			{#snippet bulkActions()}
				<Button
					variant="destructive-outline"
					size="sm"
					onclick={() => askRemove(selectedMods())}
				>
					<XIcon />
					{t('groups.removeFromGroup')}
				</Button>
			{/snippet}
		</ModTableView>

		{#if groupsStore.isPicking}
			<ModPickerPanel
				{picker}
				target={{
					kind: 'group',
					name: group.name,
					linkedCount: linked.length,
				}}
				onclose={() => (groupsStore.isPicking = false)}
			/>
		{/if}

		{#if table.detailsMod}
			<ModDetailsPanel
				mod={table.detailsMod}
				onopen={(opened) => table.openDetails(opened)}
				onclose={() => table.closeDetails()}
			/>
		{/if}
	</div>

	<SeparatorDialog bind:open={groupsStore.isCreatingSeparator} {group} />
	<SeparatorDialog
		bind:open={
			() => editingSeparator !== null,
			(isOpen) => {
				if (!isOpen) editingSeparator = null;
			}
		}
		{group}
		separator={editingSeparator}
	/>
{/if}

<NewGroupDialog bind:open={isCreating} />
<RenameGroupDialog bind:group={renaming} />
<DeleteGroupDialog bind:group={deleting} />

<AlertDialog.Root
	open={removing.length > 0}
	onOpenChange={(isOpen) => !isOpen && (removing = [])}
>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>
				{t('groups.remove.title', {
					count: removing.length,
					mod: removing[0]?.displayTitle ?? '',
					group: group?.name ?? '',
				})}
			</AlertDialog.Title>
			<AlertDialog.Description>
				{t('groups.remove.description', {
					count: linked.length,
					names: linked.map((profile) => profile.name).join(', '),
				})}
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{t('common.cancel')}</AlertDialog.Cancel>
			<AlertDialog.Action variant="destructive" onclick={confirmRemove}>
				{t('groups.remove.confirm')}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
