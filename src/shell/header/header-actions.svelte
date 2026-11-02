<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import type { LucideIcon } from '@lucide/svelte';
	import ArrowDownWideNarrowIcon from '@lucide/svelte/icons/arrow-down-wide-narrow';
	import ArrowLeftIcon from '@lucide/svelte/icons/arrow-left';
	import ComponentIcon from '@lucide/svelte/icons/component';
	import FolderIcon from '@lucide/svelte/icons/folder';
	import Layers2Icon from '@lucide/svelte/icons/layers-2';
	import LayersIcon from '@lucide/svelte/icons/layers';
	import PackageIcon from '@lucide/svelte/icons/package';
	import PanelTopIcon from '@lucide/svelte/icons/panel-top';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import RefreshCwIcon from '@lucide/svelte/icons/refresh-cw';
	import ZapIcon from '@lucide/svelte/icons/zap';

	import LinkGroupMenu from '@/components/link-group-menu.svelte';
	import { Button } from '@/components/ui/button';

	import ImportV1Dialog from '@/shell/settings/import-v1-dialog.svelte';
	import ImportProfileDialog from '@/shell/sidebar/import-profile-dialog.svelte';
	import ManageGroupsDialog from '@/shell/sidebar/manage-groups-dialog.svelte';
	import ManageProfilesDialog from '@/shell/sidebar/manage-profiles-dialog.svelte';

	import { t } from '@/lib/i18n';
	import type { MessageKey } from '@/lib/i18n/message-key';
	import {
		AppStore,
		GamesStore,
		GroupsStore,
		LoadOrderStore,
		SavesStore,
	} from '@/lib/store';

	import ForceUpdateDialog from './force-update-dialog.svelte';
	import ImportCollectionDialog from './import-collection-dialog.svelte';
	import InstallModDialog from './install-mod-dialog.svelte';
	import WorkshopDownloadsDialog from './workshop-downloads-dialog.svelte';

	type HeaderAction = {
		labelKey: MessageKey;
		icon: LucideIcon;
		isPrimary?: boolean;
		opensDialog?: boolean;
		onclick?: () => void;
	};

	const SHELL_BUTTON = 'h-7 gap-1.5 rounded-shell px-3 text-sm font-semibold';
	const SHELL_PRIMARY = 'bg-pink-deep/70 text-bone hover:bg-pink-deep/50';
	const SHELL_SECONDARY = 'bg-raised hover:bg-active aria-expanded:bg-active';

	const appStore = AppStore.get();
	const gamesStore = GamesStore.get();
	const groupsStore = GroupsStore.get();
	const loadOrderStore = LoadOrderStore.get();
	const savesStore = SavesStore.get();

	let isImporting = $state(false);
	let isForceUpdating = $state(false);
	let isManagingProfiles = $state(false);
	let isManagingGroups = $state(false);

	const LOAD_ORDER_ACTIONS: HeaderAction[] = [
		{
			labelKey: 'header.loadOrder.addMods',
			icon: PlusIcon,
			isPrimary: true,
			onclick: () =>
				(loadOrderStore.isPicking = !loadOrderStore.isPicking),
		},
		{
			labelKey: 'header.loadOrder.separator',
			icon: PanelTopIcon,
			opensDialog: true,
			onclick: () => (loadOrderStore.isCreatingSeparator = true),
		},
	];

	const LOAD_ORDER_TAIL: HeaderAction[] = [
		{
			labelKey: 'header.loadOrder.conflicts',
			icon: ZapIcon,
			onclick: () => void goto('/load-order/conflicts'),
		},
		{
			labelKey: 'header.loadOrder.sort',
			icon: ArrowDownWideNarrowIcon,
			opensDialog: true,
			onclick: () => (loadOrderStore.isSorting = true),
		},
		{
			labelKey: 'header.loadOrder.manageProfiles',
			icon: ComponentIcon,
			opensDialog: true,
			onclick: () => (isManagingProfiles = true),
		},
	];

	const GROUPS_ACTIONS: HeaderAction[] = [
		{
			labelKey: 'header.groups.addMods',
			icon: PlusIcon,
			isPrimary: true,
			onclick: () => (groupsStore.isPicking = !groupsStore.isPicking),
		},
		{
			labelKey: 'header.groups.separator',
			icon: PanelTopIcon,
			opensDialog: true,
			onclick: () => (groupsStore.isCreatingSeparator = true),
		},
		{
			labelKey: 'header.groups.manageGroups',
			icon: Layers2Icon,
			opensDialog: true,
			onclick: () => (isManagingGroups = true),
		},
	];

	const CONFLICTS_ACTIONS: HeaderAction[] = [
		{
			labelKey: 'header.conflicts.back',
			icon: ArrowLeftIcon,
			onclick: () => void goto('/load-order'),
		},
	];

	const LIBRARY_ACTIONS: HeaderAction[] = [
		{
			labelKey: 'header.library.installMod',
			icon: PackageIcon,
			isPrimary: true,
			opensDialog: true,
			onclick: () => appStore.openInstallMod(),
		},
	];

	const WORKSHOP_ACTIONS: HeaderAction[] = [
		{
			labelKey: 'header.library.importCollection',
			icon: LayersIcon,
			opensDialog: true,
			onclick: () => (isImporting = true),
		},
		{
			labelKey: 'header.library.forceUpdate',
			icon: RefreshCwIcon,
			opensDialog: true,
			onclick: () => (isForceUpdating = true),
		},
	];

	const SAVES_ACTIONS: HeaderAction[] = [
		{
			labelKey: 'header.saves.openFolder',
			icon: FolderIcon,
			onclick: () => void savesStore.openFolder(),
		},
		{
			labelKey: 'header.saves.rescan',
			icon: RefreshCwIcon,
			onclick: () => void savesStore.rescan(),
		},
	];

	const isLibrary = $derived(page.url.pathname.startsWith('/library'));
	const isSaves = $derived(page.url.pathname.startsWith('/saves'));
	const isConflicts = $derived(
		page.url.pathname.startsWith('/load-order/conflicts')
	);
	const isLoadOrder = $derived(
		page.url.pathname.startsWith('/load-order') && !isConflicts
	);
	const isGroups = $derived(
		page.url.pathname.startsWith('/groups') && groupsStore.selected !== null
	);
</script>

{#snippet actionButton(action: HeaderAction)}
	<Button
		variant={action.isPrimary ? 'default' : 'secondary'}
		aria-haspopup={action.opensDialog ? 'dialog' : undefined}
		class={[
			SHELL_BUTTON,
			action.isPrimary ? SHELL_PRIMARY : SHELL_SECONDARY,
		]}
		onclick={action.onclick}
	>
		<action.icon class="size-3.5" />
		{t(action.labelKey)}
	</Button>
{/snippet}

<div class="clickable-content flex items-center gap-1.5 self-center">
	{#if isLibrary}
		{#each LIBRARY_ACTIONS as action (action.labelKey)}
			{@render actionButton(action)}
		{/each}
		{#if gamesStore.hasWorkshop}
			{#each WORKSHOP_ACTIONS as action (action.labelKey)}
				{@render actionButton(action)}
			{/each}
		{/if}
	{:else if isConflicts}
		{#each CONFLICTS_ACTIONS as action (action.labelKey)}
			{@render actionButton(action)}
		{/each}
	{:else if isLoadOrder}
		{#each LOAD_ORDER_ACTIONS as action (action.labelKey)}
			{@render actionButton(action)}
		{/each}
		<LinkGroupMenu class="{SHELL_BUTTON} {SHELL_SECONDARY}" />
		{#each LOAD_ORDER_TAIL as action (action.labelKey)}
			{@render actionButton(action)}
		{/each}
	{:else if isGroups}
		{#each GROUPS_ACTIONS as action (action.labelKey)}
			{@render actionButton(action)}
		{/each}
	{:else if isSaves}
		{#each SAVES_ACTIONS as action (action.labelKey)}
			{@render actionButton(action)}
		{/each}
	{/if}
</div>

<InstallModDialog />
<ImportCollectionDialog bind:open={isImporting} />
<ForceUpdateDialog bind:open={isForceUpdating} />
<ManageProfilesDialog bind:open={isManagingProfiles} />
<ManageGroupsDialog bind:open={isManagingGroups} />
<ImportV1Dialog />
<ImportProfileDialog />
<WorkshopDownloadsDialog />
